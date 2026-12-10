//! Hiraku Setup Manager: o app desktop.
//!
//! Na primeira execução mostra o assistente de instalação; depois vira o hub
//! (módulos, personalização ao vivo, conflitos, atualizações). Toda a lógica vem
//! do `hiraku-hub`/`hiraku-core`; aqui só há a ponte com a interface web (`ui/`).
//!
//! Com argumentos, o binário se comporta como o CLI `hiraku` — é assim que o sync
//! agendado (`<este binário> sync --unattended`) roda sem abrir janela.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Mutex;
use std::time::Duration;

use hiraku_core::configs::Resolution;
use hiraku_core::env::Privilege;
use hiraku_core::settings::{Mode, Settings};
use hiraku_core::sync::SyncReport;
use hiraku_core::Event as CoreEvent;
use hiraku_hub::catalog::with_dependencies;
use hiraku_hub::model::Snapshot;
use hiraku_hub::services::{Keepalive, Services, WorkerMsg};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

struct AppState {
    services: Mutex<Services>,
    running: Mutex<bool>,
    keepalive: Mutex<Option<Keepalive>>,
    /// Monitor de hardware (guarda a leitura anterior para medir CPU e rede).
    hw: std::sync::Arc<Mutex<Option<hiraku_hub::hardware::HwMonitor>>>,
}

type Res<T> = Result<T, String>;

fn services(state: &State<AppState>) -> Res<Services> {
    state
        .services
        .lock()
        .map(|s| s.clone())
        .map_err(|_| "estado interno indisponível".to_string())
}

#[derive(Serialize)]
struct Info {
    version: String,
    env_label: String,
    os: String,
    can_root: bool,
    is_root: bool,
    /// "Lembrar o sudo" ligado: instalar não pede senha.
    sudo_saved: bool,
    /// Esta máquina usa um gerenciador de pacotes que exige root (dnf/apt/...).
    pkg_needs_root: bool,
    first_run: bool,
    registry_version: u64,
    registry_source: String,
    settings_file: String,
    state_dir: String,
    /// Pasta pessoal (para mostrar caminhos como ~/…).
    home: String,
    running: bool,
}

#[tauri::command]
fn info(app: AppHandle, state: State<AppState>) -> Res<Info> {
    let s = services(&state)?;
    Ok(Info {
        version: app.package_info().version.to_string(),
        env_label: s.env_label(),
        os: s.env.os.as_str().to_string(),
        can_root: s.can_root(),
        is_root: s.env.privilege == Privilege::Root,
        sudo_saved: s.sudo_saved(),
        pkg_needs_root: s.env.pkg_manager.is_some_and(|p| p.needs_root()),
        first_run: s.is_first_run(),
        registry_version: s.registry_version,
        registry_source: s.registry_source.clone(),
        settings_file: s.settings_file.display().to_string(),
        state_dir: s.state_dir.display().to_string(),
        home: s.env.home.as_ref().map(|h| h.display().to_string()).unwrap_or_default(),
        running: *state.running.lock().map_err(|e| e.to_string())?,
    })
}

#[tauri::command]
fn snapshot(state: State<AppState>) -> Res<Snapshot> {
    services(&state)?.snapshot()
}

#[tauri::command]
fn toggle_module(state: State<AppState>, id: String) -> Res<bool> {
    services(&state)?.toggle_enable(&id)
}

#[tauri::command]
fn save_settings(state: State<AppState>, settings: Settings) -> Res<()> {
    services(&state)?.save_settings(&settings)
}

#[tauri::command]
fn set_option(
    state: State<AppState>,
    module: String,
    key: String,
    value: Option<String>,
) -> Res<()> {
    services(&state)?.set_option(&module, &key, value.as_deref())
}

#[tauri::command]
fn set_pin(state: State<AppState>, module: String, pin: Option<String>) -> Res<()> {
    let pin = pin.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
    services(&state)?.set_pin(&module, pin.as_deref())
}

#[tauri::command]
fn set_mode(state: State<AppState>, mode: Option<String>) -> Res<()> {
    let s = services(&state)?;
    let (mut settings, _) = s.settings_and_lock()?;
    settings.mode = match mode.as_deref() {
        Some("user") => Some(Mode::User),
        Some("system") => Some(Mode::System),
        _ => None,
    };
    s.save_settings(&settings)
}

#[tauri::command]
fn previews(state: State<AppState>, module: String, key: String) -> Res<serde_json::Value> {
    let map = services(&state)?.all_previews(&module, &key);
    // {"nord": {"background": "#2e3440", ...}, ...}
    let json = map
        .into_iter()
        .map(|(value, colors)| {
            let colors: serde_json::Map<String, serde_json::Value> = colors
                .into_iter()
                .map(|(name, (r, g, b))| (name, format!("#{r:02x}{g:02x}{b:02x}").into()))
                .collect();
            (value, serde_json::Value::Object(colors))
        })
        .collect::<serde_json::Map<_, _>>();
    Ok(serde_json::Value::Object(json))
}

#[tauri::command]
fn set_schedule(state: State<AppState>, every: Option<u64>) -> Res<String> {
    services(&state)?.set_schedule(every)
}

#[tauri::command]
fn diff(state: State<AppState>, path: String) -> Res<String> {
    services(&state)?.diff(&path)
}

#[tauri::command]
fn resolve(state: State<AppState>, path: String, keep_mine: bool) -> Res<()> {
    let resolution = if keep_mine {
        Resolution::KeepMine
    } else {
        Resolution::UseNew
    };
    services(&state)?.resolve(&path, resolution)
}

/// Settings efetivos de um sync: tudo, ou só um módulo (aplicar ao vivo).
fn sync_settings(s: &Services, only: Option<&str>) -> Res<Settings> {
    let (mut settings, _) = s.settings_and_lock()?;
    if let Some(module) = only {
        settings.modules = vec![module.to_string()];
    }
    Ok(settings)
}

/// Simulação do sync (nada é feito): instalações, arquivos com diff e hooks.
#[tauri::command]
async fn sync_plan(state: State<'_, AppState>, only: Option<String>, repair: Option<bool>) -> Res<hiraku_core::sync::SyncPlan> {
    let s = services(&state)?;
    let settings = sync_settings(&s, only.as_deref())?;
    let repair = repair.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || s.simulate(&settings, repair)).await.map_err(|e| e.to_string())?
}

/// Módulos (com dependências) que o sync vai instalar com root.
#[tauri::command]
fn needs_root(state: State<AppState>, only: Option<String>) -> Res<Vec<String>> {
    let s = services(&state)?;
    let settings = sync_settings(&s, only.as_deref())?;
    let (_, lock) = s.settings_and_lock()?;
    if s.env.privilege == Privilege::Root {
        return Ok(Vec::new());
    }
    s.modules_needing_root(&settings, &lock)
}

#[tauri::command]
fn sudo_auth(state: State<AppState>, password: String) -> Res<()> {
    services(&state)?.sudo_authenticate(&password)?;
    let mut keepalive = state.keepalive.lock().map_err(|e| e.to_string())?;
    if keepalive.is_none() {
        *keepalive = Some(Keepalive::start());
    }
    Ok(())
}

#[tauri::command]
fn sudo_remember(state: State<AppState>, password: String, on: bool) -> Res<String> {
    services(&state)?.set_sudo_saved(&password, on)
}

/// A regra do "lembrar o sudo": arquivo, texto, pacotes liberados e os que faltam.
#[tauri::command]
async fn sudo_status(state: State<'_, AppState>) -> Res<hiraku_hub::services::SudoInfo> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.sudo_status()).await.map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ monitoramento de hardware

/// Uma leitura do hardware (a tela pede a cada poucos segundos).
#[tauri::command]
async fn hw_sample(state: State<'_, AppState>) -> Res<hiraku_hub::hardware::HwSnapshot> {
    let hw = state.hw.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut g = hw.lock().map_err(|e| e.to_string())?;
        if g.is_none() {
            *g = Some(hiraku_hub::hardware::HwMonitor::new()?);
        }
        Ok(g.as_mut().map(|m| m.sample()).expect("monitor criado acima"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Encerra um processo do usuário (SIGTERM).
#[tauri::command]
async fn hw_kill(state: State<'_, AppState>, pid: u32) -> Res<String> {
    let hw = state.hw.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut g = hw.lock().map_err(|e| e.to_string())?;
        if g.is_none() {
            *g = Some(hiraku_hub::hardware::HwMonitor::new()?);
        }
        g.as_mut().map(|m| m.kill(pid)).expect("monitor criado acima")
    })
    .await
    .map_err(|e| e.to_string())?
}

// ------------------------------------------------------------------ dispositivos

#[tauri::command]
async fn devices_overview(state: State<'_, AppState>) -> Res<hiraku_hub::devices::DevicesOverview> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.devices_overview())
        .await
        .map_err(|e| e.to_string())
}

/// Aplica e devolve o estado de antes (a tela pergunta se mantém; sem resposta, volta).
#[tauri::command]
async fn display_apply(state: State<'_, AppState>, output: String, spec: String) -> Res<String> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.display_apply(&output, &spec))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn display_confirm(
    state: State<AppState>,
    output: String,
    before: String,
    after: String,
) -> Res<()> {
    services(&state)?.display_confirm(&output, &before, &after)
}

#[tauri::command]
async fn display_revert(state: State<'_, AppState>, output: String, before: String) -> Res<()> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.display_revert(&output, &before))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn power_set(state: State<AppState>, profile: String) -> Res<String> {
    services(&state)?.power_set(&profile)
}

#[tauri::command]
fn audio_set(
    state: State<AppState>,
    what: String,
    name: String,
    action: String,
    value: u32,
) -> Res<()> {
    services(&state)?.audio_set(&what, &name, &action, value)
}

#[tauri::command]
async fn mouse_dpi(state: State<'_, AppState>, id: String, dpi: u32) -> Res<String> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.mouse_dpi(&id, dpi))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn rgb_color(state: State<'_, AppState>, device: Option<u32>, color: String) -> Res<String> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.rgb_color(device, &color))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn rgb_profile(state: State<'_, AppState>, name: String) -> Res<String> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.rgb_profile(&name))
        .await
        .map_err(|e| e.to_string())?
}

// ------------------------------------------------------------------ manutenção

use hiraku_hub::maintenance::{Check, CleanItem, UnusedApp};

#[derive(serde::Serialize)]
struct BigFiles {
    files: Vec<hiraku_core::maintenance::BigFile>,
    /// A busca terminou (pasta pessoal enorme pode estourar o prazo).
    complete: bool,
}

#[tauri::command]
async fn cleanup_overview(state: State<'_, AppState>) -> Res<Vec<CleanItem>> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.cleanup_overview()).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn cleanup_need_root(state: State<AppState>, ids: Vec<String>) -> Res<bool> {
    Ok(services(&state)?.cleanup_need_root(&ids))
}

#[tauri::command]
async fn cleanup_run(state: State<'_, AppState>, id: String, parts: Vec<String>) -> Res<String> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.cleanup_run(&id, &parts, false)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn big_files(state: State<'_, AppState>, min_mb: u64) -> Res<BigFiles> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.big_files(min_mb).map(|(files, complete)| BigFiles { files, complete }))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn trash_files(state: State<'_, AppState>, paths: Vec<String>) -> Res<String> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.trash_files(&paths)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn unused_apps(state: State<'_, AppState>, days: u64) -> Res<Vec<UnusedApp>> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.unused_apps(days)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn diagnose(state: State<'_, AppState>) -> Res<Vec<Check>> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.diagnose()).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn diagnose_fix(state: State<AppState>, id: String) -> Res<String> {
    services(&state)?.diagnose_fix(&id)
}

// ------------------------------------------------------------------ central de apps

use hiraku_hub::apps::{AppDetail, AppJob, AppsOverview};

#[tauri::command]
async fn apps_overview(state: State<'_, AppState>) -> Res<AppsOverview> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.apps_overview()).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn apps_search(state: State<'_, AppState>, query: String) -> Res<Vec<hiraku_core::apps::SearchHit>> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.apps_search(&query)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn app_detail(state: State<'_, AppState>, kind: hiraku_core::apps::Kind, package: String, system: bool) -> Res<AppDetail> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.app_detail(kind, &package, system)).await.map_err(|e| e.to_string())?
}

/// Nomes dos apps desta lista que vão pedir a senha do sudo.
#[tauri::command]
fn apps_need_root(state: State<AppState>, jobs: Vec<AppJob>) -> Res<Vec<String>> {
    Ok(services(&state)?.apps_need_root(&jobs))
}

#[derive(serde::Serialize, Clone)]
struct AppProgress {
    index: usize,
    total: usize,
    name: String,
    /// "running", "ok" ou "error"
    status: &'static str,
    message: String,
}

/// Roda as ações uma por vez, avisando o andamento em `apps://progress`.
#[tauri::command]
async fn apps_run(app: tauri::AppHandle, state: State<'_, AppState>, jobs: Vec<AppJob>) -> Res<Vec<String>> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let total = jobs.len();
        let mut errors = Vec::new();
        for (index, job) in jobs.iter().enumerate() {
            let mut p = AppProgress { index, total, name: job.name.clone(), status: "running", message: String::new() };
            let _ = app.emit("apps://progress", p.clone());
            match s.run_app_job(job, false) {
                Ok(m) => (p.status, p.message) = ("ok", m),
                Err(e) => {
                    errors.push(e.clone());
                    (p.status, p.message) = ("error", e);
                }
            }
            let _ = app.emit("apps://progress", p);
        }
        errors
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn apps_add_flathub(state: State<'_, AppState>) -> Res<String> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.apps_add_flathub()).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn apps_repair(state: State<'_, AppState>) -> Res<String> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.apps_repair()).await.map_err(|e| e.to_string())?
}

// ------------------------------------------------------------------ área de trabalho, inicialização, serviços

use hiraku_hub::desktop::{AppEntry, DesktopOverview, ServiceInfo, StartupApp};

#[tauri::command]
async fn desktop_overview(state: State<'_, AppState>) -> Res<DesktopOverview> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.desktop_overview()).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn desktop_set(state: State<'_, AppState>, id: String, value: String) -> Res<String> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.desktop_set(&id, &value)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn startup_list(state: State<'_, AppState>) -> Res<Vec<StartupApp>> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.startup_list()).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn startup_set(state: State<AppState>, id: String, on: bool) -> Res<String> {
    services(&state)?.startup_set(&id, on)
}

#[tauri::command]
fn startup_add(state: State<AppState>, id: String) -> Res<String> {
    services(&state)?.startup_add(&id)
}

#[tauri::command]
fn startup_remove(state: State<AppState>, id: String) -> Res<String> {
    services(&state)?.startup_remove(&id)
}

#[tauri::command]
async fn installed_apps(state: State<'_, AppState>) -> Res<Vec<AppEntry>> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.installed_apps()).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn services_list(state: State<'_, AppState>, system: bool) -> Res<Vec<ServiceInfo>> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.services_list(system)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn service_action(state: State<'_, AppState>, unit: String, action: String) -> Res<String> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.service_action(&unit, &action)).await.map_err(|e| e.to_string())?
}

// ------------------------------------------------------------------ aparência de tudo junto

#[tauri::command]
async fn global_themes(state: State<'_, AppState>) -> Res<Vec<hiraku_hub::look::GlobalTheme>> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.global_themes()).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn apply_global_theme(state: State<AppState>, id: String) -> Res<Restored> {
    let (message, modules) = services(&state)?.apply_global_theme(&id)?;
    Ok(Restored { message, modules })
}

#[tauri::command]
async fn fonts(state: State<'_, AppState>) -> Res<Vec<hiraku_hub::look::FontInfo>> {
    let s = services(&state)?;
    tauri::async_runtime::spawn_blocking(move || s.fonts()).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn apply_font(state: State<AppState>, family: String) -> Res<Restored> {
    let (message, modules) = services(&state)?.apply_font(&family)?;
    Ok(Restored { message, modules })
}

#[tauri::command]
fn set_icons(state: State<AppState>, on: bool) -> Res<Restored> {
    let (message, modules) = services(&state)?.set_icons(on)?;
    Ok(Restored { message, modules })
}

// ------------------------------------------------------------------ perfis

#[tauri::command]
fn profiles(state: State<AppState>) -> Res<Vec<hiraku_core::profiles::ProfileInfo>> {
    Ok(services(&state)?.profiles())
}

#[derive(Serialize)]
struct ProfileDetail {
    profile: hiraku_core::profiles::Profile,
    /// Módulos que o perfil toca (para aplicar só uma parte).
    touched: Vec<String>,
}

#[tauri::command]
fn profile_get(state: State<AppState>, slug: String) -> Res<ProfileDetail> {
    let (profile, touched) = services(&state)?.profile(&slug)?;
    Ok(ProfileDetail { profile, touched })
}

#[tauri::command]
fn profile_save(state: State<AppState>, name: String, description: String, icon: String, slug: Option<String>) -> Res<String> {
    services(&state)?.profile_save(&name, &description, &icon, slug.as_deref())
}

/// Aplica um perfil (inteiro, ou só `only`). Como desfazer: `modules` precisa de sync.
#[tauri::command]
fn profile_apply(state: State<AppState>, slug: String, only: Option<Vec<String>>) -> Res<Restored> {
    let (message, modules) = services(&state)?.profile_apply(&slug, only)?;
    Ok(Restored { message, modules })
}

#[tauri::command]
fn profile_duplicate(state: State<AppState>, slug: String) -> Res<String> {
    services(&state)?.profile_duplicate(&slug)
}

#[tauri::command]
fn profile_rename(state: State<AppState>, slug: String, name: String, description: String, icon: String) -> Res<()> {
    services(&state)?.profile_rename(&slug, &name, &description, &icon)
}

#[tauri::command]
fn profile_delete(state: State<AppState>, slug: String) -> Res<()> {
    services(&state)?.profile_delete(&slug)
}

#[tauri::command]
fn profile_compare(state: State<AppState>, a: String, b: String) -> Res<Vec<String>> {
    services(&state)?.profile_compare(&a, &b)
}

#[derive(Serialize)]
struct Exported {
    path: String,
    text: String,
}

#[tauri::command]
fn profile_export(state: State<AppState>, slug: String) -> Res<Exported> {
    let (path, text) = services(&state)?.profile_export(&slug)?;
    Ok(Exported { path, text })
}

#[derive(Serialize)]
struct Imported {
    slug: String,
    warnings: Vec<String>,
}

#[tauri::command]
fn profile_import(state: State<AppState>, text: String) -> Res<Imported> {
    let (slug, warnings) = services(&state)?.profile_import(&text)?;
    Ok(Imported { slug, warnings })
}

/// Linha do tempo (mais nova primeiro).
#[tauri::command]
fn history(state: State<AppState>, limit: Option<usize>) -> Res<Vec<hiraku_core::history::Entry>> {
    Ok(services(&state)?.history(limit.unwrap_or(300)))
}

#[derive(Serialize)]
struct Restored {
    message: String,
    /// Módulos que precisam de sync para os arquivos acompanharem.
    modules: Vec<String>,
}

/// Desfaz uma entrada (`undo`) ou volta ao ponto dela.
#[tauri::command]
fn history_restore(state: State<AppState>, id: u64, undo: bool) -> Res<Restored> {
    let (message, modules) = services(&state)?.history_restore(id, undo)?;
    // Pode ter sido a permissão de uma extensão: relê para o sync ver a mudança.
    if let Ok(mut s) = state.services.lock() {
        let _ = s.reload_registry();
    }
    Ok(Restored { message, modules })
}

#[tauri::command]
fn history_file_diff(state: State<AppState>, id: u64, path: String) -> Res<String> {
    services(&state)?.history_file_diff(id, &path)
}

#[tauri::command]
fn history_restore_file(state: State<AppState>, id: u64, path: String, undo: bool) -> Res<String> {
    services(&state)?.history_restore_file(id, &path, undo)
}

/// Últimas linhas do registro de ações feitas com root.
#[tauri::command]
fn root_log(state: State<AppState>) -> Res<Vec<String>> {
    Ok(services(&state)?.root_log(200))
}

#[derive(Clone, Serialize)]
struct SyncLine {
    line: String,
    module: String,
    kind: &'static str,
    done: Option<u64>,
    total: Option<u64>,
    /// `begin`: os módulos na ordem; `module_done`: o resultado do módulo.
    #[serde(skip_serializing_if = "Option::is_none")]
    modules: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>,
    /// `started`: o que está fazendo ("instalando tmux via dnf").
    #[serde(skip_serializing_if = "Option::is_none")]
    what: Option<String>,
}

#[derive(Clone, Serialize)]
struct SyncDone {
    report: Option<SyncReport>,
    error: Option<String>,
    only: Option<String>,
    notes: Vec<String>,
}

fn line_of(event: &CoreEvent) -> SyncLine {
    let mut line = SyncLine {
        line: event.describe(),
        module: String::new(),
        kind: "log",
        done: None,
        total: None,
        modules: None,
        status: None,
        what: None,
    };
    match event {
        CoreEvent::Begin { modules } => {
            line.kind = "begin";
            line.modules = Some(modules.clone());
        }
        CoreEvent::Started { module, what } => {
            line.module = module.clone();
            line.kind = "started";
            line.what = Some(what.clone());
        }
        CoreEvent::Progress { module, done, total } => {
            line.module = module.clone();
            line.kind = "progress";
            line.done = Some(*done);
            line.total = *total;
        }
        CoreEvent::Log { module, .. } => line.module = module.clone(),
        CoreEvent::Skipped { module, .. } => {
            line.module = module.clone();
            line.kind = "skipped";
        }
        CoreEvent::Conflict { module, .. } => {
            line.module = module.clone();
            line.kind = "conflict";
        }
        CoreEvent::Finished { module } => {
            line.module = module.clone();
            line.kind = "finished";
        }
        CoreEvent::ModuleDone { module, status } => {
            line.module = module.clone();
            line.kind = "module_done";
            line.status = Some(status.clone());
        }
    }
    line
}

/// Começa um sync numa thread e devolve na hora. Progresso em `sync://line`,
/// resultado em `sync://done`. `only` = aplicar só um módulo (e dependências).
#[tauri::command]
fn start_sync(app: AppHandle, state: State<AppState>, only: Option<String>, repair: Option<bool>) -> Res<()> {
    let repair = repair.unwrap_or(false);
    {
        let mut running = state.running.lock().map_err(|e| e.to_string())?;
        if *running {
            return Err("um sync já está em andamento".to_string());
        }
        *running = true;
    }

    // Sync completo: antes, busca o registry remoto (se configurado), como o CLI.
    let mut notes = Vec::new();
    if only.is_none() {
        if let Ok(mut s) = state.services.lock() {
            match s.refresh_registry() {
                Ok(Some(note)) => notes.push(note),
                Ok(None) => {}
                Err(e) => notes.push(format!("registry remoto não atualizado: {e}")),
            }
        }
    }

    let s = match services(&state) {
        Ok(s) => s,
        Err(e) => {
            *state.running.lock().map_err(|e| e.to_string())? = false;
            return Err(e);
        }
    };
    let settings = match sync_settings(&s, only.as_deref()) {
        Ok(settings) if !settings.modules.is_empty() => settings,
        Ok(_) => {
            *state.running.lock().map_err(|e| e.to_string())? = false;
            return Err("nenhum módulo habilitado".to_string());
        }
        Err(e) => {
            *state.running.lock().map_err(|e| e.to_string())? = false;
            return Err(e);
        }
    };

    let rx = if repair { s.spawn_repair(settings) } else { s.spawn_sync(settings) };
    std::thread::spawn(move || {
        let mut last_progress = std::time::Instant::now();
        let result: Result<SyncReport, String> = loop {
            match rx.recv_timeout(Duration::from_secs(600)) {
                Ok(WorkerMsg::Event(event)) => {
                    // Progresso de download: no máximo ~10 por segundo.
                    if matches!(event, CoreEvent::Progress { .. }) {
                        if last_progress.elapsed() < Duration::from_millis(100) {
                            continue;
                        }
                        last_progress = std::time::Instant::now();
                    }
                    let _ = app.emit("sync://line", line_of(&event));
                }
                Ok(WorkerMsg::Done(result)) => break result,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => {
                    break Err("o sync terminou inesperadamente".to_string())
                }
            }
        };
        let state = app.state::<AppState>();
        if let Ok(mut running) = state.running.lock() {
            *running = false;
        }
        let (report, error) = match result {
            Ok(report) => (Some(report), None),
            Err(e) => (None, Some(e)),
        };
        let _ = app.emit(
            "sync://done",
            SyncDone {
                report,
                error,
                only,
                notes,
            },
        );
    });
    Ok(())
}

/// Aplica um estilo pronto (Bruto, Competição, Full...). Devolve o módulo a sincronizar.
#[tauri::command]
fn apply_preset(state: State<AppState>, module: String, preset: String) -> Res<String> {
    services(&state)?.apply_preset(&module, &preset)
}

/// Onde está o `alias vim=nvim` (com ele o Vim nunca abre). Roda o shell do usuário
/// para rastrear a inicialização, então fica fora da thread da janela.
#[tauri::command]
async fn vim_alias(state: State<'_, AppState>) -> Res<Vec<hiraku_core::shellalias::AliasHit>> {
    let home = services(&state)?.env.home.clone();
    tauri::async_runtime::spawn_blocking(move || home.as_deref().map(hiraku_core::shellalias::find).unwrap_or_default())
        .await
        .map_err(|e| e.to_string())
}

/// Comenta essas linhas (com backup) e devolve o que foi feito.
#[tauri::command]
async fn fix_vim_alias(state: State<'_, AppState>) -> Res<Vec<String>> {
    let home = services(&state)?.env.home.clone();
    tauri::async_runtime::spawn_blocking(move || home.as_deref().map(hiraku_core::shellalias::disable).unwrap_or_default())
        .await
        .map_err(|e| e.to_string())
}

/// Desinstala módulos (vazio = tudo que o hiraku tocou).
#[tauri::command]
fn uninstall(state: State<AppState>, ids: Vec<String>) -> Res<Vec<hiraku_core::uninstall::UninstallReport>> {
    if *state.running.lock().map_err(|e| e.to_string())? {
        return Err("espere o sync terminar".to_string());
    }
    services(&state)?.uninstall(&ids)
}

#[derive(Serialize)]
struct AppUninstall {
    reports: Vec<hiraku_core::uninstall::UninstallReport>,
    app: hiraku_hub::uninstall::AppRemoval,
}

/// Desinstala tudo, apaga os dados do app e tenta remover o próprio app.
#[tauri::command]
fn uninstall_app(state: State<AppState>, keep_backups: bool) -> Res<AppUninstall> {
    if *state.running.lock().map_err(|e| e.to_string())? {
        return Err("espere o sync terminar".to_string());
    }
    let (reports, app) = services(&state)?.uninstall_app(keep_backups)?;
    Ok(AppUninstall { reports, app })
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// "Verificar integridade": o que está diferente do esperado (não grava nada).
#[tauri::command]
fn health(state: State<AppState>) -> Res<hiraku_hub::health::HealthReport> {
    services(&state)?.health()
}

#[tauri::command]
fn refresh_registry(state: State<AppState>) -> Res<Option<String>> {
    let mut s = state.services.lock().map_err(|e| e.to_string())?;
    s.refresh_registry()
}

/// Módulos que entram de fato no sync (com dependências), para o resumo do assistente.
#[tauri::command]
fn resolve_dependencies(state: State<AppState>, modules: Vec<String>) -> Res<Vec<String>> {
    let s = services(&state)?;
    let catalog = hiraku_hub::catalog::build_catalog(&s.manifests, s.env.os);
    Ok(with_dependencies(&catalog, &modules))
}

// ------------------------------------------------------------------ extensões locais

#[tauri::command]
fn extensions_list(state: State<AppState>) -> Res<Vec<hiraku_hub::extensions::ExtInfo>> {
    let mut s = state.services.lock().map_err(|e| e.to_string())?;
    s.reload_registry()?; // a pessoa pode ter mexido nos arquivos
    Ok(s.extensions_list())
}

#[tauri::command]
fn extension_allow(state: State<AppState>, id: String) -> Res<String> {
    state.services.lock().map_err(|e| e.to_string())?.extension_allow(&id)
}

#[tauri::command]
fn extension_revoke(state: State<AppState>, id: String) -> Res<String> {
    state.services.lock().map_err(|e| e.to_string())?.extension_revoke(&id)
}

#[tauri::command]
fn extension_new(state: State<AppState>, id: String, name: String) -> Res<String> {
    state.services.lock().map_err(|e| e.to_string())?.extension_new(&id, &name)
}

/// Abre a pasta de uma extensão (ou a das extensões, sem id) no gerenciador de arquivos.
#[tauri::command]
fn extension_open(state: State<AppState>, id: Option<String>) -> Res<()> {
    let s = services(&state)?;
    let base = s.extensions_dir();
    let dir = match id {
        Some(id) if hiraku_core::manifest::is_valid_module_id(&id) => base.join(id),
        Some(_) => return Err("id inválido".to_string()),
        None => base,
    };
    open_dir(&s, &dir)
}

#[tauri::command]
fn open_config_dir(state: State<AppState>) -> Res<()> {
    let s = services(&state)?;
    let dir: PathBuf = s
        .settings_file
        .parent()
        .map(PathBuf::from)
        .ok_or("pasta de configuração desconhecida")?;
    open_dir(&s, &dir)
}

fn open_dir(s: &Services, dir: &std::path::Path) -> Res<()> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let opener = match s.env.os {
        hiraku_core::Os::Macos => "open",
        hiraku_core::Os::Windows => "explorer",
        _ => "xdg-open",
    };
    std::process::Command::new(opener)
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("não consegui abrir {}: {e}", dir.display()))
}

/// Abre no navegador uma página/arquivo das releases deste app (download manual
/// quando a release não tem atualização automática). Só aceita este repositório.
#[tauri::command]
fn open_url(state: State<AppState>, url: String) -> Res<()> {
    // Só abre os downloads deste repo e as páginas de projeto declaradas no registry.
    const ALLOWED: &str = "https://github.com/IcaropLira/HirakuSetupManager/";
    let s = services(&state)?;
    let declared = s.manifests.iter().any(|(m, _)| {
        m.homepage.as_deref() == Some(url.as_str()) || m.options.values().any(|o| o.link.as_deref() == Some(url.as_str()))
    });
    if !(url.starts_with(ALLOWED) || declared) || url.contains(char::is_whitespace) {
        return Err("endereço não permitido".to_string());
    }
    let os = s.env.os;
    let mut cmd = match os {
        hiraku_core::Os::Macos => std::process::Command::new("open"),
        hiraku_core::Os::Windows => {
            let mut c = std::process::Command::new("rundll32");
            c.arg("url.dll,FileProtocolHandler");
            c
        }
        _ => std::process::Command::new("xdg-open"),
    };
    cmd.arg(&url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("não consegui abrir o navegador: {e}"))
}

fn main() -> ExitCode {
    // Com argumentos (ex.: `sync --unattended` do agendador): vira o CLI.
    let args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with("-psn_")) // macOS às vezes passa isto ao abrir pelo Finder
        .collect();
    if !args.is_empty() {
        return hiraku_cli::main_with(&args);
    }

    let services = match Services::open(None) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("erro: {e}");
            return ExitCode::FAILURE;
        }
    };

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState {
            services: Mutex::new(services),
            running: Mutex::new(false),
            keepalive: Mutex::new(None),
            hw: Default::default(),
        })
        .invoke_handler(tauri::generate_handler![
            info,
            snapshot,
            toggle_module,
            save_settings,
            set_option,
            set_pin,
            set_mode,
            previews,
            set_schedule,
            diff,
            resolve,
            needs_root,
            sudo_auth,
            sudo_remember,
            sudo_status,
            root_log,
            history,
            sync_plan,
            global_themes,
            apply_global_theme,
            devices_overview,
            extensions_list,
            extension_allow,
            extension_revoke,
            extension_new,
            extension_open,
            display_apply,
            display_confirm,
            display_revert,
            power_set,
            audio_set,
            mouse_dpi,
            rgb_color,
            rgb_profile,
            cleanup_overview,
            cleanup_need_root,
            cleanup_run,
            big_files,
            trash_files,
            unused_apps,
            diagnose,
            diagnose_fix,
            hw_sample,
            hw_kill,
            desktop_overview,
            desktop_set,
            startup_list,
            startup_set,
            startup_add,
            startup_remove,
            installed_apps,
            services_list,
            service_action,
            apps_overview,
            apps_search,
            app_detail,
            apps_need_root,
            apps_run,
            apps_add_flathub,
            apps_repair,
            fonts,
            apply_font,
            set_icons,
            profiles,
            profile_get,
            profile_save,
            profile_apply,
            profile_duplicate,
            profile_rename,
            profile_delete,
            profile_compare,
            profile_export,
            profile_import,
            history_restore,
            history_file_diff,
            history_restore_file,
            health,
            uninstall,
            apply_preset,
            vim_alias,
            fix_vim_alias,
            uninstall_app,
            quit,
            start_sync,
            refresh_registry,
            resolve_dependencies,
            open_config_dir,
            open_url,
        ])
        .run(tauri::generate_context!());
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erro ao abrir a janela: {e}");
            ExitCode::FAILURE
        }
    }
}
