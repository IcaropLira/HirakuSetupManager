//! Linha do tempo: toda mudança que o hiraku faz vira uma entrada recuperável.
//!
//! - **Preferências** (`settings.toml`): o antes e o depois ficam guardados. Dá para
//!   *desfazer* só aquela mudança (o resto feito depois fica como está) ou *voltar
//!   àquele ponto* (o settings inteiro como estava).
//! - **Sync**: o conteúdo de cada arquivo de config antes e depois de ser gravado,
//!   e os programas instalados/atualizados. Dá para ver o diff e restaurar um arquivo.
//!
//! Tudo em `<estado>/history/`: `timeline.jsonl` (uma entrada por linha, só cresce,
//! com as `MAX_ENTRIES` mais novas) e `blobs/<sha256>` (conteúdos, sem repetição;
//! os que nenhuma entrada usa mais são apagados).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{io_err, Error, Result};
use crate::lockfile::now_secs;
use crate::manifest::{Manifest, OptionDef, OptionKind};
use crate::settings::{Mode, Settings};

/// Entradas guardadas (as mais velhas saem).
pub const MAX_ENTRIES: usize = 300;
/// Arquivo maior que isso não é guardado (a entrada diz que mudou, sem o conteúdo).
pub const MAX_BLOB: usize = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Mudança de preferências (opção, módulo, estilo, modo, pin).
    Settings,
    /// Um sync que gravou arquivos ou instalou/atualizou programas.
    Sync,
    /// Desfazer ou voltar a um ponto (também é uma mudança de preferências).
    Restore,
    /// Um arquivo restaurado a partir da linha do tempo.
    File,
    /// Mudança fora das preferências: área de trabalho, inicialização, serviços.
    /// Guarda o antes e o depois de cada coisa em `system`.
    System,
}

/// Uma coisa mudada fora das preferências, com o valor de antes e o de depois.
/// `key` diz o quê (ex.: "gs|org.gnome.desktop.interface|gtk-theme",
/// "autostart|discord.desktop", "svc|syncthing.service|enabled"); quem sabe aplicar
/// cada tipo é o `hiraku-hub`. `None` = não existia (ex.: arquivo de autostart).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemChange {
    pub key: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileChange {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    /// sha256 do conteúdo antes (`None` = o arquivo não existia).
    pub before: Option<String>,
    /// sha256 do conteúdo depois (`None` = o arquivo foi apagado).
    pub after: Option<String>,
    /// Grande demais para guardar: dá para ver que mudou, não para restaurar.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub too_big: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    /// Segundos Unix.
    pub at: u64,
    pub kind: Kind,
    pub title: String,
    /// Quem fez: "app", "terminal", "tui", "agendado".
    #[serde(default)]
    pub source: String,
    /// Uma linha por mudança, já em português ("Neovim · Tema: Nord → Kanagawa").
    #[serde(default)]
    pub changes: Vec<String>,
    /// Módulos afetados (o sync depois de desfazer roda só neles).
    #[serde(default)]
    pub modules: Vec<String>,
    /// sha256 do settings.toml antes/depois (entradas de preferências).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FileChange>,
    /// Entrada que esta desfaz ou restaura.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restores: Option<u64>,
    /// Entradas `System`: o antes e o depois de cada coisa.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub system: Vec<SystemChange>,
}

impl Entry {
    /// Dá para desfazer só esta mudança (tem o antes e o depois das preferências)?
    pub fn undoable(&self) -> bool {
        matches!(self.kind, Kind::Settings | Kind::Restore) && self.before.is_some() && self.after.is_some()
    }

    /// Mudança do sistema que dá para desfazer (tem o antes de cada coisa).
    pub fn system_undoable(&self) -> bool {
        self.kind == Kind::System && !self.system.is_empty()
    }
}

pub struct History {
    dir: PathBuf,
}

impl History {
    pub fn new(state_dir: &Path) -> History {
        History { dir: state_dir.join("history") }
    }

    fn timeline(&self) -> PathBuf {
        self.dir.join("timeline.jsonl")
    }

    fn blob_path(&self, sha: &str) -> Option<PathBuf> {
        (sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit())).then(|| self.dir.join("blobs").join(sha))
    }

    /// Da mais velha para a mais nova. Linhas estragadas são puladas.
    pub fn entries(&self) -> Vec<Entry> {
        fs::read_to_string(self.timeline())
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    pub fn get(&self, id: u64) -> Option<Entry> {
        self.entries().into_iter().find(|e| e.id == id)
    }

    /// Guarda um conteúdo e devolve o sha256 dele.
    pub fn put_blob(&self, bytes: &[u8]) -> Result<String> {
        let sha = hex(&Sha256::digest(bytes));
        let path = self.dir.join("blobs").join(&sha);
        if !path.exists() {
            let dir = self.dir.join("blobs");
            fs::create_dir_all(&dir).map_err(io_err(&dir))?;
            let tmp = path.with_extension("tmp");
            fs::write(&tmp, bytes).map_err(io_err(&tmp))?;
            fs::rename(&tmp, &path).map_err(io_err(&path))?;
        }
        Ok(sha)
    }

    pub fn blob(&self, sha: &str) -> Option<Vec<u8>> {
        fs::read(self.blob_path(sha)?).ok()
    }

    /// Registra uma mudança do sistema (nada se nenhuma coisa mudou de fato).
    pub fn record_system(&self, title: &str, changes: Vec<String>, system: Vec<SystemChange>, source: &str, restores: Option<u64>) -> Result<Option<Entry>> {
        let system: Vec<SystemChange> = system.into_iter().filter(|c| c.before != c.after).collect();
        if system.is_empty() {
            return Ok(None);
        }
        self.append(Entry {
            id: 0,
            at: 0,
            kind: Kind::System,
            title: title.to_string(),
            source: source.to_string(),
            changes,
            modules: Vec::new(),
            before: None,
            after: None,
            files: Vec::new(),
            restores,
            system,
        })
        .map(Some)
    }

    /// Acrescenta a entrada (com id e hora) e mantém só as `MAX_ENTRIES` mais novas.
    pub fn append(&self, mut entry: Entry) -> Result<Entry> {
        fs::create_dir_all(&self.dir).map_err(io_err(&self.dir))?;
        let mut all = self.entries();
        entry.id = all.last().map_or(1, |e| e.id + 1);
        if entry.at == 0 {
            entry.at = now_secs();
        }
        let line = serde_json::to_string(&entry).map_err(|e| Error::Serialize(e.to_string()))?;
        if all.len() + 1 > MAX_ENTRIES {
            all.push(entry.clone());
            let keep = &all[all.len() - MAX_ENTRIES..];
            let text: String = keep
                .iter()
                .filter_map(|e| serde_json::to_string(e).ok())
                .map(|l| l + "\n")
                .collect();
            let tmp = self.timeline().with_extension("tmp");
            fs::write(&tmp, text).map_err(io_err(&tmp))?;
            fs::rename(&tmp, self.timeline()).map_err(io_err(&self.timeline()))?;
            self.gc(keep);
        } else {
            let path = self.timeline();
            let mut f = fs::OpenOptions::new().create(true).append(true).open(&path).map_err(io_err(&path))?;
            f.write_all(format!("{line}\n").as_bytes()).map_err(io_err(&path))?;
        }
        Ok(entry)
    }

    /// Apaga os blobs que nenhuma entrada usa.
    fn gc(&self, keep: &[Entry]) {
        let used: BTreeSet<&str> = keep
            .iter()
            .flat_map(|e| {
                [e.before.as_deref(), e.after.as_deref()]
                    .into_iter()
                    .chain(e.files.iter().flat_map(|f| [f.before.as_deref(), f.after.as_deref()]))
            })
            .flatten()
            .collect();
        if let Ok(rd) = fs::read_dir(self.dir.join("blobs")) {
            for item in rd.flatten() {
                let name = item.file_name().to_string_lossy().to_string();
                if !used.contains(name.as_str()) {
                    let _ = fs::remove_file(item.path());
                }
            }
        }
    }

    /// Registra uma mudança de preferências (nada se o settings não mudou).
    pub fn record_settings(
        &self,
        before: &Settings,
        after: &Settings,
        manifests: &[&Manifest],
        title: Option<&str>,
        source: &str,
        kind: Kind,
        restores: Option<u64>,
    ) -> Result<Option<Entry>> {
        let b = settings_text(before)?;
        let a = settings_text(after)?;
        if a == b {
            return Ok(None);
        }
        let (changes, modules) = describe(before, after, manifests);
        let title = title.map(str::to_string).unwrap_or_else(|| auto_title(&changes, &modules, manifests));
        let entry = Entry {
            id: 0,
            at: 0,
            kind,
            title,
            source: source.to_string(),
            changes,
            modules,
            before: Some(self.put_blob(b.as_bytes())?),
            after: Some(self.put_blob(a.as_bytes())?),
            files: Vec::new(),
            restores,
            system: Vec::new(),
        };
        self.append(entry).map(Some)
    }

    /// Registra um sync: os arquivos que ele mudou (capturados por `Capture`) e os
    /// programas instalados/atualizados. Nada se o sync não mudou nada.
    pub fn record_sync(&self, captured: Captured, installed: &[String], source: &str) -> Result<Option<Entry>> {
        let mut files = Vec::new();
        for (path, (module, before)) in captured {
            let after = match fs::read(&path) {
                Ok(bytes) if bytes.len() > MAX_BLOB => Before::TooBig,
                Ok(bytes) => Before::Content(bytes),
                Err(_) => Before::Missing,
            };
            if before == after {
                continue;
            }
            let too_big = matches!(before, Before::TooBig) || matches!(after, Before::TooBig);
            let store = |b: &Before| -> Result<Option<String>> {
                match b {
                    Before::Content(bytes) => self.put_blob(bytes).map(Some),
                    Before::Missing | Before::TooBig => Ok(None),
                }
            };
            files.push(FileChange {
                path: path.display().to_string(),
                module,
                before: store(&before)?,
                after: store(&after)?,
                too_big,
            });
        }
        if files.is_empty() && installed.is_empty() {
            return Ok(None);
        }
        let mut modules: Vec<String> = files.iter().filter_map(|f| f.module.clone()).chain(installed.iter().map(|s| s.split(' ').next().unwrap_or(s).to_string())).collect();
        modules.sort();
        modules.dedup();
        let mut parts = Vec::new();
        if !files.is_empty() {
            parts.push(plural(files.len(), "arquivo de config", "arquivos de config"));
        }
        if !installed.is_empty() {
            parts.push(plural(installed.len(), "programa instalado ou atualizado", "programas instalados ou atualizados"));
        }
        let mut changes: Vec<String> = installed.to_vec();
        changes.extend(files.iter().map(|f| {
            let what = match (&f.before, &f.after, f.too_big) {
                (_, _, true) => "mudou (grande demais para guardar)",
                (None, Some(_), _) => "criado",
                (Some(_), None, _) => "apagado",
                _ => "atualizado",
            };
            format!("{} {what}", f.path)
        }));
        let entry = Entry {
            id: 0,
            at: 0,
            kind: Kind::Sync,
            title: format!("Sync: {}", parts.join(", ")),
            source: source.to_string(),
            changes,
            modules,
            before: None,
            after: None,
            files,
            restores: None,
            system: Vec::new(),
        };
        self.append(entry).map(Some)
    }

    fn settings_blob(&self, sha: Option<&str>) -> Result<Settings> {
        let sha = sha.ok_or_else(|| Error::Unsupported("esta entrada não guardou as preferências".to_string()))?;
        let bytes = self
            .blob(sha)
            .ok_or_else(|| Error::Unsupported("o conteúdo desta entrada não existe mais (histórico limpo)".to_string()))?;
        toml::from_str(&String::from_utf8_lossy(&bytes)).map_err(|source| Error::Parse { origin: format!("histórico {sha}"), source })
    }
}

/// Grava o settings e registra a mudança na linha do tempo. A gravação vale mesmo
/// se o registro falhar (o histórico nunca impede de salvar).
pub fn save_settings(
    settings_file: &Path,
    state_dir: &Path,
    new: &Settings,
    manifests: &[&Manifest],
    title: Option<&str>,
    source: &str,
) -> Result<Option<Entry>> {
    let old = Settings::load(settings_file).unwrap_or_default();
    new.save(settings_file)?;
    Ok(History::new(state_dir)
        .record_settings(&old, new, manifests, title, source, Kind::Settings, None)
        .unwrap_or(None))
}

/// Como desfazer/restaurar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restore {
    /// Desfaz só o que a entrada mudou, por cima das preferências atuais.
    Undo,
    /// Volta as preferências inteiras para como ficaram logo depois da entrada.
    Point,
}

/// Desfaz uma entrada ou volta ao ponto dela. Registra isso como entrada nova (que
/// também pode ser desfeita) e devolve os módulos que precisam de sync.
pub fn restore_settings(
    settings_file: &Path,
    state_dir: &Path,
    id: u64,
    how: Restore,
    manifests: &[&Manifest],
    source: &str,
) -> Result<(Option<Entry>, Vec<String>)> {
    let h = History::new(state_dir);
    let entry = h.get(id).ok_or_else(|| Error::Unsupported(format!("a entrada {id} não existe no histórico")))?;
    if !entry.undoable() {
        return Err(Error::Unsupported("esta entrada não mudou preferências (é de sync ou de arquivo)".to_string()));
    }
    let current = Settings::load(settings_file)?;
    let (target, title) = match how {
        Restore::Undo => {
            let before = h.settings_blob(entry.before.as_deref())?;
            let after = h.settings_blob(entry.after.as_deref())?;
            (revert(&current, &before, &after), format!("Desfeito: {}", entry.title))
        }
        Restore::Point => (h.settings_blob(entry.after.as_deref())?, format!("Voltou para: {}", entry.title)),
    };
    let (_, modules) = describe(&current, &target, manifests);
    target.save(settings_file)?;
    let recorded = h.record_settings(&current, &target, manifests, Some(&title), source, Kind::Restore, Some(id))?;
    Ok((recorded, modules))
}

/// `current` com o que mudou de `before` para `after` desfeito: só essas chaves, e só
/// as que ainda estão como a mudança deixou (o que foi mudado de novo depois fica).
pub fn revert(current: &Settings, before: &Settings, after: &Settings) -> Settings {
    let mut out = current.clone();
    // módulos ligados/desligados
    for m in &after.modules {
        if !before.modules.contains(m) && current.modules.contains(m) {
            out.disable(m);
        }
    }
    for m in &before.modules {
        if !after.modules.contains(m) && !current.modules.contains(m) {
            out.enable(m);
        }
    }
    // opções
    let modules: BTreeSet<&String> = before.options.keys().chain(after.options.keys()).collect();
    for module in modules {
        let empty = BTreeMap::new();
        let b = before.options.get(module).unwrap_or(&empty);
        let a = after.options.get(module).unwrap_or(&empty);
        let now = current.options.get(module).unwrap_or(&empty);
        let keys: BTreeSet<&String> = b.keys().chain(a.keys()).collect();
        for key in keys {
            if b.get(key) == a.get(key) || now.get(key) != a.get(key) {
                continue;
            }
            match b.get(key) {
                Some(v) => out.set_option(module, key, v),
                None => {
                    if let Some(opts) = out.options.get_mut(module) {
                        opts.remove(key);
                        if opts.is_empty() {
                            out.options.remove(module);
                        }
                    }
                }
            }
        }
    }
    // pins, modo, registry
    let pins: BTreeSet<&String> = before.pins.keys().chain(after.pins.keys()).collect();
    for p in pins {
        if before.pins.get(p) != after.pins.get(p) && current.pins.get(p) == after.pins.get(p) {
            match before.pins.get(p) {
                Some(v) => {
                    out.pins.insert(p.clone(), v.clone());
                }
                None => {
                    out.pins.remove(p);
                }
            }
        }
    }
    if before.mode != after.mode && current.mode == after.mode {
        out.mode = before.mode;
    }
    if before.registry_url != after.registry_url && current.registry_url == after.registry_url {
        out.registry_url = before.registry_url.clone();
    }
    out
}

/// Diff (unificado) de um arquivo de uma entrada: antes → depois.
pub fn file_diff(state_dir: &Path, id: u64, path: &str) -> Result<String> {
    let h = History::new(state_dir);
    let entry = h.get(id).ok_or_else(|| Error::Unsupported(format!("a entrada {id} não existe no histórico")))?;
    let f = entry
        .files
        .iter()
        .find(|f| f.path == path)
        .ok_or_else(|| Error::Unsupported(format!("{path} não está nesta entrada")))?;
    if f.too_big {
        return Ok("(arquivo grande demais: o conteúdo não foi guardado)".to_string());
    }
    let read = |sha: &Option<String>| -> String {
        sha.as_deref().and_then(|s| h.blob(s)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    };
    let (a, b) = (read(&f.before), read(&f.after));
    let patch = diffy::create_patch(&a, &b);
    Ok(patch.to_string())
}

/// Grava de volta o conteúdo que um arquivo tinha antes (`Undo`) ou depois (`Point`)
/// da entrada. O conteúdo atual entra no histórico, então isso também se desfaz.
pub fn restore_file(state_dir: &Path, id: u64, path: &str, how: Restore, source: &str) -> Result<Entry> {
    let h = History::new(state_dir);
    let entry = h.get(id).ok_or_else(|| Error::Unsupported(format!("a entrada {id} não existe no histórico")))?;
    let f = entry
        .files
        .iter()
        .find(|f| f.path == path)
        .ok_or_else(|| Error::Unsupported(format!("{path} não está nesta entrada")))?;
    if f.too_big {
        return Err(Error::Unsupported("o conteúdo deste arquivo não foi guardado (grande demais)".to_string()));
    }
    let want = match how {
        Restore::Undo => &f.before,
        Restore::Point => &f.after,
    };
    let dest = PathBuf::from(path);
    let current = fs::read(&dest).ok();
    let current_sha = match &current {
        Some(bytes) if bytes.len() <= MAX_BLOB => Some(h.put_blob(bytes)?),
        Some(_) => return Err(Error::Unsupported("o arquivo atual é grande demais para guardar antes de trocar".to_string())),
        None => None,
    };
    match want {
        Some(sha) => {
            let bytes = h.blob(sha).ok_or_else(|| Error::Unsupported("o conteúdo guardado não existe mais".to_string()))?;
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(io_err(parent))?;
            }
            let tmp = dest.with_extension("hiraku-restore");
            fs::write(&tmp, &bytes).map_err(io_err(&tmp))?;
            fs::rename(&tmp, &dest).map_err(io_err(&dest))?;
        }
        None => {
            if dest.exists() {
                fs::remove_file(&dest).map_err(io_err(&dest))?;
            }
        }
    }
    h.append(Entry {
        id: 0,
        at: 0,
        kind: Kind::File,
        title: format!("Arquivo restaurado: {}", dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        source: source.to_string(),
        changes: vec![format!("{path} voltou ao conteúdo {} da entrada {id}", if how == Restore::Undo { "de antes" } else { "de depois" })],
        modules: f.module.clone().into_iter().collect(),
        before: None,
        after: None,
        files: vec![FileChange { path: path.to_string(), module: f.module.clone(), before: current_sha, after: want.clone(), too_big: false }],
        restores: Some(id),
        system: Vec::new(),
    })
}

// ------------------------------------------------------------------ captura dos arquivos gravados

/// O que havia num arquivo antes de o sync gravar por cima.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Before {
    Missing,
    Content(Vec<u8>),
    TooBig,
}

/// caminho -> (módulo, conteúdo antes)
pub type Captured = BTreeMap<PathBuf, (Option<String>, Before)>;

struct CaptureState {
    module: Option<String>,
    files: Captured,
}

thread_local! {
    static CAPTURE: RefCell<Option<CaptureState>> = const { RefCell::new(None) };
}

/// Enquanto viver (na thread do sync), toda gravação de config guarda o conteúdo
/// de antes do arquivo. `finish` devolve o que foi capturado.
pub struct Capture(());

impl Capture {
    pub fn begin() -> Capture {
        CAPTURE.with(|c| *c.borrow_mut() = Some(CaptureState { module: None, files: BTreeMap::new() }));
        Capture(())
    }

    /// Módulo das próximas gravações (para agrupar na linha do tempo).
    pub fn module(&self, id: &str) {
        CAPTURE.with(|c| {
            if let Some(s) = c.borrow_mut().as_mut() {
                s.module = Some(id.to_string());
            }
        });
    }

    pub fn finish(self) -> Captured {
        CAPTURE.with(|c| c.borrow_mut().take().map(|s| s.files).unwrap_or_default())
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        CAPTURE.with(|c| *c.borrow_mut() = None);
    }
}

/// Chamado antes de gravar/apagar `path`: guarda o conteúdo atual (só a 1ª vez).
pub(crate) fn observe_write(path: &Path) {
    CAPTURE.with(|c| {
        if let Some(s) = c.borrow_mut().as_mut() {
            let module = s.module.clone();
            s.files.entry(path.to_path_buf()).or_insert_with(|| {
                let before = match fs::metadata(path) {
                    Ok(m) if m.len() as usize > MAX_BLOB => Before::TooBig,
                    Ok(m) if m.is_file() => fs::read(path).map(Before::Content).unwrap_or(Before::Missing),
                    _ => Before::Missing,
                };
                (module, before)
            });
        }
    });
}

// ------------------------------------------------------------------ descrição das mudanças

fn settings_text(s: &Settings) -> Result<String> {
    toml::to_string_pretty(s).map_err(|e| Error::Serialize(e.to_string()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn module_name<'a>(manifests: &'a [&Manifest], id: &'a str) -> &'a str {
    manifests.iter().find(|m| m.id == id).map_or(id, |m| m.name.as_str())
}

fn short(v: &str) -> String {
    let one_line = v.replace('\n', " ⏎ ");
    if one_line.chars().count() > 40 {
        format!("{}…", one_line.chars().take(39).collect::<String>())
    } else {
        one_line
    }
}

fn value_text(def: Option<&OptionDef>, v: Option<&String>) -> String {
    let Some(def) = def else { return v.map_or("(padrão)".to_string(), |v| short(v)) };
    let (raw, is_default) = match v {
        Some(v) => (v.clone(), false),
        None => (def.default_text(), true),
    };
    let shown = match &def.kind {
        OptionKind::Choice { labels, .. } => labels.get(&raw).cloned().unwrap_or_else(|| raw.clone()),
        OptionKind::Bool { .. } => (if raw == "true" { "ligado" } else { "desligado" }).to_string(),
        OptionKind::Keymaps { .. } => {
            let n = serde_json::from_str::<Vec<serde_json::Value>>(&raw).map_or(0, |v| v.len());
            plural(n, "atalho", "atalhos")
        }
        OptionKind::Text { .. } if raw.is_empty() => "(vazio)".to_string(),
        _ => short(&raw),
    };
    if is_default {
        format!("{shown} (padrão)")
    } else {
        shown
    }
}

/// Uma linha por mudança e os módulos afetados.
pub fn describe(before: &Settings, after: &Settings, manifests: &[&Manifest]) -> (Vec<String>, Vec<String>) {
    let mut lines = Vec::new();
    let mut modules = BTreeSet::new();
    for m in &after.modules {
        if !before.modules.contains(m) {
            lines.push(format!("{} habilitado", module_name(manifests, m)));
            modules.insert(m.clone());
        }
    }
    for m in &before.modules {
        if !after.modules.contains(m) {
            lines.push(format!("{} desabilitado", module_name(manifests, m)));
            modules.insert(m.clone());
        }
    }
    let ids: BTreeSet<&String> = before.options.keys().chain(after.options.keys()).collect();
    for id in ids {
        let empty = BTreeMap::new();
        let b = before.options.get(id).unwrap_or(&empty);
        let a = after.options.get(id).unwrap_or(&empty);
        let manifest = manifests.iter().find(|m| &m.id == id);
        // na ordem do manifest (é a ordem da tela); chaves que ele não conhece por último
        let mut keys: Vec<&String> = b.keys().chain(a.keys()).collect::<BTreeSet<_>>().into_iter().collect();
        if let Some(m) = manifest {
            keys.sort_by_key(|k| m.options.get_index_of(k.as_str()).unwrap_or(usize::MAX));
        }
        for key in keys {
            if b.get(key) == a.get(key) {
                continue;
            }
            let def = manifest.and_then(|m| m.options.get(key.as_str()));
            modules.insert(id.clone());
            // valor explícito igual ao padrão (um estilo grava assim): não mudou nada na prática
            let effective = |v: Option<&String>| v.cloned().or_else(|| def.map(OptionDef::default_text));
            if effective(b.get(key)) == effective(a.get(key)) {
                continue;
            }
            let label = def.and_then(|d| d.label.clone()).unwrap_or_else(|| key.clone());
            lines.push(format!(
                "{} · {label}: {} → {}",
                module_name(manifests, id),
                value_text(def, b.get(key)),
                value_text(def, a.get(key))
            ));
        }
    }
    let pins: BTreeSet<&String> = before.pins.keys().chain(after.pins.keys()).collect();
    for p in pins {
        match (before.pins.get(p), after.pins.get(p)) {
            (b, a) if b == a => {}
            (_, Some(v)) => lines.push(format!("{}: versão fixada em {v}", module_name(manifests, p))),
            (_, None) => lines.push(format!("{}: volta a acompanhar o registry", module_name(manifests, p))),
        }
        if before.pins.get(p) != after.pins.get(p) {
            modules.insert(p.clone());
        }
    }
    if before.mode != after.mode {
        let name = |m: Option<Mode>| match m {
            Some(Mode::User) => "só no meu usuário",
            Some(Mode::System) => "sistema, com sudo",
            None => "automático",
        };
        lines.push(format!("Modo de instalação: {} → {}", name(before.mode), name(after.mode)));
    }
    if before.registry_url != after.registry_url {
        lines.push("Endereço do registry alterado".to_string());
    }
    (lines, modules.into_iter().collect())
}

fn auto_title(changes: &[String], modules: &[String], manifests: &[&Manifest]) -> String {
    for (suffix, word) in [(" habilitado", "Habilitados"), (" desabilitado", "Desabilitados")] {
        if changes.len() > 1 && changes.iter().all(|c| c.ends_with(suffix)) {
            let names: Vec<&str> = changes.iter().map(|c| c.trim_end_matches(suffix)).collect();
            return format!("{word}: {}", names.join(", "));
        }
    }
    match (changes, modules) {
        ([one], _) => one.clone(),
        ([], _) => "Preferências".to_string(),
        (many, [m]) => format!("{}: {}", module_name(manifests, m), plural(many.len(), "mudança", "mudanças")),
        (many, _) => plural(many.len(), "mudança", "mudanças"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NVIM: &str = r##"
schema = 1
id = "nvim"
name = "Neovim"
[options.colorscheme]
type = "choice"
values = ["auto", "nord", "kanagawa"]
default = "auto"
label = "Tema"
labels = { nord = "Nord", kanagawa = "Kanagawa" }
[options.number]
type = "bool"
default = true
label = "Numeração"
[options.keymaps]
type = "keymaps"
label = "Atalhos"
"##;

    fn nvim() -> Manifest {
        Manifest::from_toml_str(NVIM, "nvim").unwrap()
    }

    fn settings(pairs: &[(&str, &str, &str)], modules: &[&str]) -> Settings {
        let mut s = Settings::default();
        for m in modules {
            s.enable(m);
        }
        for (m, k, v) in pairs {
            s.set_option(m, k, v);
        }
        s
    }

    #[test]
    fn describes_changes_with_labels() {
        let m = nvim();
        let before = settings(&[], &["nvim"]);
        let after = settings(&[("nvim", "colorscheme", "kanagawa"), ("nvim", "number", "false"), ("nvim", "keymaps", r#"[{"lhs":"a"}]"#)], &["nvim", "tmux"]);
        let (lines, modules) = describe(&before, &after, &[&m]);
        assert_eq!(
            lines,
            [
                "tmux habilitado",
                "Neovim · Tema: auto (padrão) → Kanagawa",
                "Neovim · Numeração: ligado (padrão) → desligado",
                "Neovim · Atalhos: 0 atalhos (padrão) → 1 atalho",
            ]
        );
        assert_eq!(modules, ["nvim", "tmux"]);
        assert_eq!(auto_title(&lines[1..2], &["nvim".into()], &[&m]), "Neovim · Tema: auto (padrão) → Kanagawa");
        assert_eq!(auto_title(&lines[1..], &["nvim".into()], &[&m]), "Neovim: 3 mudanças");
        let two = settings(&[], &["nvim", "tmux"]);
        let (l, _) = describe(&Settings::default(), &two, &[&m]);
        assert_eq!(auto_title(&l, &[], &[&m]), "Habilitados: Neovim, tmux");
        // valor explícito igual ao padrão não aparece como mudança
        let (l, _) = describe(&before, &settings(&[("nvim", "number", "true")], &["nvim"]), &[&m]);
        assert!(l.is_empty(), "{l:?}");
    }

    #[test]
    fn save_records_only_real_changes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.toml");
        let m = nvim();
        let s1 = settings(&[("nvim", "colorscheme", "nord")], &["nvim"]);
        let e = save_settings(&file, dir.path(), &s1, &[&m], None, "app").unwrap().unwrap();
        assert_eq!(e.id, 1);
        assert_eq!(e.kind, Kind::Settings);
        assert!(save_settings(&file, dir.path(), &s1, &[&m], None, "app").unwrap().is_none(), "nada mudou: nada registrado");
        let s2 = settings(&[("nvim", "colorscheme", "kanagawa")], &["nvim"]);
        let e2 = save_settings(&file, dir.path(), &s2, &[&m], Some("Estilo X"), "terminal").unwrap().unwrap();
        assert_eq!((e2.id, e2.title.as_str(), e2.source.as_str()), (2, "Estilo X", "terminal"));
        assert_eq!(e2.changes, ["Neovim · Tema: Nord → Kanagawa"]);
        assert_eq!(History::new(dir.path()).entries().len(), 2);
    }

    /// Desfazer volta só o que a entrada mudou; o que veio depois fica.
    #[test]
    fn undo_reverts_only_that_change_and_can_be_undone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.toml");
        let m = nvim();
        let refs = [&m];
        save_settings(&file, dir.path(), &settings(&[], &["nvim"]), &refs, None, "app").unwrap();
        let theme = save_settings(&file, dir.path(), &settings(&[("nvim", "colorscheme", "nord")], &["nvim"]), &refs, None, "app").unwrap().unwrap();
        save_settings(&file, dir.path(), &settings(&[("nvim", "colorscheme", "nord"), ("nvim", "number", "false")], &["nvim", "tmux"]), &refs, None, "app").unwrap();

        let (undo, modules) = restore_settings(&file, dir.path(), theme.id, Restore::Undo, &refs, "app").unwrap();
        let now = Settings::load(&file).unwrap();
        assert_eq!(now.options["nvim"].get("colorscheme"), None, "tema voltou ao padrão");
        assert_eq!(now.options["nvim"]["number"], "false", "mudança posterior ficou");
        assert!(now.modules.contains(&"tmux".to_string()));
        assert_eq!(modules, ["nvim"]);
        let undo = undo.unwrap();
        assert_eq!(undo.kind, Kind::Restore);
        assert_eq!(undo.restores, Some(theme.id));
        assert!(undo.title.starts_with("Desfeito: "));

        // desfazer o desfazer
        restore_settings(&file, dir.path(), undo.id, Restore::Undo, &refs, "app").unwrap();
        assert_eq!(Settings::load(&file).unwrap().options["nvim"]["colorscheme"], "nord");
    }

    /// Se a mesma opção foi mudada de novo depois, desfazer a mudança antiga não mexe nela.
    #[test]
    fn undo_keeps_keys_changed_again_later() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.toml");
        let m = nvim();
        let refs = [&m];
        save_settings(&file, dir.path(), &settings(&[], &["nvim"]), &refs, None, "app").unwrap();
        let nord = save_settings(&file, dir.path(), &settings(&[("nvim", "colorscheme", "nord")], &["nvim"]), &refs, None, "app").unwrap().unwrap();
        save_settings(&file, dir.path(), &settings(&[("nvim", "colorscheme", "kanagawa")], &["nvim"]), &refs, None, "app").unwrap();
        let (entry, modules) = restore_settings(&file, dir.path(), nord.id, Restore::Undo, &refs, "app").unwrap();
        assert!(entry.is_none(), "nada a desfazer");
        assert!(modules.is_empty());
        assert_eq!(Settings::load(&file).unwrap().options["nvim"]["colorscheme"], "kanagawa");
    }

    #[test]
    fn restore_point_brings_back_everything() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.toml");
        let m = nvim();
        let refs = [&m];
        let first = save_settings(&file, dir.path(), &settings(&[("nvim", "colorscheme", "nord")], &["nvim"]), &refs, None, "app").unwrap().unwrap();
        save_settings(&file, dir.path(), &settings(&[("nvim", "colorscheme", "kanagawa"), ("nvim", "number", "false")], &["nvim", "tmux"]), &refs, None, "app").unwrap();
        let (_, modules) = restore_settings(&file, dir.path(), first.id, Restore::Point, &refs, "app").unwrap();
        assert_eq!(Settings::load(&file).unwrap(), settings(&[("nvim", "colorscheme", "nord")], &["nvim"]));
        assert_eq!(modules, ["nvim", "tmux"]);
    }

    #[test]
    fn sync_capture_records_files_and_restores_them() {
        let dir = tempfile::tempdir().unwrap();
        let conf = dir.path().join("kitty.conf");
        let new_file = dir.path().join("novo.conf");
        fs::write(&conf, "antes\n").unwrap();
        let cap = Capture::begin();
        cap.module("kitty");
        observe_write(&conf);
        observe_write(&new_file);
        fs::write(&conf, "depois\n").unwrap();
        observe_write(&conf); // 2ª gravação no mesmo arquivo: vale o conteúdo da 1ª
        fs::write(&conf, "depois 2\n").unwrap();
        fs::write(&new_file, "x\n").unwrap();
        let unchanged = dir.path().join("igual.conf");
        fs::write(&unchanged, "igual\n").unwrap();
        observe_write(&unchanged);
        let captured = cap.finish();

        let h = History::new(dir.path());
        let e = h.record_sync(captured, &["tmux 3.5a instalado".to_string()], "app").unwrap().unwrap();
        assert_eq!(e.kind, Kind::Sync);
        assert_eq!(e.files.len(), 2, "o arquivo que não mudou fica de fora");
        assert_eq!(e.modules, ["kitty", "tmux"]);
        let k = e.files.iter().find(|f| f.path.ends_with("kitty.conf")).unwrap();
        assert_eq!(k.module.as_deref(), Some("kitty"));
        assert!(file_diff(dir.path(), e.id, &k.path).unwrap().contains("-antes\n+depois 2"));
        let n = e.files.iter().find(|f| f.path.ends_with("novo.conf")).unwrap();
        assert!(n.before.is_none() && n.after.is_some());

        // restaurar o conteúdo de antes (e desfazer a restauração)
        let r = restore_file(dir.path(), e.id, &k.path, Restore::Undo, "app").unwrap();
        assert_eq!(fs::read_to_string(&conf).unwrap(), "antes\n");
        assert_eq!(r.kind, Kind::File);
        restore_file(dir.path(), r.id, &k.path, Restore::Undo, "app").unwrap();
        assert_eq!(fs::read_to_string(&conf).unwrap(), "depois 2\n");
        // arquivo que não existia: restaurar "antes" apaga
        restore_file(dir.path(), e.id, &n.path, Restore::Undo, "app").unwrap();
        assert!(!new_file.exists());

        // sem captura ativa, observar não faz nada
        observe_write(&conf);
        assert!(h.record_sync(BTreeMap::new(), &[], "app").unwrap().is_none());
    }

    #[test]
    fn keeps_the_newest_entries_and_drops_unused_blobs() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.toml");
        let m = nvim();
        for i in 0..MAX_ENTRIES + 5 {
            let mut s = settings(&[], &["nvim"]);
            s.set_option("nvim", "keymaps", &format!("[{i}]"));
            save_settings(&file, dir.path(), &s, &[&m], None, "app").unwrap();
        }
        let h = History::new(dir.path());
        let all = h.entries();
        assert_eq!(all.len(), MAX_ENTRIES);
        assert_eq!(all.last().unwrap().id as usize, MAX_ENTRIES + 5);
        assert_eq!(all[0].id, 6);
        let blobs = fs::read_dir(dir.path().join("history/blobs")).unwrap().count();
        assert!(blobs <= MAX_ENTRIES + 1, "blobs velhos apagados: {blobs}");
        assert!(h.blob(all[0].before.as_deref().unwrap()).is_some());
        assert!(h.blob("../../etc/passwd").is_none());
    }

    #[test]
    fn system_entries_keep_before_and_after() {
        let tmp = tempfile::tempdir().unwrap();
        let h = History::new(tmp.path());
        let ch = |b: Option<&str>, a: Option<&str>| SystemChange { key: "gs|x|y".into(), before: b.map(str::to_string), after: a.map(str::to_string) };
        // nada mudou de fato: não registra
        assert!(h.record_system("t", vec![], vec![ch(Some("'a'"), Some("'a'"))], "app", None).unwrap().is_none());
        let e = h.record_system("Área de trabalho: Estilo", vec!["Estilo: Padrão → Escuro".into()], vec![ch(Some("'default'"), Some("'prefer-dark'")), ch(Some("1"), Some("1"))], "app", None).unwrap().unwrap();
        assert_eq!(e.kind, Kind::System);
        assert_eq!(e.system.len(), 1, "só o que mudou fica");
        assert!(e.system_undoable() && !e.undoable());
        let back = h.get(e.id).unwrap();
        assert_eq!(back.system, e.system);
        // entradas antigas (sem o campo) continuam lendo
        let old: Entry = serde_json::from_str(r#"{"id":1,"at":1,"kind":"settings","title":"x"}"#).unwrap();
        assert!(old.system.is_empty());
    }
}
