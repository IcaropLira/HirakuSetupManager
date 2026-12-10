//! `sync`: leva a máquina ao estado desejado em `settings.toml`.
//!
//! Para cada módulo habilitado (dependências primeiro): instala ou atualiza o
//! binário (respeitando pins), depois aplica as configs com merge de 3 vias.
//! Um módulo que falha não interrompe os outros; seus dependentes são pulados.
//! O estado (lockfile e configs) é gravado a cada módulo, então uma interrupção
//! não perde o que já foi feito. O resultado fica em `<state_dir>/last-sync.toml`.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::configs::{self, FirstApply};
use crate::configstate::{state_path, ConfigState};
use crate::elevate::Elevator;
use crate::env::{Environment, Privilege};
use crate::error::{io_err, Error, Result};
use crate::event::{Event, EventSink};
use crate::hooks::{self, HookContext, HookOutcome};
use crate::installer::{self, ComponentState, InstallOutcome};
use crate::lockfile::{now_secs, Lockfile};
use crate::manifest::{Manifest, Method};
use crate::settings::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallStatus {
    Installed,
    Updated,
    Unchanged,
    /// Pulado por pin, por precisar de root em modo não interativo, por dependência
    /// que falhou, ou por não haver passo compatível.
    Skipped,
    /// Módulo sem instalação, só configs.
    ConfigOnly,
    /// O módulo não suporta este sistema operacional.
    Unsupported,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigResult {
    pub dest: String,
    pub outcome: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HookResult {
    pub name: String,
    /// `ran`, `skipped: <motivo>` ou `failed: <erro>`.
    pub outcome: String,
}

// Valores simples antes das listas de tabelas (exigência do serializador TOML).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleReport {
    pub id: String,
    pub status: InstallStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// A versão instalada mudou de major (ou de minor, em 0.x).
    #[serde(default)]
    pub major: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub configs: Vec<ConfigResult>,
    #[serde(default)]
    pub hooks: Vec<HookResult>,
    /// O que fazer: para falha, conflito ou módulo pulado por falta de senha.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advice: Option<crate::advice::Advice>,
}

impl ModuleReport {
    fn new(id: &str, status: InstallStatus) -> ModuleReport {
        ModuleReport {
            id: id.to_string(),
            status,
            detail: None,
            major: false,
            error: None,
            configs: Vec::new(),
            hooks: Vec::new(),
            advice: None,
        }
    }

    /// Preenche `advice` a partir do erro (mais as últimas linhas do log do módulo,
    /// onde o gerenciador de pacotes diz o motivo de verdade).
    fn add_advice(&mut self, log_tail: &[String]) {
        let conflicts = self.configs.iter().filter(|c| c.outcome == "Conflict").count();
        let error = self.error.as_ref().map(|e| format!("{e}\n{}", log_tail.join("\n")));
        self.advice = crate::advice::for_module(
            self.status == InstallStatus::Failed,
            error.as_deref(),
            self.detail.as_deref(),
            conflicts,
            self.status == InstallStatus::Skipped,
        );
    }

    /// Nome curto do resultado, para a interface: installed, updated, unchanged,
    /// config_only, skipped, unsupported, failed, conflict.
    pub fn status_name(&self) -> &'static str {
        if self.is_failure() {
            return "failed";
        }
        if self.configs.iter().any(|c| c.outcome == "Conflict") {
            return "conflict";
        }
        match self.status {
            InstallStatus::Installed => "installed",
            InstallStatus::Updated => "updated",
            InstallStatus::Unchanged => "unchanged",
            InstallStatus::Skipped => "skipped",
            InstallStatus::ConfigOnly => "config_only",
            InstallStatus::Unsupported => "unsupported",
            InstallStatus::Failed => "failed",
        }
    }

    pub fn is_failure(&self) -> bool {
        self.status == InstallStatus::Failed || self.error.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncReport {
    pub started_at: u64,
    pub finished_at: u64,
    pub registry_version: u64,
    pub registry_source: String,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub modules: Vec<ModuleReport>,
}

pub fn report_path(state_dir: &Path) -> PathBuf {
    state_dir.join("last-sync.toml")
}

impl SyncReport {
    pub fn has_failures(&self) -> bool {
        self.modules.iter().any(ModuleReport::is_failure)
    }

    /// Arquivos de config com versão nova pendente de resolução.
    pub fn conflicts(&self) -> usize {
        self.modules
            .iter()
            .flat_map(|m| &m.configs)
            .filter(|c| c.outcome == "Conflict")
            .count()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(io_err(parent))?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| Error::Serialize(e.to_string()))?;
        fs::write(path, text).map_err(io_err(path))
    }

    pub fn load(path: &Path) -> Result<Option<SyncReport>> {
        match fs::read_to_string(path) {
            Ok(src) => toml::from_str(&src).map(Some).map_err(|source| Error::Parse {
                origin: path.display().to_string(),
                source,
            }),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(source) => Err(Error::Io {
                path: path.to_path_buf(),
                source,
            }),
        }
    }
}

/// Exclusão mútua entre execuções (sync agendado x comando manual). Um lock mais
/// velho que 2 horas é considerado abandonado.
pub struct SyncLock {
    path: PathBuf,
}

const STALE_AFTER: Duration = Duration::from_secs(2 * 60 * 60);

impl SyncLock {
    pub fn acquire(state_dir: &Path) -> Result<SyncLock> {
        fs::create_dir_all(state_dir).map_err(io_err(state_dir))?;
        let path = state_dir.join("sync.lock");
        for _ in 0..2 {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let _ = writeln!(file, "{} {}", std::process::id(), now_secs());
                    return Ok(SyncLock { path });
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    let age = fs::metadata(&path)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok());
                    match age {
                        Some(age) if age > STALE_AFTER => {
                            let _ = fs::remove_file(&path);
                        }
                        _ => {
                            return Err(Error::Locked(format!(
                                "se tiver certeza de que não há outro, remova {}",
                                path.display()
                            )))
                        }
                    }
                }
                Err(source) => return Err(Error::Io { path, source }),
            }
        }
        Err(Error::Locked(format!("não consegui obter {}", path.display())))
    }
}

impl Drop for SyncLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// `pin`: `1.2.3` (exato) ou prefixo com `*` no fim (`0.10.*`, `3.*`, `*`). Um `v`
/// inicial é ignorado nos dois lados.
pub fn pin_matches(pin: &str, version: &str) -> bool {
    let pin = pin.trim().trim_start_matches('v');
    let version = version.trim().trim_start_matches('v');
    if pin == "*" {
        return true;
    }
    match pin.strip_suffix('*') {
        Some(prefix) => version.starts_with(prefix),
        None => version == pin,
    }
}

fn breaking_part(version: &str) -> Vec<&str> {
    let parts: Vec<&str> = version.trim_start_matches('v').split('.').collect();
    // Em 0.x, o minor é quem quebra compatibilidade.
    let keep = if parts.first() == Some(&"0") { 2 } else { 1 };
    parts.into_iter().take(keep).collect()
}

pub fn is_major_change(from: &str, to: &str) -> bool {
    breaking_part(from) != breaking_part(to)
}

fn visit(
    id: &str,
    by_id: &BTreeMap<&str, &Manifest>,
    done: &mut HashSet<String>,
    stack: &mut Vec<String>,
    out: &mut Vec<String>,
) -> Result<()> {
    if done.contains(id) {
        return Ok(());
    }
    if stack.iter().any(|s| s == id) {
        return Err(Error::Invalid {
            id: id.to_string(),
            reason: format!("dependência circular: {} -> {id}", stack.join(" -> ")),
        });
    }
    let manifest = by_id.get(id).ok_or_else(|| Error::Invalid {
        id: id.to_string(),
        reason: "módulo não existe no registry".to_string(),
    })?;
    stack.push(id.to_string());
    for dep in &manifest.requires {
        visit(dep, by_id, done, stack, out)?;
    }
    stack.pop();
    done.insert(id.to_string());
    out.push(id.to_string());
    Ok(())
}

/// Ordem de execução (dependências primeiro, com as dependências incluídas
/// automaticamente) e a lista de ids habilitados que não existem no registry.
pub fn order_modules(
    manifests: &[(Manifest, PathBuf)],
    wanted: &[String],
) -> Result<(Vec<String>, Vec<String>)> {
    let by_id: BTreeMap<&str, &Manifest> =
        manifests.iter().map(|(m, _)| (m.id.as_str(), m)).collect();
    let mut order = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut done = HashSet::new();
    let mut stack = Vec::new();
    for id in wanted {
        if !by_id.contains_key(id.as_str()) {
            if !unknown.contains(id) {
                unknown.push(id.clone());
            }
            continue;
        }
        visit(id, &by_id, &mut done, &mut stack, &mut order)?;
    }
    Ok((order, unknown))
}

/// Módulos habilitados que, num sync agora, pediriam root: pacote do sistema ainda
/// não instalado por nós. Serve para a TUI/CLI pedirem `sudo -v` ANTES de começar
/// (com o terminal liberado), em vez de falhar no meio. Vazio se já somos root, se
/// o modo é `--user` ou se não há como obter root.
pub fn modules_needing_root(
    manifests: &[(Manifest, PathBuf)],
    settings: &Settings,
    env: &Environment,
    lock: &Lockfile,
) -> Result<Vec<String>> {
    modules_needing_root_except(manifests, settings, env, lock, &|_| false)
}

/// Como `modules_needing_root`, sem contar os pacotes que `without_password(pacote)`
/// diz que instalam sem senha (a regra do "lembrar o sudo").
pub fn modules_needing_root_except(
    manifests: &[(Manifest, PathBuf)],
    settings: &Settings,
    env: &Environment,
    lock: &Lockfile,
    without_password: &dyn Fn(&str) -> bool,
) -> Result<Vec<String>> {
    if !env.use_root || !env.privilege.can_root() || env.privilege == Privilege::Root {
        return Ok(Vec::new());
    }
    let (order, _) = order_modules(manifests, &settings.modules)?;
    let mut out = Vec::new();
    for id in order {
        let Some((manifest, module_dir)) = manifests.iter().find(|(m, _)| m.id == id) else {
            continue;
        };
        if !manifest.supports(env.os) {
            continue;
        }
        for step in manifest.select_installs(env) {
            if !step.needs_root(env) {
                continue;
            }
            if let (Method::Pkg { names, .. }, Some(pm)) = (&step.method, env.pkg_manager) {
                if names.get(pm.as_str()).is_some_and(|p| without_password(p)) {
                    continue;
                }
            }
            let key = installer::component_key(&id, step.group_name());
            let installed = lock
                .modules
                .get(&key)
                .map_or(false, |m| m.method.starts_with("pkg:"));
            if !installed {
                out.push(id.clone());
                break;
            }
        }
        if !out.contains(&id) && hooks::root_hook_pending(manifest, module_dir, env, lock) {
            out.push(id.clone());
        }
    }
    Ok(out)
}

/// Anexa uma linha ao `sync.log` (com rotação simples em 512 KiB). Nunca falha.
pub fn append_log(state_dir: &Path, line: &str) {
    const MAX_BYTES: u64 = 512 * 1024;
    let path = state_dir.join("sync.log");
    let _ = fs::create_dir_all(state_dir);
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > MAX_BYTES {
            let _ = fs::rename(&path, state_dir.join("sync.log.old"));
        }
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "[{}] {line}", now_secs());
    }
}

pub struct SyncContext<'a> {
    pub manifests: &'a [(Manifest, PathBuf)],
    pub settings: &'a Settings,
    pub env: &'a Environment,
    pub state_dir: &'a Path,
    pub first_apply: FirstApply,
    pub registry_version: u64,
    pub registry_source: String,
    pub notes: Vec<String>,
    /// Execução agendada: nenhum hook nem passo pode esperar por uma pergunta.
    pub unattended: bool,
    /// "Reparar" (Verificar integridade): grava as configs exatamente como esperadas,
    /// por cima de edições e conflitos (com backup).
    pub repair: bool,
}

/// Traduz o resultado dos componentes para o status do módulo no relatório.
fn apply_outcome(report: &mut ModuleReport, outcome: &InstallOutcome) {
    let any = |state: ComponentState| outcome.components.iter().any(|c| c.state == state);
    let main = outcome.components.iter().find(|c| c.group == crate::manifest::MAIN_GROUP);

    report.status = if any(ComponentState::Installed) {
        InstallStatus::Installed
    } else if any(ComponentState::Updated) {
        InstallStatus::Updated
    } else if main.map_or(false, |m| m.skip_reason.is_some()) {
        InstallStatus::Skipped
    } else {
        InstallStatus::Unchanged
    };

    if let Some(main) = main {
        if let Some(reason) = &main.skip_reason {
            report.detail = Some(reason.clone());
        } else if main.state == ComponentState::External {
            report.detail = Some("já existe no PATH (não gerenciado pelo hiraku)".to_string());
        } else {
            match (&main.from, &main.to) {
                (Some(from), Some(to)) if from != to => {
                    report.major = is_major_change(from, to);
                    report.detail = Some(format!("{from} -> {to}"));
                }
                (None, Some(to)) if main.state == ComponentState::Installed => {
                    report.detail = Some(to.clone());
                }
                _ => {}
            }
        }
    }

    let warnings: Vec<String> = outcome
        .components
        .iter()
        .filter_map(|c| c.error.as_ref().map(|e| format!("{}: {e}", c.group)))
        .collect();
    if !warnings.is_empty() {
        let text = format!("avisos: {}", warnings.join("; "));
        report.detail = Some(match report.detail.take() {
            Some(detail) => format!("{detail} ({text})"),
            None => text,
        });
    }
}

/// As escolhas do usuário que ainda valem neste manifest. Uma opção removida ou um
/// valor que saiu da lista (ex.: um tema renomeado) não derruba o módulo inteiro:
/// fica de fora (vale o padrão) e volta na lista `dropped` para avisar.
fn valid_choices(manifest: &Manifest, chosen: Option<&BTreeMap<String, String>>) -> (BTreeMap<String, String>, Vec<String>) {
    let mut ok = BTreeMap::new();
    let mut dropped = Vec::new();
    for (k, v) in chosen.into_iter().flatten() {
        let one = BTreeMap::from([(k.clone(), v.clone())]);
        if configs::resolve_options(manifest, &one).is_ok() {
            ok.insert(k.clone(), v.clone());
        } else {
            dropped.push(k.clone());
        }
    }
    (ok, dropped)
}

/// Módulos desabilitados que conflitam com `manifest` e ainda têm arquivos aplicados.
fn replaced_modules(ctx: &SyncContext, manifest: &Manifest, cstate: &ConfigState) -> Vec<String> {
    let id = manifest.id.as_str();
    let conflicts_with = |other: &str| {
        manifest.conflicts.iter().any(|c| c == other)
            || ctx
                .manifests
                .iter()
                .any(|(m, _)| m.id == other && m.conflicts.iter().any(|c| c == id))
    };
    let mut out: Vec<String> = cstate
        .files
        .values()
        .map(|f| f.module.clone())
        .filter(|m| m != id && conflicts_with(m) && !ctx.settings.modules.contains(m))
        .collect();
    out.sort();
    out.dedup();
    out
}

fn sync_module(
    ctx: &SyncContext,
    manifest: &Manifest,
    module_dir: &Path,
    lock: &mut Lockfile,
    cstate: &mut ConfigState,
    elevator: &mut dyn Elevator,
    sink: &mut dyn EventSink,
    broken_dependency: Option<&str>,
) -> ModuleReport {
    let id = manifest.id.as_str();
    let env = ctx.env;
    let mut report = ModuleReport::new(id, InstallStatus::Unchanged);

    if !manifest.supports(env.os) {
        report.status = InstallStatus::Unsupported;
        report.detail = Some(format!("não suporta {}", env.os.as_str()));
        return report;
    }

    if let Some(dep) = broken_dependency {
        // Uma dependência falhou (ex.: a fonte não baixou): não instala nem roda
        // hooks, mas as configurações e as opções do app são aplicadas mesmo assim.
        report.status = InstallStatus::Skipped;
        report.detail = Some(format!("dependência '{dep}' falhou: instalação pulada, configurações aplicadas"));
    } else if manifest.install.is_empty() {
        report.status = InstallStatus::ConfigOnly;
    } else if manifest.select_installs(env).is_empty() {
        report.status = InstallStatus::Skipped;
        report.detail = Some("nenhum passo de instalação compatível com este ambiente".to_string());
    } else {
        let pin = ctx.settings.pins.get(id).map(String::as_str);
        match installer::install_module(manifest, env, ctx.state_dir, lock, elevator, sink, pin) {
            Ok(outcome) => apply_outcome(&mut report, &outcome),
            Err(Error::Elevation(message)) => {
                report.status = InstallStatus::Skipped;
                report.detail = Some(message);
            }
            Err(e) => {
                report.status = InstallStatus::Failed;
                report.error = Some(e.to_string());
            }
        }
    }

    // Mesmo se a instalação falhar (um download fora do ar, por exemplo), as
    // configurações e as opções do app são aplicadas: elas não dependem disso.
    // Os hooks não rodam (report.error já está preenchido).

    // Mantém o pin visível no `status` (a fonte da verdade é o settings.toml).
    if let Some(entry) = lock.modules.get_mut(id) {
        entry.pin = ctx.settings.pins.get(id).cloned();
    }

    let (choices, dropped) = valid_choices(manifest, ctx.settings.options.get(id));
    for key in dropped {
        sink.emit(Event::Log {
            module: id.to_string(),
            line: format!("opção '{key}' ignorada: o valor guardado não existe mais nesta versão (vale o padrão)"),
        });
    }
    let mut configs_changed = false;
    // Este módulo está voltando no lugar de outro que conflita com ele (ex.: Vim
    // moderno depois do Vim clássico, que reescreveu o ~/.vimrc). O que o outro deixou
    // não é edição do usuário: as configs deste valem por cima (com backup).
    let replaced = replaced_modules(ctx, manifest, cstate);
    let takeover = !replaced.is_empty();
    if takeover {
        sink.emit(Event::Log {
            module: id.to_string(),
            line: format!(
                "assumindo os arquivos deixados por {} (os anteriores vão para o backup)",
                replaced.join(", ")
            ),
        });
    }
    let applied = if ctx.repair || takeover {
        configs::repair_module_configs(manifest, module_dir, env, ctx.state_dir, &choices, cstate, sink)
    } else {
        configs::apply_module_configs(manifest, module_dir, env, ctx.state_dir, &choices, ctx.first_apply, cstate, sink)
    };
    match applied {
        Ok(files) => {
            configs_changed = files.iter().any(|f| {
                !f.quiet
                    && matches!(
                        f.outcome,
                        configs::Outcome::Created
                            | configs::Outcome::Updated
                            | configs::Outcome::Merged
                            | configs::Outcome::AdoptedWithBackup
                            | configs::Outcome::Linked
                    )
            });
            if takeover {
                cstate.files.retain(|_, f| !replaced.contains(&f.module));
            }
            report.configs = files
                .into_iter()
                .map(|f| ConfigResult {
                    dest: f.dest.display().to_string(),
                    outcome: format!("{:?}", f.outcome),
                })
                .collect();
        }
        Err(e) => {
            report.error = Some(match report.error.take() {
                Some(prev) => format!("{prev}; configs: {e}"),
                None => format!("configs: {e}"),
            })
        }
    }

    if report.error.is_none() && broken_dependency.is_none() && !manifest.hook.is_empty() {
        let changed = matches!(report.status, InstallStatus::Installed | InstallStatus::Updated)
            || configs_changed;
        match configs::resolve_options(manifest, &choices) {
            Ok(vars) => {
                let hook_ctx = HookContext {
                    manifest,
                    module_dir,
                    env,
                    state_dir: ctx.state_dir,
                    vars: &vars,
                    changed,
                    unattended: ctx.unattended,
                };
                for hook in hooks::run_hooks(&hook_ctx, lock, sink) {
                    let outcome = match &hook.outcome {
                        HookOutcome::Ran => "ran".to_string(),
                        HookOutcome::Skipped(reason) => format!("skipped: {reason}"),
                        HookOutcome::Failed(error) => format!("failed: {error}"),
                    };
                    if let HookOutcome::Failed(error) = &hook.outcome {
                        if !hook.optional && report.error.is_none() {
                            report.error = Some(format!("hook '{}': {error}", hook.name));
                        }
                    }
                    report.hooks.push(HookResult {
                        name: hook.name,
                        outcome,
                    });
                }
            }
            Err(e) => report.error = Some(format!("opções: {e}")),
        }
    }
    report
}

// ------------------------------------------------------------------ simulação (--dry-run)

/// Um arquivo na simulação: o que aconteceria e o diff (hoje → depois).
#[derive(Debug, Clone, Serialize)]
pub struct PlannedFileView {
    pub path: String,
    /// "created", "updated", "merged", "adopted_with_backup", "linked", "conflict", "unchanged"
    pub outcome: String,
    /// Diff unificado (texto até 256 KiB); `None` para binário, link ou sem mudança.
    pub diff: Option<String>,
    /// O arquivo atual iria para o backup antes.
    pub backup: bool,
}

/// Um módulo na simulação.
#[derive(Debug, Clone, Serialize)]
pub struct ModulePlan {
    pub id: String,
    pub name: String,
    /// "muda", "nada", "pulado", "nao_suporta", "erro"
    pub status: String,
    pub detail: Option<String>,
    pub installs: Vec<installer::PlannedStep>,
    pub files: Vec<PlannedFileView>,
    /// Hooks que rodariam (com "(com sudo)" quando usam root).
    pub hooks: Vec<String>,
    /// Opções guardadas que não valem mais nesta versão (ficariam no padrão).
    pub dropped: Vec<String>,
}

/// O que um sync faria, sem fazer nada.
#[derive(Debug, Clone, Serialize)]
pub struct SyncPlan {
    pub modules: Vec<ModulePlan>,
    /// Linhas `alias vim=nvim` que o sync comentaria.
    pub alias: Vec<String>,
    /// Quantas coisas mudariam (arquivos, instalações, hooks).
    pub changes: usize,
}

fn outcome_name(o: configs::Outcome) -> &'static str {
    use configs::Outcome::*;
    match o {
        Created => "created",
        Unchanged => "unchanged",
        Updated => "updated",
        Merged => "merged",
        AdoptedWithBackup => "adopted_with_backup",
        Linked => "linked",
        Conflict => "conflict",
    }
}

fn text_diff(before: Option<&[u8]>, after: Option<&[u8]>) -> Option<String> {
    let (b, a) = (before.unwrap_or_default(), after?);
    if a.len() > 256 * 1024 || b.len() > 256 * 1024 {
        return None;
    }
    let (Ok(b), Ok(a)) = (std::str::from_utf8(b), std::str::from_utf8(a)) else { return None };
    Some(diffy::create_patch(b, a).to_string())
}

/// Simula o sync: a mesma ordem, os mesmos conflitos entre módulos e a mesma decisão
/// arquivo por arquivo do `run_sync`, sem baixar, instalar, gravar nem mexer no estado.
pub fn plan_sync(ctx: &SyncContext) -> Result<SyncPlan> {
    let lock = Lockfile::load(&ctx.state_dir.join("lock.toml"))?;
    let cstate = ConfigState::load(&state_path(ctx.state_dir))?;
    let (order, unknown) = order_modules(ctx.manifests, &ctx.settings.modules)?;
    let mut modules = Vec::new();
    let mut changes = 0;
    for id in &unknown {
        modules.push(ModulePlan {
            id: id.clone(),
            name: id.clone(),
            status: "erro".to_string(),
            detail: Some("módulo não existe no registry".to_string()),
            installs: Vec::new(),
            files: Vec::new(),
            hooks: Vec::new(),
            dropped: Vec::new(),
        });
    }
    for id in &order {
        let Some((manifest, module_dir)) = ctx.manifests.iter().find(|(m, _)| &m.id == id) else { continue };
        let mut plan = ModulePlan {
            id: id.clone(),
            name: manifest.name.clone(),
            status: "nada".to_string(),
            detail: None,
            installs: Vec::new(),
            files: Vec::new(),
            hooks: Vec::new(),
            dropped: Vec::new(),
        };
        if let Some(other) = manifest.conflicts.iter().find(|c| ctx.settings.modules.contains(c)) {
            plan.status = "pulado".to_string();
            plan.detail = Some(format!("não roda junto com '{other}' (desabilite um dos dois)"));
            modules.push(plan);
            continue;
        }
        if !manifest.supports(ctx.env.os) {
            plan.status = "nao_suporta".to_string();
            plan.detail = Some(format!("não suporta {}", ctx.env.os.as_str()));
            modules.push(plan);
            continue;
        }
        let pin = ctx.settings.pins.get(id.as_str()).map(String::as_str);
        plan.installs = installer::plan_install(manifest, ctx.env, &lock, pin);
        if !manifest.install.is_empty() && plan.installs.is_empty() {
            plan.detail = Some("nenhum passo de instalação compatível com este ambiente".to_string());
        }
        let (choices, dropped) = valid_choices(manifest, ctx.settings.options.get(id.as_str()));
        plan.dropped = dropped;
        let takeover = !replaced_modules(ctx, manifest, &cstate).is_empty();
        let force = ctx.repair || takeover;
        let first_apply = if force { FirstApply::BackupOverwrite } else { ctx.first_apply };
        let mut changed = false;
        match configs::simulate_module_configs(manifest, module_dir, ctx.env, ctx.state_dir, &choices, first_apply, force, &cstate) {
            Ok(files) => {
                for f in files {
                    if f.outcome == configs::Outcome::Unchanged {
                        continue;
                    }
                    changed |= !f.quiet && f.outcome != configs::Outcome::Conflict;
                    let diff = text_diff(f.before.as_deref(), f.after.as_deref());
                    plan.files.push(PlannedFileView {
                        path: f.dest.display().to_string(),
                        outcome: outcome_name(f.outcome).to_string(),
                        diff,
                        backup: f.backup,
                    });
                }
            }
            Err(e) => {
                plan.status = "erro".to_string();
                plan.detail = Some(format!("configs: {e}"));
            }
        }
        if takeover && plan.detail.is_none() {
            plan.detail = Some("assume os arquivos deixados por um módulo que conflita (os atuais vão para o backup)".to_string());
        }
        plan.hooks = hooks::hooks_that_would_run(manifest, module_dir, ctx.env, &lock, changed)
            .into_iter()
            .map(|(name, root)| if root { format!("{name} (com sudo)") } else { name })
            .collect();
        let n = plan.installs.iter().filter(|s| s.action == "instalar" || s.action == "atualizar").count() + plan.files.len() + plan.hooks.len();
        if n > 0 && plan.status == "nada" {
            plan.status = "muda".to_string();
        }
        changes += n;
        modules.push(plan);
    }
    let alias = match ctx.env.home.as_deref() {
        Some(home) if order.iter().any(|m| m == "vim" || m == "nvim") => crate::shellalias::find(home)
            .into_iter()
            .map(|h| format!("{}:{}  {}", h.file.display(), h.line, h.text))
            .collect(),
        _ => Vec::new(),
    };
    changes += alias.len();
    Ok(SyncPlan { modules, alias, changes })
}

/// Repassa os eventos e guarda as últimas 40 linhas de log (do módulo em andamento).
struct TailSink<'a> {
    inner: &'a mut dyn EventSink,
    lines: Vec<String>,
}

impl EventSink for TailSink<'_> {
    fn emit(&mut self, event: Event) {
        if let Event::Log { line, .. } = &event {
            self.lines.push(line.clone());
            if self.lines.len() > 40 {
                self.lines.remove(0);
            }
        }
        self.inner.emit(event);
    }
}

pub fn run_sync(
    ctx: SyncContext,
    elevator: &mut dyn Elevator,
    sink: &mut dyn EventSink,
) -> Result<SyncReport> {
    let _lock = SyncLock::acquire(ctx.state_dir)?;
    let started_at = now_secs();
    // Linha do tempo: guarda o conteúdo de antes de cada arquivo que o sync gravar.
    let capture = crate::history::Capture::begin();
    capture.module("hiraku");
    let lock_path = ctx.state_dir.join("lock.toml");
    let cstate_path = state_path(ctx.state_dir);
    let mut lock = Lockfile::load(&lock_path)?;
    let mut cstate = ConfigState::load(&cstate_path)?;

    let (order, unknown) = order_modules(ctx.manifests, &ctx.settings.modules)?;
    let by_id: BTreeMap<&str, &(Manifest, PathBuf)> = ctx
        .manifests
        .iter()
        .map(|entry| (entry.0.id.as_str(), entry))
        .collect();

    let mut modules = Vec::new();
    for id in &unknown {
        let mut report = ModuleReport::new(id, InstallStatus::Failed);
        report.error = Some("módulo não existe no registry".to_string());
        report.add_advice(&[]);
        modules.push(report);
    }
    // Guarda as últimas linhas de log do módulo em andamento: é onde o gerenciador de
    // pacotes diz o motivo da falha, e a sugestão do relatório usa isso.
    let mut tail = TailSink { inner: sink, lines: Vec::new() };
    tail.emit(Event::Begin { modules: order.clone() });

    // Sobras do install.sh antigo em ~/.local/bin (nvim antigo, wrapper quebrado...).
    if let Some(home) = ctx.env.home.as_deref() {
        let nvim_managed = order.iter().any(|m| m == "nvim");
        for line in crate::legacy::cleanup(home, nvim_managed) {
            tail.emit(crate::event::Event::Log { module: "hiraku".to_string(), line });
        }
        // Com o Vim ou o Neovim no hiraku, `vim` tem que abrir o Vim e `nvim` o Neovim:
        // um `alias vim=nvim` (ou o contrário) em qualquer arquivo do shell é comentado
        // (com backup) a cada sync, venha de onde vier.
        if order.iter().any(|m| m == "vim" || m == "nvim") {
            for line in crate::shellalias::disable(home) {
                tail.emit(crate::event::Event::Log { module: "hiraku".to_string(), line });
            }
        }
    }

    let mut failed: HashSet<String> = HashSet::new();
    for id in &order {
        let (manifest, module_dir) = by_id[id.as_str()];

        // Conflito declarado com outro módulo habilitado: este fica de fora.
        if let Some(other) = manifest.conflicts.iter().find(|c| ctx.settings.modules.contains(c)) {
            let mut report = ModuleReport::new(id, InstallStatus::Skipped);
            report.detail = Some(format!("não roda junto com '{other}' (desabilite um dos dois)"));
            tail.emit(Event::ModuleDone { module: id.clone(), status: report.status_name().to_string() });
            modules.push(report);
            continue;
        }
        tail.lines.clear();

        let broken_dependency = manifest
            .requires
            .iter()
            .find(|dep| failed.contains(dep.as_str()));
        capture.module(id);
        let report = sync_module(
            &ctx,
            manifest,
            module_dir,
            &mut lock,
            &mut cstate,
            elevator,
            &mut tail,
            broken_dependency.map(String::as_str),
        );
        if report.is_failure() || report.detail.as_deref().map_or(false, |d| d.starts_with("dependência")) {
            failed.insert(id.clone());
        }
        let mut report = report;
        report.add_advice(&tail.lines);
        tail.emit(Event::ModuleDone { module: id.clone(), status: report.status_name().to_string() });
        modules.push(report);

        lock.save(&lock_path)?;
        cstate.save(&cstate_path)?;
    }

    let report = SyncReport {
        started_at,
        finished_at: now_secs(),
        registry_version: ctx.registry_version,
        registry_source: ctx.registry_source,
        notes: ctx.notes,
        modules,
    };
    report.save(&report_path(ctx.state_dir))?;

    let changed: Vec<String> = report
        .modules
        .iter()
        .filter(|m| matches!(m.status, InstallStatus::Installed | InstallStatus::Updated))
        .map(|m| {
            let verb = if m.status == InstallStatus::Installed { "instalado" } else { "atualizado" };
            match &m.detail {
                Some(d) => format!("{} {verb} ({d})", m.id),
                None => format!("{} {verb}", m.id),
            }
        })
        .collect();
    let source = if ctx.unattended { "agendado" } else { "sync" };
    // O histórico nunca derruba o sync.
    let _ = crate::history::History::new(ctx.state_dir).record_sync(capture.finish(), &changed, source);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_option_values_are_dropped_not_fatal() {
        let m = Manifest::from_toml_str(
            "schema = 1\nid = \"ed\"\nname = \"ed\"\ndescription = \"d\"\n[options.tema]\ntype = \"choice\"\ndefault = \"a\"\nvalues = [\"a\", \"b\"]\n[options.x]\ntype = \"bool\"\ndefault = true\n",
            "t",
        )
        .unwrap();
        let chosen = BTreeMap::from([
            ("tema".to_string(), "c".to_string()),   // tema que saiu da lista
            ("x".to_string(), "false".to_string()),
            ("sumiu".to_string(), "1".to_string()), // opção removida
        ]);
        let (ok, dropped) = valid_choices(&m, Some(&chosen));
        assert_eq!(ok, BTreeMap::from([("x".to_string(), "false".to_string())]));
        assert_eq!(dropped, vec!["sumiu".to_string(), "tema".to_string()]);
    }
    use crate::elevate::NoElevation;
    use crate::env::{Arch, Os, PkgManager, Privilege};
    use crate::event::{Event, VecSink};
    use crate::lockfile::LockedModule;

    struct DenyElevation;
    impl Elevator for DenyElevation {
        fn ensure_root(&mut self) -> Result<()> {
            Err(Error::Elevation("sudo exige senha".to_string()))
        }
    }

    struct Fx {
        _tmp: tempfile::TempDir,
        root: PathBuf,
        state_dir: PathBuf,
        home: PathBuf,
        settings: Settings,
        manifests: Vec<(Manifest, PathBuf)>,
    }

    impl Fx {
        fn new() -> Fx {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().to_path_buf();
            let home = root.join("home");
            fs::create_dir_all(&home).unwrap();
            Fx {
                state_dir: root.join("state"),
                home,
                root,
                _tmp: tmp,
                settings: Settings::default(),
                manifests: Vec::new(),
            }
        }

        fn module(&mut self, toml: &str, files: &[(&str, &str)]) {
            let manifest = Manifest::from_toml_str(toml, "test").unwrap();
            let dir = self.root.join("mods").join(&manifest.id);
            fs::create_dir_all(dir.join("files")).unwrap();
            for (name, content) in files {
                fs::write(dir.join("files").join(name), content).unwrap();
            }
            self.manifests.push((manifest, dir));
        }

        fn env(&self, pm: Option<PkgManager>, use_root: bool) -> Environment {
            Environment {
                os: Os::Linux,
                arch: Some(Arch::X86_64),
                distro: None,
                pkg_manager: pm,
                privilege: if use_root { Privilege::Sudo } else { Privilege::None },
                use_root,
                home: Some(self.home.clone()),
            }
        }

        fn run(&self, env: &Environment, elevator: &mut dyn Elevator, sink: &mut dyn EventSink) -> Result<SyncReport> {
            run_sync(
                SyncContext {
                    manifests: &self.manifests,
                    settings: &self.settings,
                    env,
                    state_dir: &self.state_dir,
                    first_apply: FirstApply::default(),
                    registry_version: 3,
                    registry_source: "embedded".to_string(),
                    notes: vec!["nota".to_string()],
                    unattended: false,
                    repair: false,
                },
                elevator,
                sink,
            )
        }
    }

    fn config_module(id: &str, requires: &str, file: &str) -> String {
        format!(
            "schema = 1\nid = \"{id}\"\nname = \"{id}\"\nrequires = [{requires}]\n[[config]]\nsrc = \"files/{file}\"\ndest = {{ unix = \"~/.config/{id}/{file}\" }}\n"
        )
    }

    fn release_module(id: &str, version: &str, sha: &str) -> String {
        format!(
            "schema = 1\nid = \"{id}\"\nname = \"{id}\"\n[[install]]\nwhen = {{ os = \"linux\" }}\nmethod = \"release\"\nversion = \"{version}\"\nurl = \"https://example.com/{id}-{{version}}.tar.gz\"\nsha256 = \"{sha}\"\ndest = \"~/.local/{id}\"\n"
        )
    }

    fn by_id<'a>(report: &'a SyncReport, id: &str) -> &'a ModuleReport {
        report.modules.iter().find(|m| m.id == id).unwrap()
    }

    #[test]
    fn pin_patterns() {
        assert!(pin_matches("0.10.*", "0.10.2"));
        assert!(pin_matches("v0.10.*", "0.10.0"));
        assert!(!pin_matches("0.10.*", "0.11.0"));
        assert!(!pin_matches("0.10.*", "0.100.1"));
        assert!(pin_matches("1.2.3", "1.2.3"));
        assert!(!pin_matches("1.2.3", "1.2.4"));
        assert!(pin_matches("*", "9.9.9"));
        assert!(pin_matches("3.*", "3.4.5"));
    }

    #[test]
    fn major_change_detection() {
        assert!(is_major_change("1.9.0", "2.0.0"));
        assert!(!is_major_change("1.2.0", "1.9.0"));
        assert!(is_major_change("0.10.2", "0.11.0"));
        assert!(!is_major_change("0.10.2", "0.10.9"));
        assert!(!is_major_change("v2.0.1", "2.3.0"));
    }

    /// Cada sync que grava config vira uma entrada da linha do tempo, com o antes e o
    /// depois de cada arquivo; sync que não muda nada não aparece.
    #[test]
    fn sync_records_written_files_in_history() {
        let mut fx = Fx::new();
        fx.module(&config_module("conf", "", "a.conf"), &[("a.conf", "versão 1\n")]);
        fx.settings.enable("conf");
        let env = fx.env(None, false);
        let mut sink = VecSink::default();
        fx.run(&env, &mut NoElevation, &mut sink).unwrap();
        fs::write(fx.manifests[0].1.join("files/a.conf"), "versão 2\n").unwrap();
        fx.run(&env, &mut NoElevation, &mut sink).unwrap();
        fx.run(&env, &mut NoElevation, &mut sink).unwrap(); // nada muda

        let h = crate::history::History::new(&fx.state_dir);
        let all = h.entries();
        assert_eq!(all.len(), 2, "{all:#?}");
        let dest = fx.home.join(".config/conf/a.conf");
        let created = &all[0].files[0];
        assert_eq!((created.before.as_deref(), created.module.as_deref()), (None, Some("conf")));
        let updated = &all[1];
        assert_eq!(updated.kind, crate::history::Kind::Sync);
        assert_eq!(updated.modules, ["conf"]);
        let diff = crate::history::file_diff(&fx.state_dir, updated.id, &updated.files[0].path).unwrap();
        assert!(diff.contains("-versão 1\n+versão 2"), "{diff}");
        assert_eq!(fs::canonicalize(&dest).unwrap().display().to_string(), updated.files[0].path);
    }

    fn ctx<'a>(fx: &'a Fx, env: &'a Environment) -> SyncContext<'a> {
        SyncContext {
            manifests: &fx.manifests,
            settings: &fx.settings,
            env,
            state_dir: &fx.state_dir,
            first_apply: FirstApply::default(),
            registry_version: 3,
            registry_source: "embedded".to_string(),
            notes: Vec::new(),
            unattended: false,
            repair: false,
        }
    }

    /// A simulação diz o mesmo que o sync faria e não grava nada.
    #[test]
    fn plan_matches_what_sync_does_without_touching_anything() {
        let mut fx = Fx::new();
        fx.module(&config_module("conf", "", "a.conf"), &[("a.conf", "linha 1\na\nb\nc\nlinha 2\n")]);
        fx.module(&release_module("tool", "1.2.0", &"a".repeat(64)), &[]);
        fx.settings.enable("conf");
        fx.settings.enable("tool");
        let env = fx.env(None, false);
        let dest = fx.home.join(".config/conf/a.conf");

        let plan = plan_sync(&ctx(&fx, &env)).unwrap();
        let conf = plan.modules.iter().find(|m| m.id == "conf").unwrap();
        assert_eq!(conf.status, "muda");
        assert_eq!(conf.files[0].outcome, "created");
        assert!(conf.files[0].diff.as_deref().unwrap().contains("+linha 1"));
        let tool = plan.modules.iter().find(|m| m.id == "tool").unwrap();
        assert_eq!(tool.installs[0].action, "instalar");
        assert!(tool.installs[0].what.starts_with("1.2.0"), "{:?}", tool.installs);
        assert!(!dest.exists(), "a simulação não pode gravar");
        assert!(!state_path(&fx.state_dir).exists(), "nem mexer no estado");

        // depois de aplicar, a simulação não vê nada para fazer nas configs
        let only_conf = Settings { modules: vec!["conf".into()], ..Settings::default() };
        let fx2 = Fx { settings: only_conf, ..fx };
        fx2.run(&env, &mut NoElevation, &mut VecSink::default()).unwrap();
        let plan = plan_sync(&ctx(&fx2, &env)).unwrap();
        assert_eq!(plan.modules[0].status, "nada", "{:?}", plan.modules[0]);
        assert_eq!(plan.changes, 0);

        // versão nova do módulo + edição do usuário em outra linha: merge previsto
        fs::write(fx2.manifests[0].1.join("files/a.conf"), "linha 1 nova\na\nb\nc\nlinha 2\n").unwrap();
        fs::write(&dest, "linha 1\na\nb\nc\nlinha 2 minha\n").unwrap();
        let plan = plan_sync(&ctx(&fx2, &env)).unwrap();
        let f = &plan.modules[0].files[0];
        assert_eq!(f.outcome, "merged");
        let diff = f.diff.as_deref().unwrap();
        assert!(diff.contains("+linha 1 nova") && !diff.contains("-linha 2 minha"), "{diff}");
        assert_eq!(fs::read_to_string(&dest).unwrap(), "linha 1\na\nb\nc\nlinha 2 minha\n", "intocado");

        // as duas mudaram a mesma linha: conflito previsto (mostra a versão nova)
        fs::write(&dest, "linha 1 minha\na\nb\nc\nlinha 2\n").unwrap();
        let plan = plan_sync(&ctx(&fx2, &env)).unwrap();
        assert_eq!(plan.modules[0].files[0].outcome, "conflict");

        // e o sync de verdade decide igual
        let report = fx2.run(&env, &mut NoElevation, &mut VecSink::default()).unwrap();
        assert_eq!(report.modules[0].configs[0].outcome, "Conflict");
    }

    #[test]
    fn orders_dependencies_first_and_includes_them() {
        let mut fx = Fx::new();
        fx.module(&config_module("base", "", "a"), &[("a", "1")]);
        fx.module(&config_module("mid", "\"base\"", "a"), &[("a", "1")]);
        fx.module(&config_module("top", "\"mid\"", "a"), &[("a", "1")]);
        let (order, unknown) =
            order_modules(&fx.manifests, &["top".to_string(), "nope".to_string()]).unwrap();
        assert_eq!(order, vec!["base", "mid", "top"]);
        assert_eq!(unknown, vec!["nope"]);
    }

    #[test]
    fn dependency_cycles_are_an_error() {
        let mut fx = Fx::new();
        fx.module(&config_module("a", "\"b\"", "x"), &[("x", "1")]);
        fx.module(&config_module("b", "\"a\"", "x"), &[("x", "1")]);
        assert!(matches!(
            order_modules(&fx.manifests, &["a".to_string()]),
            Err(Error::Invalid { .. })
        ));
    }

    #[test]
    fn config_only_modules_sync_and_the_report_is_saved() {
        let mut fx = Fx::new();
        fx.module(&config_module("base", "", "a.conf"), &[("a.conf", "um\n")]);
        fx.module(&config_module("app", "\"base\"", "b.conf"), &[("b.conf", "dois\n")]);
        fx.settings.enable("app");
        let env = fx.env(None, false);

        let report = fx.run(&env, &mut NoElevation, &mut VecSink::default()).unwrap();
        assert_eq!(report.modules.len(), 2);
        assert_eq!(report.modules[0].id, "base");
        assert_eq!(by_id(&report, "app").status, InstallStatus::ConfigOnly);
        assert_eq!(by_id(&report, "app").configs[0].outcome, "Created");
        assert_eq!(
            fs::read_to_string(fx.home.join(".config/app/b.conf")).unwrap(),
            "dois\n"
        );
        assert_eq!(report.notes, vec!["nota"]);
        assert!(!report.has_failures());

        let saved = SyncReport::load(&report_path(&fx.state_dir)).unwrap().unwrap();
        assert_eq!(saved, report);

        let again = fx.run(&env, &mut NoElevation, &mut VecSink::default()).unwrap();
        assert_eq!(by_id(&again, "app").configs[0].outcome, "Unchanged");
    }

    #[test]
    fn a_failing_module_does_not_stop_the_others_and_dependents_still_get_their_configs() {
        let mut fx = Fx::new();
        fx.module(&release_module("bad", "1.0.0", &"0".repeat(64)), &[]);
        fx.module(&config_module("child", "\"bad\"", "c.conf"), &[("c.conf", "x")]);
        fx.module(&config_module("fine", "", "f.conf"), &[("f.conf", "y")]);
        fx.settings.enable("child");
        fx.settings.enable("fine");
        let env = fx.env(None, false);

        let mut sink = VecSink::default();
        let report = fx.run(&env, &mut NoElevation, &mut sink).unwrap();
        assert_eq!(by_id(&report, "bad").status, InstallStatus::Failed);
        assert!(by_id(&report, "bad").error.is_some());
        assert_eq!(by_id(&report, "child").status, InstallStatus::Skipped);
        assert!(by_id(&report, "child").detail.as_deref().unwrap().contains("bad"));
        // cada problema vem com o que fazer; o que deu certo, sem sugestão
        assert!(by_id(&report, "bad").advice.is_some());
        assert!(by_id(&report, "child").advice.as_ref().unwrap().text.contains("bad"));
        assert!(by_id(&report, "fine").advice.is_none());
        // o app acompanha módulo a módulo: a ordem no começo e o resultado de cada um
        assert!(matches!(&sink.0[0], Event::Begin { modules } if modules == &["bad", "child", "fine"]));
        let done: Vec<(String, String)> = sink.0.iter().filter_map(|e| match e {
            Event::ModuleDone { module, status } => Some((module.clone(), status.clone())),
            _ => None,
        }).collect();
        assert_eq!(done, [("bad".into(), "failed".into()), ("child".into(), "skipped".into()), ("fine".into(), "config_only".into())]);
        // e a sugestão sobrevive ao relatório gravado em TOML
        let saved = SyncReport::load(&report_path(&fx.state_dir)).unwrap().unwrap();
        assert_eq!(saved, report);
        // a instalação do filho é pulada, mas as configurações dele entram
        assert!(fx.home.join(".config/child/c.conf").exists());
        assert_eq!(by_id(&report, "fine").configs[0].outcome, "Created");
        assert!(report.has_failures());
    }

    #[test]
    fn pin_skips_a_release_that_does_not_match_without_touching_the_network() {
        let mut fx = Fx::new();
        fx.module(&release_module("tool", "2.0.0", &"ab".repeat(32)), &[]);
        fx.settings.enable("tool");
        fx.settings.pins.insert("tool".to_string(), "1.*".to_string());
        let env = fx.env(None, false);

        let mut sink = VecSink::default();
        let report = fx.run(&env, &mut NoElevation, &mut sink).unwrap();
        let tool = by_id(&report, "tool");
        assert_eq!(tool.status, InstallStatus::Skipped);
        assert!(tool.detail.as_deref().unwrap().contains("1.*"));
        assert!(!sink.0.iter().any(|e| matches!(e, Event::Started { .. })));
        assert!(!report.has_failures());
    }

    #[test]
    fn denied_elevation_skips_the_module_instead_of_failing() {
        let mut fx = Fx::new();
        fx.module(
            "schema = 1\nid = \"tmux\"\nname = \"tmux\"\n[[install]]\nmethod = \"pkg\"\nnames = { dnf = \"tmux\" }\n",
            &[],
        );
        fx.settings.enable("tmux");
        let env = fx.env(Some(PkgManager::Dnf), true);

        let report = fx.run(&env, &mut DenyElevation, &mut VecSink::default()).unwrap();
        let tmux = by_id(&report, "tmux");
        assert_eq!(tmux.status, InstallStatus::Skipped);
        assert!(tmux.detail.as_deref().unwrap().contains("sudo"));
        assert!(!report.has_failures());
    }

    #[test]
    fn already_installed_system_package_is_unchanged_and_never_elevates() {
        let mut fx = Fx::new();
        fx.module(
            "schema = 1\nid = \"tmux\"\nname = \"tmux\"\n[[install]]\nmethod = \"pkg\"\nnames = { dnf = \"tmux\" }\n",
            &[],
        );
        fx.settings.enable("tmux");
        let mut lock = Lockfile::default();
        lock.record(
            "tmux",
            LockedModule {
                method: "pkg:dnf".to_string(),
                version: None,
                sha256: None,
                installed_at: 1,
                paths: vec![],
                pin: None,
            },
        );
        lock.save(&fx.state_dir.join("lock.toml")).unwrap();
        let env = fx.env(Some(PkgManager::Dnf), true);

        let report = fx.run(&env, &mut DenyElevation, &mut VecSink::default()).unwrap();
        assert_eq!(by_id(&report, "tmux").status, InstallStatus::Unchanged);
    }

    #[test]
    fn unknown_enabled_modules_are_reported_as_errors() {
        let mut fx = Fx::new();
        fx.settings.enable("fantasma");
        let env = fx.env(None, false);
        let report = fx.run(&env, &mut NoElevation, &mut VecSink::default()).unwrap();
        assert!(by_id(&report, "fantasma").error.is_some());
        assert!(report.has_failures());
    }

    #[test]
    fn pin_is_mirrored_into_the_lockfile() {
        let mut fx = Fx::new();
        fx.module(
            "schema = 1\nid = \"tmux\"\nname = \"tmux\"\n[[install]]\nmethod = \"pkg\"\nnames = { dnf = \"tmux\" }\n",
            &[],
        );
        fx.settings.enable("tmux");
        fx.settings.pins.insert("tmux".to_string(), "3.*".to_string());
        let mut lock = Lockfile::default();
        lock.record(
            "tmux",
            LockedModule {
                method: "pkg:dnf".to_string(),
                version: None,
                sha256: None,
                installed_at: 1,
                paths: vec![],
                pin: None,
            },
        );
        lock.save(&fx.state_dir.join("lock.toml")).unwrap();
        fx.run(&fx.env(Some(PkgManager::Dnf), true), &mut NoElevation, &mut VecSink::default())
            .unwrap();
        let saved = Lockfile::load(&fx.state_dir.join("lock.toml")).unwrap();
        assert_eq!(saved.modules["tmux"].pin.as_deref(), Some("3.*"));
    }

    #[test]
    fn root_is_needed_only_for_uninstalled_system_packages_in_system_mode() {
        let mut fx = Fx::new();
        let pkg = "schema = 1\nid = \"tmux\"\nname = \"tmux\"\n[[install]]\nmethod = \"pkg\"\nnames = { dnf = \"tmux\" }\n";
        fx.module(pkg, &[]);
        fx.module(&config_module("conf", "", "a"), &[("a", "1")]);
        fx.settings.enable("tmux");
        fx.settings.enable("conf");
        let lock = Lockfile::default();

        let system = fx.env(Some(PkgManager::Dnf), true);
        assert_eq!(
            modules_needing_root(&fx.manifests, &fx.settings, &system, &lock).unwrap(),
            vec!["tmux"]
        );

        // pacote liberado pela regra do "lembrar o sudo": não pede; outro pacote, sim
        let only_tmux = |p: &str| p == "tmux";
        let only_git = |p: &str| p == "git";
        assert!(modules_needing_root_except(&fx.manifests, &fx.settings, &system, &lock, &only_tmux)
            .unwrap()
            .is_empty());
        assert_eq!(
            modules_needing_root_except(&fx.manifests, &fx.settings, &system, &lock, &only_git).unwrap(),
            vec!["tmux"]
        );

        // modo --user, sem gerenciador, ou já root: nunca precisa pedir
        let user = fx.env(Some(PkgManager::Dnf), false);
        assert!(modules_needing_root(&fx.manifests, &fx.settings, &user, &lock).unwrap().is_empty());
        let mut root = fx.env(Some(PkgManager::Dnf), true);
        root.privilege = Privilege::Root;
        assert!(modules_needing_root(&fx.manifests, &fx.settings, &root, &lock).unwrap().is_empty());
        let none = fx.env(None, true);
        assert!(modules_needing_root(&fx.manifests, &fx.settings, &none, &lock).unwrap().is_empty());

        // já instalado por nós: o sync não pede root
        let mut installed = Lockfile::default();
        installed.record(
            "tmux",
            LockedModule {
                method: "pkg:dnf".to_string(),
                version: None,
                sha256: None,
                installed_at: 1,
                paths: vec![],
                pin: None,
            },
        );
        assert!(modules_needing_root(&fx.manifests, &fx.settings, &system, &installed).unwrap().is_empty());
    }

    #[cfg(unix)]
    fn add_hook(fx: &Fx, index: usize, name: &str, body: &str) {
        let dir = fx.manifests[index].1.join("hooks");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), body).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn hooks_run_after_configs_and_report_their_outcome() {
        let mut fx = Fx::new();
        let toml = format!(
            "{}[[hook]]\nname = \"mark\"\nscript = \"hooks/mark.sh\"\non = \"once\"\n",
            config_module("app", "", "a.conf")
        );
        fx.module(&toml, &[("a.conf", "x\n")]);
        add_hook(&fx, 0, "mark.sh", "echo \"$HIRAKU_CHANGED\" > \"$HIRAKU_HOME/mark.txt\"\n");
        fx.settings.enable("app");
        let env = fx.env(None, false);

        let report = fx.run(&env, &mut NoElevation, &mut VecSink::default()).unwrap();
        let app = by_id(&report, "app");
        assert_eq!(app.hooks.len(), 1);
        assert_eq!(app.hooks[0].outcome, "ran");
        assert_eq!(fs::read_to_string(fx.home.join("mark.txt")).unwrap().trim(), "1");
        assert!(app.error.is_none());

        // `once`: o segundo sync não executa nem lista o hook
        let again = fx.run(&env, &mut NoElevation, &mut VecSink::default()).unwrap();
        assert!(by_id(&again, "app").hooks.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn quiet_configs_do_not_trigger_change_hooks() {
        let mut fx = Fx::new();
        let toml = "schema = 1\nid = \"ed\"\nname = \"ed\"\n\
            [options.tab]\ntype = \"number\"\nmin = 1\nmax = 8\ndefault = 4\n\
            [[config]]\nsrc = \"files/main.conf\"\ndest = { unix = \"~/.config/ed/main.conf\" }\n\
            [[config]]\nsrc = \"files/opts.json\"\ndest = { unix = \"~/.config/ed/opts.json\" }\ntemplate = true\ntriggers_hooks = false\n\
            [[hook]]\nname = \"boot\"\nscript = \"hooks/boot.sh\"\n";
        fx.module(toml, &[("main.conf", "x\n"), ("opts.json", "{ \"tab\": {{ tab }} }\n")]);
        add_hook(&fx, 0, "boot.sh", "echo ran >> \"$HIRAKU_HOME/boot.log\"\n");
        fx.settings.enable("ed");
        let env = fx.env(None, false);
        let runs = |fx: &Fx| fs::read_to_string(fx.home.join("boot.log")).unwrap_or_default().lines().count();

        fx.run(&env, &mut NoElevation, &mut VecSink::default()).unwrap();
        assert_eq!(runs(&fx), 1, "primeira aplicação: main.conf foi criado");

        // Só a opção mudou: o arquivo quieto é regravado, o hook não roda.
        fx.settings.set_option("ed", "tab", "2");
        let report = fx.run(&env, &mut NoElevation, &mut VecSink::default()).unwrap();
        assert!(by_id(&report, "ed").configs.iter().any(|c| c.outcome == "Updated"));
        assert_eq!(fs::read_to_string(fx.home.join(".config/ed/opts.json")).unwrap().trim(), "{ \"tab\": 2 }");
        assert_eq!(runs(&fx), 1, "mudar só o arquivo quieto não dispara o hook");
    }

    #[cfg(unix)]
    #[test]
    fn a_failing_required_hook_marks_the_module_and_blocks_dependents() {
        let mut fx = Fx::new();
        let base = format!(
            "{}[[hook]]\nname = \"boom\"\nscript = \"hooks/boom.sh\"\non = \"always\"\n",
            config_module("base", "", "a.conf")
        );
        fx.module(&base, &[("a.conf", "x\n")]);
        add_hook(&fx, 0, "boom.sh", "exit 1\n");
        fx.module(&config_module("child", "\"base\"", "c.conf"), &[("c.conf", "y\n")]);
        fx.settings.enable("child");
        let env = fx.env(None, false);

        let report = fx.run(&env, &mut NoElevation, &mut VecSink::default()).unwrap();
        let base = by_id(&report, "base");
        assert!(base.error.as_deref().unwrap().contains("boom"));
        assert!(base.hooks[0].outcome.starts_with("failed"));
        assert_eq!(by_id(&report, "child").status, InstallStatus::Skipped);
        assert!(report.has_failures());
    }

    #[cfg(unix)]
    #[test]
    fn a_failing_optional_hook_is_only_a_warning() {
        let mut fx = Fx::new();
        let toml = format!(
            "{}[[hook]]\nname = \"meh\"\nscript = \"hooks/meh.sh\"\non = \"always\"\noptional = true\n",
            config_module("app", "", "a.conf")
        );
        fx.module(&toml, &[("a.conf", "x\n")]);
        add_hook(&fx, 0, "meh.sh", "exit 1\n");
        fx.settings.enable("app");
        let report = fx
            .run(&fx.env(None, false), &mut NoElevation, &mut VecSink::default())
            .unwrap();
        assert!(by_id(&report, "app").error.is_none());
        assert!(by_id(&report, "app").hooks[0].outcome.starts_with("failed"));
        assert!(!report.has_failures());
    }

    #[test]
    fn only_one_sync_can_run_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let first = SyncLock::acquire(dir.path()).unwrap();
        assert!(matches!(SyncLock::acquire(dir.path()), Err(Error::Locked(_))));
        drop(first);
        assert!(SyncLock::acquire(dir.path()).is_ok());
    }

    #[test]
    fn a_held_lock_blocks_run_sync_and_is_released_afterwards() {
        let fx = Fx::new();
        let env = fx.env(None, false);
        let held = SyncLock::acquire(&fx.state_dir).unwrap();
        assert!(matches!(
            fx.run(&env, &mut NoElevation, &mut VecSink::default()),
            Err(Error::Locked(_))
        ));
        drop(held);
        assert!(fx.run(&env, &mut NoElevation, &mut VecSink::default()).is_ok());
        assert!(!fx.state_dir.join("sync.lock").exists());
    }

    #[test]
    fn log_lines_are_appended_and_rotated() {
        let dir = tempfile::tempdir().unwrap();
        append_log(dir.path(), "primeira");
        append_log(dir.path(), "segunda");
        let text = fs::read_to_string(dir.path().join("sync.log")).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("primeira"));

        fs::write(dir.path().join("sync.log"), vec![b'x'; 600 * 1024]).unwrap();
        append_log(dir.path(), "depois da rotação");
        assert!(dir.path().join("sync.log.old").exists());
        assert_eq!(
            fs::read_to_string(dir.path().join("sync.log")).unwrap().lines().count(),
            1
        );
    }
}
