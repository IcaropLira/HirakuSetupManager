//! `hiraku`: por enquanto só os subcomandos de diagnóstico da fatia vertical.
//! `env`, `validate` e `plan` já usam o core exatamente como a TUI e a GUI usarão.

use std::path::PathBuf;
use std::process::ExitCode;

use std::collections::BTreeMap;
use std::io::IsTerminal;
use std::io::Write;

use hiraku_core::extensions;
use hiraku_core::manifest::{Manifest, Method, OptionKind};
use hiraku_core::bump::{self, NetResolver};
use hiraku_core::configs::{self, FirstApply, Outcome, Resolution};
use hiraku_core::configstate::state_path;
use hiraku_core::regsource::{self, Source, UpdateOutcome, UreqFetcher};
use hiraku_core::schedule::{self, ProcessRunner, ScheduleDirs};
use hiraku_core::settings::{settings_path, Mode, Settings};
use hiraku_core::sync::{self, SyncContext, SyncLock, SyncReport};
use hiraku_core::history::{self, History, Restore};
use hiraku_core::verify::MinisignVerifier;
use hiraku_core::{Elevator, NonInteractiveSudo};
use hiraku_core::{
    installer, paths, registry, ConfigState, Environment, Event, Lockfile, SudoElevator,
};

const HELP: &str = "\
hiraku (fatia vertical)

USO:
  hiraku                              abre a TUI: assistente na 1ª vez, depois o hub (também: hiraku tui)
  hiraku env                          mostra o ambiente detectado
  hiraku validate [--registry DIR]    valida todos os manifests
  hiraku plan <módulo> [--user|--system] [--registry DIR]
                                      mostra o que seria instalado (nada é executado)
  hiraku install <módulo> [--user|--system] [--registry DIR]
                                      instala de fato e grava o lockfile
  hiraku status                       lista o que o hiraku instalou (lockfile)
  hiraku modules [--para vim|tmux|kitty|terminal|shell|git|arquivos|fonte|tema|dev] [busca]
                                      lista os módulos (● = habilitado) e para que servem
  hiraku ext [list] | show <id> | allow <id> | revoke <id> | new <id> [nome]
                                      extensões locais: só entram no sync depois de permitidas,
                                      e a permissão cai se algum arquivo mudar
  hiraku configure <módulo> [--set chave=valor]... [--first-apply backup|pending]
                                      aplica as configs com merge de 3 vias
  hiraku conflicts                    lista configs com versão nova pendente
  hiraku diff <arquivo>               mostra o diff (atual -> versão nova)
  hiraku resolve <arquivo> keep|new   resolve um conflito (keep = manter o meu)

  hiraku enable|disable <módulo>...   escolhe quais módulos o sync mantém em dia
  hiraku uninstall <módulo>...|--all  desfaz o que o hiraku fez: configs (os arquivos de antes
                                      voltam), plugins e programas baixados; desabilita o módulo
  hiraku set <módulo> chave=valor     define uma opção de módulo (ex.: style=solid)
  hiraku style <módulo> [<estilo>]    lista os estilos prontos (vim, nvim, tmux, kitty) ou troca para um; um de
                                      recursos e um de aparência se combinam
                                      (ex.: hiraku style nvim competicao && hiraku style nvim papel)
  hiraku pin <módulo> <versão>        fixa a versão do binário (ex.: 0.10.*); unpin remove
  hiraku mode user|system|auto        define o modo de instalação padrão
  hiraku settings                     mostra as preferências
  hiraku sync [--unattended] [--no-registry-update] [--first-apply backup|pending] [--repair]
                                      atualiza registry, instala/atualiza e configura tudo
  hiraku sync --dry-run [--repair]    simula: mostra o que instalaria, cada arquivo que mudaria
                                      (com o diff) e os hooks, sem fazer nada
  hiraku report                       mostra o relatório do último sync
  hiraku schedule install [--every 6h]|remove|status
                                      agenda o sync (systemd --user, launchd, Task Scheduler)
  hiraku apps [list] [--installed|--updates] [--category <c>]
                                      central de apps: recomendados por categoria, com a
                                      fonte (Flathub ou distro), versão e atualização
  hiraku apps search <termo>          busca no Flathub
  hiraku apps flatpak                 instala o flatpak pela distro e adiciona o Flathub
  hiraku apps install <app>... [--from flatpak|native|cask]
                                      instala (Flathub primeiro quando há flatpak)
  hiraku apps remove|update <app>...  remove ou atualiza; sem app, update atualiza todos
  hiraku apps info <app>              fontes, permissões e dependências
  hiraku hw                           CPU, memória, discos, temperaturas, GPU, bateria, rede
                                      e os processos que mais gastam (com alertas)
  hiraku hw kill <pid>                encerra um processo seu
  hiraku devices                      telas, energia, áudio, mouse de jogo e RGB
  hiraku display <tela> <LxA@Hz> [--rotate normal|left|right|inverted] [--scale S] [--pos X,Y]
  hiraku display <tela> --off         muda uma tela (pergunta se mantém; volta sozinha em 15 s)
  hiraku power <perfil>               performance, balanced ou power-saver
  hiraku audio output|input <nome> default|mute|unmute|<volume%>
  hiraku rgb <#RRGGBB> [--device N]   cor fixa na iluminação (OpenRGB); rgb profile <nome>
  hiraku doctor [fix <id>]            problemas comuns (disco, atalhos quebrados, serviços com
                                      falha, relógio, pacotes pela metade) e o que fazer
  hiraku clean [list]                 o que dá para limpar, com o tamanho, o risco e se volta
  hiraku clean <item> [partes...]     limpa um item (thumbnails, cache, trash, flatpak_unused,
                                      pkg_cache, journal); cache pede as partes
  hiraku bigfiles [MB] [--trash N...] arquivos grandes na pasta pessoal; --trash manda os de
                                      número N para a lixeira (volta com hiraku undo)
  hiraku desktop [list]               área de trabalho (GNOME/KDE): tema, ícones, cursor,
                                      papel de parede, fontes, animações; valor atual de cada
  hiraku desktop set <id> <valor>     muda uma (desfaz com hiraku undo)
  hiraku startup [list]               apps que abrem no login (XDG autostart)
  hiraku startup on|off|add|remove <app.desktop>
                                      liga, desliga, põe (app instalado) ou tira
  hiraku service [list] [--system]    serviços do usuário (systemd --user); --system só lista
  hiraku service start|stop|restart|enable|disable <nome>
  hiraku theme [list]                 temas globais: kitty, Neovim, Vim e tmux combinando
  hiraku theme apply <tema>           aplica em tudo de uma vez (desfaz com hiraku undo)
  hiraku font [list]                  Nerd Fonts (instalada? em uso no kitty?)
  hiraku font use <família>           usa a fonte no kitty (habilita o módulo dela)
  hiraku icons on|off                 ícones (Nerd Font) no Neovim e no Vim
  hiraku profile list                 perfis (os seus e os prontos); o ativo vem marcado
  hiraku profile save <nome>          salva as preferências atuais como perfil
  hiraku profile use <nome> [--only nvim,kitty]
                                      aplica o perfil (inteiro, ou só esses módulos);
                                      desfaz com hiraku undo; depois: hiraku sync
  hiraku profile show <nome>          o que o perfil tem
  hiraku profile diff <a> [b]         o que muda de a para b (sem b: das preferências atuais)
  hiraku profile duplicate|delete <nome>
  hiraku profile export <nome> [arquivo]   (sem arquivo: imprime)
  hiraku profile import <arquivo>
  hiraku history [--all]              linha do tempo: o que mudou (preferências e arquivos), mais nova
                                      primeiro; `hiraku history <n>` mostra a entrada n inteira
                                      (com o diff de cada arquivo)
  hiraku undo [<n>]                   desfaz só a mudança n (sem n: a última de preferências)
  hiraku restore <n>                  volta as preferências para como estavam logo depois de n
                                      (depois: hiraku sync)
  hiraku sudo status|remember|forget|log
                                      lembrar o sudo: status mostra a regra e os pacotes que
                                      ela libera; remember mostra a regra e pede confirmação
                                      antes de gravar; forget apaga a regra; log lista as
                                      últimas ações feitas com root
  hiraku registry bump [módulo]... [--registry DIR] [--check]
                                      (mantenedor do registry) busca as versões mais novas,
                                      baixa, calcula o sha256 e reescreve os manifests
  hiraku registry info                mostra qual registry está ativo (embutido ou remoto)
  hiraku registry update [--url URL] [--pubkey CHAVE]
                                      baixa o registry remoto, verifica a assinatura e ativa

Sem --registry (nem $HIRAKU_REGISTRY, que aponta para uma pasta modules/ local, útil em
desenvolvimento), os manifests vêm do registry ativo: o remoto assinado, se for mais novo
que o embutido no binário.
";

/// Ponto de entrada do binário `hiraku` (e do app desktop quando recebe argumentos,
/// como o `sync --unattended` do agendador).
pub fn main_with(args: &[String]) -> ExitCode {
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("erro: {message}");
            ExitCode::FAILURE
        }
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("env") => cmd_env(),
        Some("validate") => cmd_validate(&args[1..]),
        Some("plan") => cmd_plan(&args[1..]),
        Some("install") => cmd_install(&args[1..]),
        Some("status") => cmd_status(),
        Some("modules") => cmd_modules(&args[1..]),
        Some("ext") => cmd_ext(&args[1..]),
        Some("configure") => cmd_configure(&args[1..]),
        Some("conflicts") => cmd_conflicts(),
        Some("diff") => cmd_diff(&args[1..]),
        Some("resolve") => cmd_resolve(&args[1..]),
        Some("registry") => cmd_registry(&args[1..]),
        Some("uninstall") => cmd_uninstall(&args[1..]),
        Some("enable") => cmd_enable(&args[1..], true),
        Some("disable") => cmd_enable(&args[1..], false),
        Some("set") => cmd_set(&args[1..]),
        Some("style") => cmd_style(&args[1..]),
        Some("pin") => cmd_pin(&args[1..], true),
        Some("unpin") => cmd_pin(&args[1..], false),
        Some("mode") => cmd_mode(&args[1..]),
        Some("settings") => cmd_settings(),
        Some("sync") => cmd_sync(&args[1..]),
        Some("report") => cmd_report(),
        Some("schedule") => cmd_schedule(&args[1..]),
        Some("tui") => cmd_tui(&args[1..]),
        Some("sudo") => cmd_sudo(&args[1..]),
        Some("history") => cmd_history(&args[1..]),
        Some("profile") | Some("perfil") => cmd_profile(&args[1..]),
        Some("apps") | Some("app") => cmd_apps(&args[1..]),
        Some("desktop") => cmd_desktop(&args[1..]),
        Some("hw") | Some("hardware") => cmd_hw(&args[1..]),
        Some("doctor") | Some("diagnostico") => cmd_doctor(&args[1..]),
        Some("devices") | Some("dispositivos") => cmd_devices(),
        Some("display") | Some("tela") => cmd_display(&args[1..]),
        Some("power") | Some("energia") => cmd_power(&args[1..]),
        Some("audio") => cmd_audio(&args[1..]),
        Some("rgb") => cmd_rgb(&args[1..]),
        Some("clean") | Some("limpar") => cmd_clean(&args[1..]),
        Some("bigfiles") => cmd_bigfiles(&args[1..]),
        Some("startup") | Some("inicializacao") => cmd_startup(&args[1..]),
        Some("service") | Some("services") | Some("servico") => cmd_service(&args[1..]),
        Some("theme") | Some("tema") => cmd_look(&args[1..], "theme"),
        Some("font") | Some("fonte") => cmd_look(&args[1..], "font"),
        Some("icons") | Some("icones") => cmd_look(&args[1..], "icons"),
        Some("undo") => cmd_undo(&args[1..], true),
        Some("restore") => cmd_undo(&args[1..], false),
        // Sem argumentos num terminal interativo abre a TUI; em script, mostra a ajuda.
        None if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() => cmd_tui(&[]),
        _ => {
            print!("{HELP}");
            Ok(())
        }
    }
}

#[derive(Default)]
struct Flags {
    registry: Option<PathBuf>,
    user: bool,
    system: bool,
    set: BTreeMap<String, String>,
    first_apply: Option<String>,
    unattended: bool,
    repair: bool,
    check: bool,
    no_registry_update: bool,
    dry_run: bool,
    every: Option<String>,
    url: Option<String>,
    pubkeys: Vec<String>,
    positional: Vec<String>,
}

fn parse_flags(args: &[String]) -> Result<Flags, String> {
    let mut flags = Flags::default();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--registry" => {
                let dir = iter.next().ok_or("--registry exige um diretório")?;
                flags.registry = Some(PathBuf::from(dir));
            }
            "--set" => {
                let pair = iter.next().ok_or("--set exige chave=valor")?;
                let (key, value) = pair.split_once('=').ok_or("--set espera chave=valor")?;
                flags.set.insert(key.to_string(), value.to_string());
            }
            "--first-apply" => {
                let mode = iter.next().ok_or("--first-apply exige backup ou pending")?;
                flags.first_apply = Some(mode.clone());
            }
            "--unattended" => flags.unattended = true,
            "--repair" => flags.repair = true,
            "--check" => flags.check = true,
            "--no-registry-update" => flags.no_registry_update = true,
            "--dry-run" | "--simular" => flags.dry_run = true,
            "--every" => {
                let every = iter.next().ok_or("--every exige um intervalo (ex.: 6h)")?;
                flags.every = Some(every.clone());
            }
            "--url" => {
                let url = iter.next().ok_or("--url exige um endereço https")?;
                flags.url = Some(url.clone());
            }
            "--pubkey" => {
                let key = iter.next().ok_or("--pubkey exige uma chave minisign (base64)")?;
                flags.pubkeys.push(key.clone());
            }
            "--user" => flags.user = true,
            "--system" => flags.system = true,
            other if other.starts_with("--") => return Err(format!("flag desconhecida: {other}")),
            other => flags.positional.push(other.to_string()),
        }
    }
    if flags.user && flags.system {
        return Err("use --user ou --system, não os dois".to_string());
    }
    Ok(flags)
}

/// Pasta `modules/` a usar: --registry/$HIRAKU_REGISTRY (desenvolvimento) ou o registry ativo.
fn registry_dir(flags: &Flags) -> Result<PathBuf, String> {
    if let Some(dir) = flags
        .registry
        .clone()
        .or_else(|| std::env::var_os("HIRAKU_REGISTRY").map(PathBuf::from))
    {
        return Ok(dir);
    }
    let env = Environment::detect().map_err(|e| e.to_string())?;
    let state_dir =
        paths::state_dir(&env).ok_or("não foi possível determinar o diretório de estado")?;
    let active = regsource::resolve_active(&regsource::embedded_files(), &state_dir)
        .map_err(|e| e.to_string())?;
    if let Some(note) = &active.note {
        eprintln!("aviso: {note}");
    }
    Ok(active.modules_dir())
}

fn cmd_env() -> Result<(), String> {
    let env = Environment::detect().map_err(|e| e.to_string())?;
    println!("os:           {}", env.os.as_str());
    println!("arch:         {:?}", env.arch);
    println!("distro:       {}", env.distro.as_deref().unwrap_or("-"));
    println!(
        "pkg manager:  {}",
        env.pkg_manager.map_or("-", |pm| pm.as_str())
    );
    println!("privilégio:   {:?}", env.privilege);
    println!("modo padrão:  {}", if env.use_root { "system" } else { "user" });
    println!("home:         {}", env.home.as_deref().map_or("-".into(), |p| p.display().to_string()));
    Ok(())
}

fn cmd_validate(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let dir = registry_dir(&flags)?;
    let manifests = registry::load_dir(&dir).map_err(|e| e.to_string())?;
    let mut warnings = 0;
    for m in &manifests {
        println!("ok  {} ({} passos de instalação, {} configs)", m.id, m.install.len(), m.config.len());
        for w in m.warnings() {
            warnings += 1;
            println!("aviso: {w}");
        }
    }
    println!("{} módulos válidos em {}", manifests.len(), dir.display());
    if warnings > 0 {
        println!("{warnings} aviso(s): resolva antes de publicar.");
    }
    Ok(())
}

fn cmd_plan(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let id = flags.positional.first().ok_or("informe o módulo: hiraku plan <módulo>")?;
    let manifests = registry::load_dir(&registry_dir(&flags)?).map_err(|e| e.to_string())?;
    let manifest: &Manifest = manifests
        .iter()
        .find(|m| &m.id == id)
        .ok_or_else(|| format!("módulo '{id}' não existe no registry"))?;

    let mut env = Environment::detect().map_err(|e| e.to_string())?;
    if flags.user {
        env = env.user_mode();
    } else if flags.system {
        env = env.system_mode();
    }

    println!("módulo: {} ({})", manifest.name, manifest.id);
    if !manifest.supports(env.os) {
        return Err(format!("'{}' não suporta {}", manifest.id, env.os.as_str()));
    }
    println!("modo:   {}", if env.use_root { "system" } else { "user" });

    for (key, option) in &manifest.options {
        match &option.kind {
            OptionKind::Choice { values, default, .. } => {
                println!("opção:  {key} = {default}  (valores: {})", values.join(", "));
            }
            OptionKind::Bool { default } => println!("opção:  {key} = {default}"),
            OptionKind::Number { min, max, default, .. } => {
                println!("opção:  {key} = {default}  (de {min} a {max})");
            }
            OptionKind::Text { default } | OptionKind::Color { default } => println!("opção:  {key} = {default:?}"),
            OptionKind::Lines { .. } => println!("opção:  {key} = (texto de várias linhas)"),
            OptionKind::Keymaps { default } => println!("opção:  {key} = {default}  (atalhos em JSON)"),
        }
    }

    let steps = manifest.select_installs(&env);
    if steps.is_empty() {
        println!("instalar: nenhum passo compatível com este ambiente");
    }
    for step in steps {
        let tags = format!(
            "{}{}{}",
            if step.optional { " opcional" } else { "" },
            if step.provides.is_empty() {
                String::new()
            } else {
                format!(" (pula se {} já existir)", step.provides.join(", "))
            },
            step.bump.as_ref().map_or("", |_| " [bump]"),
        );
        println!("instalar: [{}] {}{tags}", step.group_name(), describe(&step.method));
        if step.needs_root(&env) {
            println!("          (precisa de root: a TUI vai pedir `sudo -v`)");
        }
    }

    for entry in &manifest.config {
        let dest = entry.dest.resolve(env.os).unwrap_or("(sem destino neste SO)");
        println!(
            "config:   {} -> {dest}  [{:?}, backup={}, template={}]",
            entry.src, entry.mode, entry.backup, entry.template
        );
    }
    Ok(())
}

fn describe(method: &Method) -> String {
    match method {
        Method::Pkg { names, cask } => {
            let list: Vec<String> = names.iter().map(|(k, v)| format!("{k}={v}")).collect();
            format!("pkg{} ({})", if *cask { " (cask)" } else { "" }, list.join(", "))
        }
        Method::Release { version, url, dest, strip_components, .. } => {
            let strip = if *strip_components > 0 {
                format!(" (strip {strip_components})")
            } else {
                String::new()
            };
            format!("release {version}: {url} -> {dest}{strip}")
        }
        Method::Git { url, rev, dest } => format!("git {url} @ {} -> {dest}", &rev[..rev.len().min(12)]),
        Method::Script { url, .. } => format!("script {url}"),
    }
}

fn print_event(event: &Event) {
    match event {
        Event::Started { module, what } => println!("▶ {module}: {what}"),
        Event::Progress { module, done, total } => {
            let mib = |n: u64| n as f64 / (1024.0 * 1024.0);
            match total {
                Some(t) => print!("\r  {module}: {:.1}/{:.1} MiB", mib(*done), mib(*t)),
                None => print!("\r  {module}: {:.1} MiB", mib(*done)),
            }
            if total.map_or(false, |t| t == *done) {
                println!();
            } else {
                let _ = std::io::stdout().flush();
            }
        }
        Event::Log { module, line } => println!("  [{module}] {line}"),
        Event::Skipped { module, reason } => println!("⏭ {module}: {reason}"),
        Event::Conflict { module, path } => println!("⚠ {module}: conflito em {path} (versão nova ficou pendente)"),
        Event::Finished { module } => println!("✔ {module}"),
        Event::Begin { modules } => println!("sync de {} módulo(s): {}", modules.len(), modules.join(", ")),
        Event::ModuleDone { .. } => {}
    }
}

fn cmd_install(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let id = flags
        .positional
        .first()
        .ok_or("informe o módulo: hiraku install <módulo>")?;
    let manifests = registry::load_dir(&registry_dir(&flags)?).map_err(|e| e.to_string())?;
    let manifest = manifests
        .iter()
        .find(|m| &m.id == id)
        .ok_or_else(|| format!("módulo '{id}' não existe no registry"))?;

    let mut env = Environment::detect().map_err(|e| e.to_string())?;
    if flags.user {
        env = env.user_mode();
    } else if flags.system {
        env = env.system_mode();
    }
    if !manifest.supports(env.os) {
        return Err(format!("'{}' não suporta {}", manifest.id, env.os.as_str()));
    }

    let state_dir = paths::state_dir(&env).ok_or("não foi possível determinar o diretório de estado")?;
    let _guard = SyncLock::acquire(&state_dir).map_err(|e| e.to_string())?;
    let lock_path = state_dir.join("lock.toml");
    let mut lock = Lockfile::load(&lock_path).map_err(|e| e.to_string())?;

    let mut elevator = SudoElevator;
    let mut sink = |event: Event| print_event(&event);
    let outcome = installer::install_module(manifest, &env, &state_dir, &mut lock, &mut elevator, &mut sink, None)
        .map_err(|e| e.to_string())?;
    for c in &outcome.components {
        println!("  {} {:?}", c.key, c.state);
    }

    lock.save(&lock_path).map_err(|e| e.to_string())?;
    println!("lockfile atualizado: {}", lock_path.display());
    Ok(())
}

fn cmd_status() -> Result<(), String> {
    let env = Environment::detect().map_err(|e| e.to_string())?;
    let state_dir = paths::state_dir(&env).ok_or("não foi possível determinar o diretório de estado")?;
    let lock = Lockfile::load(&state_dir.join("lock.toml")).map_err(|e| e.to_string())?;
    if lock.modules.is_empty() {
        println!("nada instalado pelo hiraku ainda.");
    }
    for (id, m) in &lock.modules {
        println!(
            "{id}: {} {}{}",
            m.method,
            m.version.as_deref().unwrap_or("-"),
            m.pin.as_deref().map(|p| format!("  (pin {p})")).unwrap_or_default()
        );
    }
    Ok(())
}

fn state_context() -> Result<(Environment, std::path::PathBuf), String> {
    let env = Environment::detect().map_err(|e| e.to_string())?;
    let state_dir =
        paths::state_dir(&env).ok_or("não foi possível determinar o diretório de estado")?;
    Ok((env, state_dir))
}

fn cmd_configure(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let id = flags
        .positional
        .first()
        .ok_or("informe o módulo: hiraku configure <módulo>")?;
    let loaded = registry::load_dir_with_paths(&registry_dir(&flags)?).map_err(|e| e.to_string())?;
    let (manifest, module_dir) = loaded
        .iter()
        .find(|(m, _)| &m.id == id)
        .ok_or_else(|| format!("módulo '{id}' não existe no registry"))?;

    let first = match flags.first_apply.as_deref() {
        None | Some("backup") => FirstApply::BackupOverwrite,
        Some("pending") => FirstApply::KeepPending,
        Some(other) => return Err(format!("--first-apply inválido: {other} (use backup ou pending)")),
    };

    let (env, state_dir) = state_context()?;
    let _guard = SyncLock::acquire(&state_dir).map_err(|e| e.to_string())?;
    let path = state_path(&state_dir);
    let mut state = ConfigState::load(&path).map_err(|e| e.to_string())?;

    let mut sink = |event: Event| print_event(&event);
    let result = configs::apply_module_configs(
        manifest, module_dir, &env, &state_dir, &flags.set, first, &mut state, &mut sink,
    );
    // Grava o estado mesmo se falhou no meio: o que já foi escrito precisa de base.
    state.save(&path).map_err(|e| e.to_string())?;
    let reports = result.map_err(|e| e.to_string())?;

    let conflicts = reports.iter().filter(|r| r.outcome == Outcome::Conflict).count();
    println!("{} arquivo(s) processado(s), {conflicts} conflito(s)", reports.len());
    if conflicts > 0 {
        println!("resolva com: hiraku conflicts | hiraku diff <arquivo> | hiraku resolve <arquivo> keep|new");
    }
    Ok(())
}

fn cmd_conflicts() -> Result<(), String> {
    let (_, state_dir) = state_context()?;
    let state = ConfigState::load(&state_path(&state_dir)).map_err(|e| e.to_string())?;
    let pending = state.pending();
    if pending.is_empty() {
        println!("nenhum conflito pendente.");
    }
    for (path, file) in pending {
        println!("{}: {path}", file.module);
    }
    Ok(())
}

fn cmd_diff(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let target = flags.positional.first().ok_or("uso: hiraku diff <arquivo>")?;
    let (env, state_dir) = state_context()?;
    let state = ConfigState::load(&state_path(&state_dir)).map_err(|e| e.to_string())?;
    let dest = paths::expand_tilde(target, env.home.as_deref()).map_err(|e| e.to_string())?;
    let diff = configs::conflict_diff(&dest, &state_dir, &state).map_err(|e| e.to_string())?;
    print!("{diff}");
    Ok(())
}

fn cmd_resolve(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let (target, choice) = match flags.positional.as_slice() {
        [target, choice] => (target, choice.as_str()),
        _ => return Err("uso: hiraku resolve <arquivo> keep|new".to_string()),
    };
    let resolution = match choice {
        "keep" => Resolution::KeepMine,
        "new" => Resolution::UseNew,
        other => return Err(format!("escolha inválida '{other}' (use keep ou new)")),
    };
    let (env, state_dir) = state_context()?;
    let _guard = SyncLock::acquire(&state_dir).map_err(|e| e.to_string())?;
    let path = state_path(&state_dir);
    let mut state = ConfigState::load(&path).map_err(|e| e.to_string())?;
    let dest = paths::expand_tilde(target, env.home.as_deref()).map_err(|e| e.to_string())?;
    configs::resolve_conflict(&dest, resolution, &state_dir, &mut state).map_err(|e| e.to_string())?;
    state.save(&path).map_err(|e| e.to_string())?;
    println!("resolvido: {}", dest.display());
    Ok(())
}

fn cmd_registry(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    match flags.positional.first().map(String::as_str) {
        Some("info") => {
            let (_, state_dir) = state_context()?;
            let active = regsource::resolve_active(&regsource::embedded_files(), &state_dir)
                .map_err(|e| e.to_string())?;
            let source = match active.source {
                Source::Embedded => "embutido no binário",
                Source::Remote => "cache remoto (assinado)",
            };
            println!("fonte:   {source}");
            println!("versão:  {}", active.version);
            println!("caminho: {}", active.root.display());
            if let Some(note) = &active.note {
                println!("aviso:   {note}");
            }
            Ok(())
        }
        Some("update") => {
            let url = flags
                .url
                .clone()
                .or_else(|| std::env::var("HIRAKU_REGISTRY_URL").ok())
                .or_else(|| regsource::DEFAULT_REMOTE_URL.map(str::to_string))
                .ok_or("informe --url ou defina HIRAKU_REGISTRY_URL")?;
            let keys: Vec<String> = if flags.pubkeys.is_empty() {
                regsource::trusted_public_keys().iter().map(|k| k.to_string()).collect()
            } else {
                flags.pubkeys.clone()
            };
            let verifier = MinisignVerifier::from_base64_keys(&keys).map_err(|e| e.to_string())?;
            let (_, state_dir) = state_context()?;
            let outcome = regsource::update_remote(
                &url,
                &UreqFetcher,
                &verifier,
                &regsource::embedded_files(),
                &state_dir,
            )
            .map_err(|e| e.to_string())?;
            match outcome {
                UpdateOutcome::UpToDate { version } => {
                    println!("registry já está na versão {version}")
                }
                UpdateOutcome::Updated { from, to } => {
                    println!("registry atualizado: {from} -> {to}")
                }
            }
            Ok(())
        }
        Some("bump") => {
            let dir = flags
                .registry
                .clone()
                .or_else(|| std::env::var_os("HIRAKU_REGISTRY").map(std::path::PathBuf::from))
                .unwrap_or_else(|| std::path::PathBuf::from("registry/modules"));
            let only: Vec<String> = flags.positional.iter().skip(1).cloned().collect();
            let report = bump::bump_dir(&dir, &only, flags.check, &NetResolver).map_err(|e| e.to_string())?;

            for change in &report.changes {
                let component = if change.group == "main" {
                    String::new()
                } else {
                    format!("#{}", change.group)
                };
                println!("{}{component}: {} -> {}", change.module, change.from, change.to);
            }
            for (module, error) in &report.errors {
                eprintln!("erro em {module}: {error}");
            }
            if let Some((before, after)) = report.registry_version {
                println!("registry.toml: versão {before} -> {after}");
            }
            if report.changes.is_empty() && report.errors.is_empty() {
                println!("tudo em dia.");
            }
            if !report.errors.is_empty() {
                return Err(format!("{} módulo(s) com erro", report.errors.len()));
            }
            if flags.check && !report.changes.is_empty() {
                return Err(format!("há {} atualização(ões) pendente(s)", report.changes.len()));
            }
            Ok(())
        }
        _ => Err("uso: hiraku registry info | update [--url URL] [--pubkey CHAVE] | bump [módulo]... [--check]".to_string()),
    }
}

fn settings_file(env: &Environment) -> Result<std::path::PathBuf, String> {
    let dir = paths::config_dir(env).ok_or("não foi possível determinar o diretório de configuração")?;
    Ok(settings_path(&dir))
}

fn load_settings() -> Result<(Environment, std::path::PathBuf, Settings), String> {
    let env = Environment::detect().map_err(|e| e.to_string())?;
    let file = settings_file(&env)?;
    let settings = Settings::load(&file).map_err(|e| e.to_string())?;
    Ok((env, file, settings))
}

/// Grava o settings e registra a mudança na linha do tempo (`hiraku history`).
fn save_settings(file: &std::path::Path, settings: &Settings) -> Result<(), String> {
    save_settings_titled(file, settings, None)
}

fn save_settings_titled(file: &std::path::Path, settings: &Settings, title: Option<&str>) -> Result<(), String> {
    let env = Environment::detect().map_err(|e| e.to_string())?;
    let state_dir = paths::state_dir(&env).ok_or("não foi possível determinar o diretório de estado")?;
    let known = registry_dir(&Flags::default()).and_then(|d| registry::load_dir(&d).map_err(|e| e.to_string())).unwrap_or_default();
    let refs: Vec<&Manifest> = known.iter().collect();
    history::save_settings(file, &state_dir, settings, &refs, title, "terminal").map(|_| ()).map_err(|e| e.to_string())
}

fn cmd_enable(args: &[String], enable: bool) -> Result<(), String> {
    let flags = parse_flags(args)?;
    if flags.positional.is_empty() {
        return Err("informe ao menos um módulo".to_string());
    }
    let known = registry::load_dir(&registry_dir(&flags)?).map_err(|e| e.to_string())?;
    let (_, file, mut settings) = load_settings()?;
    // Extensões locais também podem ser habilitadas; sem permissão, o sync as pula com um aviso.
    let ids: Vec<&str> = known.iter().map(|m| m.id.as_str()).collect();
    let config_dir = file.parent().map(PathBuf::from).unwrap_or_default();
    let exts = extensions::scan(&extensions::extensions_dir(&config_dir), &ids, &extensions::Trust::default());
    for id in &flags.positional {
        if enable {
            let ext = exts.iter().find(|e| &e.folder == id && e.state != extensions::ExtState::Broken);
            if !known.iter().any(|m| &m.id == id) && ext.is_none() {
                return Err(format!("módulo '{id}' não existe no registry nem nas extensões locais"));
            }
            let added = settings.enable(id);
            println!("{id}: {}", if added { "habilitado" } else { "já estava habilitado" });
            if ext.is_some() {
                println!("{id}: é uma extensão local; só entra no sync depois de permitida (hiraku ext allow {id})");
            }
        } else {
            let removed = settings.disable(id);
            println!("{id}: {}", if removed { "desabilitado (o que já foi instalado permanece)" } else { "não estava habilitado" });
        }
    }
    save_settings(&file, &settings)
}

fn cmd_uninstall(args: &[String]) -> Result<(), String> {
    let all = args.iter().any(|a| a == "--all");
    let rest: Vec<String> = args.iter().filter(|a| *a != "--all").cloned().collect();
    let flags = parse_flags(&rest)?;
    if flags.positional.is_empty() && !all {
        return Err("uso: hiraku uninstall <módulo>... | --all".to_string());
    }
    let dir = registry_dir(&flags)?;
    let known = registry::load_dir(&dir).map_err(|e| e.to_string())?;
    let (env, file, mut settings) = load_settings()?;
    let state_dir = paths::state_dir(&env).ok_or("não foi possível determinar o diretório de estado")?;
    let _guard = SyncLock::acquire(&state_dir).map_err(|e| e.to_string())?;
    let lock_path = state_dir.join("lock.toml");
    let mut lock = Lockfile::load(&lock_path).map_err(|e| e.to_string())?;
    let cpath = state_path(&state_dir);
    let mut cstate = ConfigState::load(&cpath).map_err(|e| e.to_string())?;
    let mut ids = flags.positional.clone();
    if all {
        ids.extend(settings.modules.iter().cloned());
        ids.extend(lock.modules.keys().map(|k| k.split('/').next().unwrap_or(k).to_string()));
        ids.extend(cstate.files.values().map(|f| f.module.clone()));
    }
    ids.sort();
    ids.dedup();
    let mut sink = |event: Event| print_event(&event);
    for id in &ids {
        let Some(m) = known.iter().find(|m| &m.id == id) else {
            println!("{id}: não existe no registry; tirando só dos registros");
            lock.modules.retain(|k, _| k != id && !k.starts_with(&format!("{id}/")));
            cstate.files.retain(|_, f| &f.module != id);
            settings.disable(id);
            continue;
        };
        let choices = settings.options.get(id).cloned().unwrap_or_default();
        let r = hiraku_core::uninstall::uninstall_module(m, &dir.join(id), &env, &choices, &state_dir, &mut lock, &mut cstate, &mut sink)
            .map_err(|e| format!("{id}: {e}"))?;
        settings.disable(id);
        println!("{id}: {} apagado(s), {} restaurado(s), {} com cópia no backup, {} mantido(s)", r.removed.len(), r.restored.len(), r.backed_up.len(), r.kept.len());
        for n in &r.notes {
            println!("  ! {n}");
        }
    }
    lock.save(&lock_path).map_err(|e| e.to_string())?;
    cstate.save(&cpath).map_err(|e| e.to_string())?;
    save_settings_titled(&file, &settings, Some(&format!("Desinstalado: {}", ids.join(", "))))
}

fn cmd_set(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let (id, pair) = match flags.positional.as_slice() {
        [id, pair] => (id, pair),
        _ => return Err("uso: hiraku set <módulo> chave=valor".to_string()),
    };
    let (key, value) = pair.split_once('=').ok_or("esperado chave=valor")?;
    let known = registry::load_dir(&registry_dir(&flags)?).map_err(|e| e.to_string())?;
    let manifest = known
        .iter()
        .find(|m| &m.id == id)
        .ok_or_else(|| format!("módulo '{id}' não existe no registry"))?;
    // Valida a chave e o valor contra as opções declaradas no manifest.
    let mut candidate = BTreeMap::new();
    candidate.insert(key.to_string(), value.to_string());
    configs::resolve_options(manifest, &candidate).map_err(|e| e.to_string())?;

    let (_, file, mut settings) = load_settings()?;
    settings.set_option(id, key, value);
    save_settings(&file, &settings)?;
    println!("{id}: {key} = {value}");
    Ok(())
}

/// Extensões locais: listar, ver permissões, permitir, revogar, criar.
fn cmd_ext(args: &[String]) -> Result<(), String> {
    let mut s = hiraku_tui::services::Services::open(None)?;
    s.origin = "terminal".to_string();
    let id = || args.get(1).cloned().ok_or("falta o id da extensão".to_string());
    let show = |e: &hiraku_tui::ext::ExtInfo, full: bool| {
        let st = match e.state {
            extensions::ExtState::Allowed => "permitida",
            extensions::ExtState::Pending => "precisa de permissão",
            extensions::ExtState::Changed => "mudou desde a permissão",
            extensions::ExtState::Broken => "com problema",
        };
        println!("{} {:<20} {} ({st})", if e.enabled { "●" } else { " " }, e.id, e.name);
        if let Some(p) = &e.problem {
            println!("  {:<20} {p}", "");
        }
        if full {
            print_permissions(&e.permissions);
            println!("  pasta: {}", e.dir);
        }
    };
    match args.first().map(String::as_str) {
        None | Some("list") => {
            let list = s.extensions_list();
            if list.is_empty() {
                println!("Nenhuma extensão em {}. Crie uma com: hiraku ext new <id> [nome]", s.extensions_dir().display());
            }
            for e in &list {
                show(e, false);
            }
            Ok(())
        }
        Some("show") | Some("check") => {
            let id = id()?;
            let list = s.extensions_list();
            let e = list.iter().find(|e| e.id == id).ok_or(format!("extensão '{id}' não encontrada"))?;
            show(e, true);
            Ok(())
        }
        Some("allow") => {
            let id = id()?;
            if let Some(e) = s.extensions_list().into_iter().find(|e| e.id == id) {
                println!("{} pode:", e.name);
                print_permissions(&e.permissions);
            }
            println!("{}", s.extension_allow(&id)?);
            Ok(())
        }
        Some("revoke") => {
            println!("{}", s.extension_revoke(&id()?)?);
            Ok(())
        }
        Some("new") => {
            let id = id()?;
            let name = args[2..].join(" ");
            let dir = s.extension_new(&id, &name)?;
            println!("Extensão criada em {dir}\nEdite o module.toml e depois: hiraku ext allow {id} && hiraku enable {id}");
            Ok(())
        }
        Some(other) => Err(format!("hiraku ext: comando desconhecido '{other}' (list, show, allow, revoke, new)")),
    }
}

fn print_permissions(p: &extensions::Permissions) {
    if p.is_config_only() && p.files.is_empty() {
        println!("  - nada além do próprio manifest");
    }
    for (pm, names) in &p.packages {
        println!("  - instalar pacotes ({pm}): {}", names.join(", "));
    }
    if !p.downloads.is_empty() {
        println!("  - baixar de: {}", p.downloads.join(", "));
    }
    if p.remote_scripts {
        println!("  - rodar um script baixado (só no sync manual)");
    }
    for c in &p.commands {
        println!("  - rodar: {c}");
    }
    if p.root_commands {
        println!("  - algum comando usa sudo");
    }
    if !p.files.is_empty() {
        println!("  - escrever em: {}", p.files.join(", "));
    }
    if p.outside_home {
        println!("  - atenção: escreve fora da sua pasta pessoal");
    }
}

/// Lista os módulos do registry, com filtro por designação (`--para vim`) e busca.
fn cmd_modules(args: &[String]) -> Result<(), String> {
    let mut rest = Vec::new();
    let mut para: Option<String> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--para" {
            let t = it.next().ok_or("--para exige uma designação")?.to_lowercase();
            if !hiraku_core::manifest::KNOWN_TAGS.contains(&t.as_str()) {
                return Err(format!("designação '{t}' não existe; use uma de: {}", hiraku_core::manifest::KNOWN_TAGS.join(", ")));
            }
            para = Some(t);
        } else {
            rest.push(a.clone());
        }
    }
    let flags = parse_flags(&rest)?;
    let known = registry::load_dir(&registry_dir(&flags)?).map_err(|e| e.to_string())?;
    let (_, _, settings) = load_settings()?;
    let term = flags.positional.join(" ").to_lowercase();
    let mut n = 0;
    for m in &known {
        let tags = m.designations();
        if para.as_ref().is_some_and(|p| !tags.contains(p)) {
            continue;
        }
        let hay = format!("{} {} {} {}", m.id, m.name, m.description, tags.join(" ")).to_lowercase();
        if !term.is_empty() && !hay.contains(&term) {
            continue;
        }
        n += 1;
        let mark = if settings.modules.contains(&m.id) { "●" } else { " " };
        println!("{mark} {:<20} {}", m.id, m.description);
        if !tags.is_empty() {
            println!("  {:<20} para: {}", "", tags.join(", "));
        }
    }
    if n == 0 {
        println!("nenhum módulo com esse filtro");
    }
    Ok(())
}

fn cmd_style(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let known = registry::load_dir(&registry_dir(&flags)?).map_err(|e| e.to_string())?;
    let (_, file, mut settings) = load_settings()?;
    match flags.positional.as_slice() {
        [id] => {
            let m = known
                .iter()
                .find(|m| &m.id == id)
                .ok_or_else(|| format!("módulo '{id}' não existe no registry"))?;
            if m.presets.is_empty() {
                println!("{id} não tem estilos prontos.");
            }
            let mut group = "";
            for p in &m.presets {
                if p.group != group {
                    group = &p.group;
                    let editor = id == "vim" || id == "nvim";
                    println!("\n{}:", match group {
                        "aparencia" if editor => "APARÊNCIA (cores e margens)",
                        "aparencia" => "APARÊNCIA (cores)",
                        "barras" => "BARRAS (em cima e embaixo)",
                        _ if editor => "RECURSOS (quanto faz)",
                        _ => "USO (como você trabalha)",
                    });
                }
                let tag = p.tag.as_deref().map(|t| format!(" ({t})")).unwrap_or_default();
                println!("{:<15} {}{tag}", p.id, p.name);
                if !p.description.is_empty() {
                    println!("{:<15} {}", "", p.description);
                }
            }
            Ok(())
        }
        [id, preset] => {
            let refs: Vec<_> = known.iter().collect();
            let target = settings.apply_preset(&refs, id, preset)?;
            let m = known.iter().find(|m| &m.id == id);
            let name = m.and_then(|m| m.presets.iter().find(|p| &p.id == preset)).map_or(preset.as_str(), |p| p.name.as_str());
            let title = format!("Estilo «{name}» ({})", m.map_or(id.as_str(), |m| m.name.as_str()));
            save_settings_titled(&file, &settings, Some(&title))?;
            println!("{id}: estilo '{preset}' aplicado. Rode `hiraku sync` e reabra o editor.");
            if &target != id {
                println!("(habilitado: {target})");
            }
            Ok(())
        }
        _ => Err("uso: hiraku style <módulo> [<estilo>]".to_string()),
    }
}

fn cmd_pin(args: &[String], pin: bool) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let (_, file, mut settings) = load_settings()?;
    match (pin, flags.positional.as_slice()) {
        (true, [id, pattern]) => {
            settings.pins.insert(id.clone(), pattern.clone());
            println!("{id}: fixado em {pattern}");
        }
        (false, [id]) => {
            let removed = settings.pins.remove(id).is_some();
            println!("{id}: {}", if removed { "pin removido" } else { "não estava fixado" });
        }
        (true, _) => return Err("uso: hiraku pin <módulo> <versão ou padrão, ex.: 0.10.*>".to_string()),
        (false, _) => return Err("uso: hiraku unpin <módulo>".to_string()),
    }
    save_settings(&file, &settings)
}

fn cmd_mode(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let mode = match flags.positional.first().map(String::as_str) {
        Some("user") => Some(Mode::User),
        Some("system") => Some(Mode::System),
        Some("auto") => None,
        _ => return Err("uso: hiraku mode user|system|auto".to_string()),
    };
    let (_, file, mut settings) = load_settings()?;
    settings.mode = mode;
    save_settings(&file, &settings)?;
    println!("modo: {}", match mode { Some(Mode::User) => "user", Some(Mode::System) => "system", None => "auto" });
    Ok(())
}

fn cmd_settings() -> Result<(), String> {
    let (_, file, s) = load_settings()?;
    println!("arquivo:  {}", file.display());
    println!("modo:     {}", match s.mode { Some(Mode::User) => "user", Some(Mode::System) => "system", None => "auto" });
    println!("registry: {}", s.registry_url.as_deref().unwrap_or("-"));
    println!("módulos:  {}", if s.modules.is_empty() { "-".to_string() } else { s.modules.join(", ") });
    for (id, pin) in &s.pins {
        println!("pin:      {id} = {pin}");
    }
    for (id, options) in &s.options {
        for (key, value) in options {
            println!("opção:    {id}.{key} = {value}");
        }
    }
    Ok(())
}

fn print_report(report: &SyncReport) {
    for note in &report.notes {
        println!("nota: {note}");
    }
    for m in &report.modules {
        let major = if m.major { " [MAJOR]" } else { "" };
        println!("{:<14} {:?}{major} {}", m.id, m.status, m.detail.as_deref().unwrap_or(""));
        if let Some(error) = &m.error {
            println!("{:<14} erro: {error}", "");
        }
        for c in m.configs.iter().filter(|c| c.outcome != "Unchanged") {
            println!("{:<14} {}: {}", "", c.outcome, c.dest);
        }
        for h in &m.hooks {
            println!("{:<14} hook {}: {}", "", h.name, h.outcome);
        }
        if let Some(a) = &m.advice {
            println!("{:<14} → {}", "", a.text);
        }
    }
    let conflicts = report.conflicts();
    if conflicts > 0 {
        println!("{conflicts} conflito(s) de config pendente(s): hiraku conflicts");
    }
}

fn refresh_registry(settings: &Settings, state_dir: &std::path::Path) -> Result<Option<String>, String> {
    regsource::refresh(settings.registry_url.clone(), state_dir).map_err(|e| e.to_string())
}

fn cmd_sync(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let unattended = flags.unattended;
    let (mut env, settings_file, mut settings) = load_settings()?;
    let state_dir = paths::state_dir(&env).ok_or("não foi possível determinar o diretório de estado")?;
    let config_dir = settings_file.parent().map(PathBuf::from).unwrap_or_default();

    // Agendado: assume --user, a menos que o settings.toml diga outra coisa.
    env = if flags.user {
        env.user_mode()
    } else if flags.system {
        env.system_mode()
    } else {
        match settings.mode {
            Some(Mode::User) => env.user_mode(),
            Some(Mode::System) => env.system_mode(),
            None if unattended => env.user_mode(),
            None => env,
        }
    };

    let mut notes = Vec::new();
    // Simulação não baixa nada: usa o registry que já está ativo.
    if !flags.no_registry_update && !flags.dry_run {
        match refresh_registry(&settings, &state_dir) {
            Ok(Some(note)) => notes.push(note),
            Ok(None) => {}
            Err(e) => notes.push(format!("registry remoto não atualizado: {e}")),
        }
    }
    let active = regsource::resolve_active(&regsource::embedded_files(), &state_dir).map_err(|e| e.to_string())?;
    if let Some(note) = &active.note {
        notes.push(note.clone());
    }
    let loaded = registry::load_dir_with_paths(&active.modules_dir()).map_err(|e| e.to_string())?;
    // Extensões locais: só as permitidas entram; as outras saem com uma nota.
    let (loaded, exts) = extensions::with_extensions(loaded, &config_dir, &state_dir);
    notes.extend(extensions::hold_back(&mut settings.modules, &exts));

    // Agendado: arquivo seu já existente vira conflito pendente, nunca é sobrescrito.
    let first_apply = match flags.first_apply.as_deref() {
        Some("backup") => FirstApply::BackupOverwrite,
        Some("pending") => FirstApply::KeepPending,
        Some(other) => return Err(format!("--first-apply inválido: {other} (use backup ou pending)")),
        None if unattended => FirstApply::KeepPending,
        None => FirstApply::BackupOverwrite,
    };

    if flags.dry_run {
        let plan = sync::plan_sync(&SyncContext {
            manifests: &loaded,
            settings: &settings,
            env: &env,
            state_dir: &state_dir,
            first_apply,
            registry_version: active.version,
            registry_source: String::new(),
            notes: Vec::new(),
            unattended,
            repair: flags.repair,
        })
        .map_err(|e| e.to_string())?;
        for n in &notes {
            println!("nota: {n}");
        }
        print_plan(&plan);
        return Ok(());
    }

    let mut elevator: Box<dyn Elevator> = if unattended {
        Box::new(NonInteractiveSudo)
    } else {
        Box::new(SudoElevator)
    };
    let log_dir = state_dir.clone();
    let mut sink: Box<dyn FnMut(Event)> = if unattended {
        Box::new(move |event: Event| {
            if matches!(event, Event::Progress { .. }) {
                return;
            }
            let line = event.describe();
            println!("{line}");
            sync::append_log(&log_dir, &line);
        })
    } else {
        Box::new(|event: Event| print_event(&event))
    };

    let report = sync::run_sync(
        SyncContext {
            manifests: &loaded,
            settings: &settings,
            env: &env,
            state_dir: &state_dir,
            first_apply,
            registry_version: active.version,
            registry_source: match active.source {
                Source::Embedded => "embedded".to_string(),
                Source::Remote => "remote".to_string(),
            },
            notes,
            unattended,
            repair: flags.repair,
        },
        elevator.as_mut(),
        &mut sink,
    )
    .map_err(|e| e.to_string())?;

    print_report(&report);
    if unattended {
        sync::append_log(
            &state_dir,
            &format!(
                "sync concluído: {} módulo(s), {} conflito(s), falhas: {}",
                report.modules.len(),
                report.conflicts(),
                report.has_failures()
            ),
        );
    }
    if report.modules.is_empty() {
        println!("nenhum módulo habilitado: use `hiraku enable <módulo>`.");
    }
    if report.has_failures() {
        return Err("o sync terminou com falhas (veja acima)".to_string());
    }
    Ok(())
}

fn cmd_report() -> Result<(), String> {
    let (_, state_dir) = state_context()?;
    match SyncReport::load(&sync::report_path(&state_dir)).map_err(|e| e.to_string())? {
        Some(report) => {
            println!("registry v{} ({})", report.registry_version, report.registry_source);
            print_report(&report);
        }
        None => println!("nenhum sync executado ainda."),
    }
    Ok(())
}

fn cmd_schedule(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let (env, state_dir) = state_context()?;
    let dirs = ScheduleDirs::for_env(&env, &state_dir).map_err(|e| e.to_string())?;
    match flags.positional.first().map(String::as_str) {
        Some("install") => {
            let every = flags
                .every
                .as_deref()
                .map(schedule::parse_interval)
                .transpose()
                .map_err(|e| e.to_string())?
                .unwrap_or(schedule::DEFAULT_INTERVAL_SECS);
            let exe = schedule::scheduled_exe()
                .map_err(|e| format!("não consegui descobrir o caminho do executável: {e}"))?;
            let exe_text = exe.display().to_string();
            if exe_text.contains("/target/debug/") || exe_text.contains("/target/release/") {
                eprintln!("aviso: o agendamento aponta para {exe_text}; ele quebra se você recompilar ou mover o binário.");
            }
            schedule::install_schedule(env.os, &dirs, &exe, every, &ProcessRunner).map_err(|e| e.to_string())?;
            println!("agendado: `hiraku sync --unattended` a cada {}s (log em {})", every, dirs.log_file.display());
            if env.os == hiraku_core::Os::Linux {
                println!("dica: para rodar sem sessão aberta, `loginctl enable-linger $USER`.");
            }
            Ok(())
        }
        Some("remove") => {
            schedule::remove_schedule(env.os, &dirs, &ProcessRunner).map_err(|e| e.to_string())?;
            println!("agendamento removido.");
            Ok(())
        }
        Some("status") => {
            let on = schedule::is_scheduled(env.os, &dirs, &ProcessRunner);
            println!("agendamento: {}", if on { "ativo" } else { "não instalado" });
            Ok(())
        }
        _ => Err("uso: hiraku schedule install [--every 6h] | remove | status".to_string()),
    }
}

fn cmd_tui(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let mut services = hiraku_tui::services::Services::open(flags.registry.clone())?;
    services.origin = "tui".to_string();
    hiraku_tui::run(services)
}

fn cmd_sudo(args: &[String]) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let services = hiraku_tui::services::Services::open(flags.registry.clone())?;
    let root = || SudoElevator.ensure_root().map_err(|e| e.to_string());
    match flags.positional.first().map(String::as_str) {
        None | Some("status") => {
            let info = services.sudo_status();
            if !info.available {
                println!("Aqui não há o que lembrar: os programas não precisam de sudo para instalar, ou não há sudo para você.");
                return Ok(());
            }
            let st = &info.status;
            let state = if st.wide {
                "LIGADO com a regra antiga, ampla (qualquer pacote, até um arquivo local). Rode `hiraku sudo remember` para trocar pela restrita."
            } else if st.on {
                "ligado"
            } else {
                "desligado (instalar pede senha)"
            };
            println!("lembrar o sudo: {state}");
            println!("arquivo: {}", info.file);
            println!("pacotes do {} que a regra libera ({}): {}", info.pm, info.packages.len(), info.packages.join(" "));
            if st.on && !st.wide && !st.missing.is_empty() {
                println!("ainda pedem senha (regra desatualizada): {}  ->  hiraku sudo remember", st.missing.join(" "));
            }
            Ok(())
        }
        Some("remember") => {
            let info = services.sudo_status();
            if !info.available {
                return Err("aqui os programas não precisam de sudo para instalar, ou não há sudo para você".to_string());
            }
            if info.rule.is_empty() {
                return Err(format!("não consegui montar a regra (o {} está fora de /usr/bin?)", info.pm));
            }
            println!("Esta regra vai para {}:\n\n{}", info.file, info.rule);
            println!("Com ela, qualquer programa rodando como você pode instalar esses pacotes (só eles) sem");
            println!("senha, e instalar um pacote roda os scripts dele como root. O resto do sudo continua");
            println!("pedindo senha. Para desfazer: hiraku sudo forget.\n");
            if !std::io::stdin().is_terminal() {
                return Err("a confirmação precisa de um terminal (rode `hiraku sudo remember` num terminal)".to_string());
            }
            print!("Gravar a regra? Digite \"sim\" para confirmar: ");
            std::io::stdout().flush().map_err(|e| e.to_string())?;
            let mut answer = String::new();
            std::io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
            if answer.trim() != "sim" {
                println!("Nada foi gravado.");
                return Ok(());
            }
            println!("{}", services.set_sudo_saved_with(true, root)?);
            Ok(())
        }
        Some("forget") => {
            println!("{}", services.set_sudo_saved_with(false, root)?);
            Ok(())
        }
        Some("log") => {
            let lines = services.root_log(50);
            if lines.is_empty() {
                println!("Nenhuma ação com root registrada ainda.");
            }
            for line in lines {
                println!("{line}");
            }
            Ok(())
        }
        Some(other) => Err(format!("hiraku sudo {other}? use status, remember, forget ou log")),
    }
}

fn when(secs: u64) -> String {
    hiraku_core::elevate::utc_iso(secs).replace('Z', " UTC")
}

fn cmd_history(args: &[String]) -> Result<(), String> {
    let all = args.iter().any(|a| a == "--all");
    let rest: Vec<String> = args.iter().filter(|a| *a != "--all").cloned().collect();
    let flags = parse_flags(&rest)?;
    let env = Environment::detect().map_err(|e| e.to_string())?;
    let state_dir = paths::state_dir(&env).ok_or("não foi possível determinar o diretório de estado")?;
    let h = History::new(&state_dir);
    if let Some(n) = flags.positional.first() {
        let id: u64 = n.parse().map_err(|_| format!("'{n}' não é o número de uma entrada"))?;
        let e = h.get(id).ok_or_else(|| format!("a entrada {id} não existe"))?;
        println!("#{} · {} · {} ({})", e.id, when(e.at), e.title, e.source);
        for c in &e.changes {
            println!("  {c}");
        }
        for f in &e.files {
            println!("\n--- {}", f.path);
            print!("{}", history::file_diff(&state_dir, id, &f.path).map_err(|e| e.to_string())?);
        }
        if e.undoable() {
            println!("\nDesfazer: hiraku undo {id}    Voltar a este ponto: hiraku restore {id}");
        }
        return Ok(());
    }
    let mut entries = h.entries();
    entries.reverse();
    if entries.is_empty() {
        println!("Nada no histórico ainda.");
    }
    let limit = if all { usize::MAX } else { 20 };
    for e in entries.iter().take(limit) {
        let undo = if e.undoable() { "  [undo]" } else { "" };
        println!("#{:<4} {}  {}{undo}", e.id, when(e.at), e.title);
        for c in e.changes.iter().take(3) {
            println!("        {c}");
        }
        if e.changes.len() > 3 {
            println!("        … e mais {} (hiraku history {})", e.changes.len() - 3, e.id);
        }
    }
    if entries.len() > limit {
        println!("({} entradas mais antigas: hiraku history --all)", entries.len() - limit);
    }
    Ok(())
}

fn cmd_undo(args: &[String], undo: bool) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let env = Environment::detect().map_err(|e| e.to_string())?;
    let state_dir = paths::state_dir(&env).ok_or("não foi possível determinar o diretório de estado")?;
    let h = History::new(&state_dir);
    let id = match flags.positional.first() {
        Some(n) => n.parse::<u64>().map_err(|_| format!("'{n}' não é o número de uma entrada"))?,
        None if undo => h
            .entries()
            .iter()
            .rev()
            .find(|e| e.undoable() || e.system_undoable())
            .map(|e| e.id)
            .ok_or("nenhuma mudança para desfazer")?,
        None => return Err("uso: hiraku restore <n> (veja os números em hiraku history)".to_string()),
    };
    // área de trabalho, inicialização, serviços: o hub sabe voltar cada coisa
    if h.get(id).is_some_and(|e| e.system_undoable()) {
        if !undo {
            return Err("essa entrada mudou o sistema, não as preferências: use hiraku undo".into());
        }
        let mut services = hiraku_tui::services::Services::open(flags.registry.clone())?;
        services.origin = "terminal".to_string();
        println!("{}", services.system_undo(id)?);
        return Ok(());
    }
    let known = registry::load_dir(&registry_dir(&flags)?).map_err(|e| e.to_string())?;
    let refs: Vec<&Manifest> = known.iter().collect();
    let file = settings_path(&paths::config_dir(&env).ok_or("não foi possível determinar o diretório de configuração")?);
    let how = if undo { Restore::Undo } else { Restore::Point };
    let (entry, modules) =
        history::restore_settings(&file, &state_dir, id, how, &refs, "terminal").map_err(|e| e.to_string())?;
    match entry {
        Some(e) => {
            println!("{}", e.title);
            for c in &e.changes {
                println!("  {c}");
            }
            println!("\nPara os arquivos acompanharem: hiraku sync   (módulos: {})", modules.join(", "));
            println!("Mudou de ideia? hiraku undo {}", e.id);
        }
        None if undo => println!("Nada a desfazer: o que essa mudança fez já foi mudado de novo depois."),
        None => println!("Nada a fazer: as preferências já estão assim."),
    }
    Ok(())
}

fn print_plan(plan: &sync::SyncPlan) {
    let tag = |o: &str| match o {
        "created" => "criar",
        "updated" => "atualizar",
        "merged" => "mesclar com a sua edição",
        "adopted_with_backup" => "substituir (o seu vai para o backup)",
        "linked" => "linkar",
        "conflict" => "CONFLITO (você decide depois)",
        _ => "?",
    };
    println!("SIMULAÇÃO: nada foi feito.\n");
    for m in &plan.modules {
        let installs: Vec<_> = m.installs.iter().filter(|s| s.action != "nada").collect();
        if m.status == "nada" && m.dropped.is_empty() {
            continue; // nada muda (programa externo ou fixado também não)
        }
        println!("{} ({}){}", m.name, m.id, m.detail.as_deref().map(|d| format!(" — {d}")).unwrap_or_default());
        for s in &installs {
            println!("  {:<10} {}", s.action, s.what);
        }
        for f in &m.files {
            println!("  {:<10} {}{}", "arquivo", f.path, format!("  [{}]", tag(&f.outcome)));
            if f.outcome == "created" {
                if let Some(d) = &f.diff {
                    println!("      (arquivo novo, {} linhas)", d.lines().filter(|l| l.starts_with('+') && !l.starts_with("+++")).count());
                }
            } else if let Some(d) = &f.diff {
                for line in d.lines().skip(2).take(40) {
                    println!("      {line}");
                }
                if d.lines().count() > 42 {
                    println!("      … (diff cortado)");
                }
            }
        }
        for h in &m.hooks {
            println!("  {:<10} {h}", "hook");
        }
        for k in &m.dropped {
            println!("  aviso      opção '{k}' não vale mais nesta versão (fica no padrão)");
        }
    }
    for a in &plan.alias {
        println!("shell: comentaria  {a}");
    }
    if plan.changes == 0 {
        println!("Nada a fazer: tudo já está como as preferências mandam.");
    } else {
        println!("\n{} mudança(s). Para aplicar: hiraku sync", plan.changes);
    }
}

fn cmd_profile(args: &[String]) -> Result<(), String> {
    use hiraku_core::profiles::Profiles;
    // --only a,b (valor separado ou junto)
    let mut only: Option<Vec<String>> = None;
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if let Some(v) = a.strip_prefix("--only=") {
            only = Some(v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect());
        } else if a == "--only" {
            let v = it.next().ok_or("--only precisa da lista de módulos (ex.: --only nvim,kitty)")?;
            only = Some(v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect());
        } else {
            rest.push(a.clone());
        }
    }
    let flags = parse_flags(&rest)?;
    let env = Environment::detect().map_err(|e| e.to_string())?;
    let config_dir = paths::config_dir(&env).ok_or("não foi possível determinar o diretório de configuração")?;
    let state_dir = paths::state_dir(&env).ok_or("não foi possível determinar o diretório de estado")?;
    let file = settings_path(&config_dir);
    let ps = Profiles::new(&config_dir);
    let known = registry_dir(&flags).and_then(|d| registry::load_dir(&d).map_err(|e| e.to_string())).unwrap_or_default();
    let refs: Vec<&Manifest> = known.iter().collect();
    let pos = &flags.positional;
    let arg = |i: usize, what: &str| pos.get(i).cloned().ok_or_else(|| format!("falta {what} (veja hiraku help)"));
    let err = |e: hiraku_core::Error| e.to_string();
    match pos.first().map(String::as_str) {
        None | Some("list") => {
            for p in ps.list() {
                let mark = if p.active { "●" } else { " " };
                let kind = if p.builtin { " (pronto)" } else { "" };
                println!("{mark} {:<26} {}{kind}", p.slug, p.name);
                if !p.description.is_empty() {
                    println!("  {:<26} {}", "", p.description);
                }
            }
            Ok(())
        }
        Some("save") => {
            let name = pos[1..].join(" ");
            if name.trim().is_empty() {
                return Err("uso: hiraku profile save <nome>".to_string());
            }
            let current = Settings::load(&file).map_err(err)?;
            let existing = ps.find(&name).ok().filter(|s| !s.starts_with("pronto-"));
            let slug = ps.save_current(&current, &name, "", "", existing.as_deref()).map_err(err)?;
            println!("Perfil salvo: {slug}{}", if existing.is_some() { " (atualizado)" } else { "" });
            Ok(())
        }
        Some("use") | Some("apply") => {
            let slug = ps.find(&arg(1, "o nome do perfil")?).map_err(err)?;
            let (entry, modules) = ps.apply(&slug, only.as_deref(), &file, &state_dir, &refs, "terminal").map_err(err)?;
            match entry {
                Some(e) => {
                    println!("{}", e.title);
                    for c in &e.changes {
                        println!("  {c}");
                    }
                    println!("\nPara aplicar nos arquivos: hiraku sync   (módulos: {})", modules.join(", "));
                    println!("Mudou de ideia? hiraku undo {}", e.id);
                }
                None => println!("As preferências já estão como esse perfil."),
            }
            Ok(())
        }
        Some("show") => {
            let slug = ps.find(&arg(1, "o nome do perfil")?).map_err(err)?;
            print!("{}", ps.export(&slug).map_err(err)?);
            Ok(())
        }
        Some("diff") => {
            let a = ps.find(&arg(1, "o perfil")?).map_err(err)?;
            let (from, to) = match pos.get(2) {
                Some(b) => (a, ps.find(b).map_err(err)?),
                None => ("atual".to_string(), a),
            };
            let current = Settings::load(&file).map_err(err)?;
            let lines = ps.compare(&from, &to, &current, &refs).map_err(err)?;
            if lines.is_empty() {
                println!("Nenhuma diferença.");
            }
            for l in lines {
                println!("{l}");
            }
            Ok(())
        }
        Some("duplicate") => {
            let slug = ps.find(&arg(1, "o nome do perfil")?).map_err(err)?;
            println!("Cópia: {}", ps.duplicate(&slug, None).map_err(err)?);
            Ok(())
        }
        Some("delete") => {
            let slug = ps.find(&arg(1, "o nome do perfil")?).map_err(err)?;
            ps.delete(&slug).map_err(err)?;
            println!("Perfil apagado: {slug}");
            Ok(())
        }
        Some("export") => {
            let slug = ps.find(&arg(1, "o nome do perfil")?).map_err(err)?;
            let text = ps.export(&slug).map_err(err)?;
            match pos.get(2) {
                Some(path) => {
                    std::fs::write(path, text).map_err(|e| format!("não consegui gravar {path}: {e}"))?;
                    println!("Exportado para {path}");
                }
                None => print!("{text}"),
            }
            Ok(())
        }
        Some("import") => {
            let path = arg(1, "o arquivo")?;
            let text = std::fs::read_to_string(&path).map_err(|e| format!("não consegui ler {path}: {e}"))?;
            let (slug, warnings) = ps.import(&text, &refs).map_err(err)?;
            println!("Importado como: {slug}   (para usar: hiraku profile use {slug})");
            for w in warnings {
                println!("aviso: {w}");
            }
            Ok(())
        }
        Some(other) => Err(format!("hiraku profile {other}? use list, save, use, show, diff, duplicate, delete, export ou import")),
    }
}

fn cmd_apps(args: &[String]) -> Result<(), String> {
    use hiraku_tui::apps::{AppJob, AppRow};
    use hiraku_core::apps::Kind;
    // flags próprias: --installed, --updates, --category X, --from X
    let mut pos = Vec::new();
    let (mut installed, mut updates, mut category, mut from) = (false, false, None::<String>, None::<String>);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--installed" => installed = true,
            "--updates" => updates = true,
            "--category" => category = Some(it.next().ok_or("--category precisa de um nome")?.to_lowercase()),
            "--from" => from = Some(it.next().ok_or("--from precisa de flatpak, native ou cask")?.clone()),
            _ => pos.push(a.clone()),
        }
    }
    let services = hiraku_tui::services::Services::open(None)?;
    let ov = services.apps_overview();
    let find = |q: &str| -> Result<&AppRow, String> {
        let q = q.to_lowercase();
        ov.apps
            .iter()
            .find(|a| a.id == q || a.name.to_lowercase() == q || a.sources.iter().any(|s| s.package.to_lowercase() == q))
            .ok_or_else(|| match hiraku_core::apps::catalog().iter().find(|a| a.id == q || a.name.to_lowercase() == q) {
                Some(a) => format!("{} só tem fonte no Flathub, e esta máquina não tem o flatpak (instale-o pela distro)", a.name),
                None => format!("app '{q}' não está no catálogo (veja hiraku apps list, ou hiraku apps search {q})"),
            })
    };
    let human = |b: Option<u64>| match b {
        Some(b) if b >= 1_000_000_000 => format!("{:.1} GB", b as f64 / 1e9),
        Some(b) if b >= 1_000_000 => format!("{} MB", b / 1_000_000),
        Some(b) => format!("{} kB", b / 1000),
        None => String::new(),
    };
    let run = |jobs: Vec<AppJob>| -> Result<(), String> {
        if jobs.is_empty() {
            println!("Nada a fazer.");
            return Ok(());
        }
        let mut failed = 0;
        for j in &jobs {
            println!("→ {} {} ({})", j.action, j.name, j.package);
            match services.run_app_job(j, true) {
                Ok(m) => println!("  ✓ {m}"),
                Err(e) => {
                    failed += 1;
                    eprintln!("  ✗ {e}");
                }
            }
        }
        if failed > 0 {
            Err(format!("{failed} de {} não deu certo", jobs.len()))
        } else {
            Ok(())
        }
    };
    match pos.first().map(String::as_str) {
        None | Some("list") => {
            if !ov.flatpak {
                println!("(sem flatpak nesta máquina: só os apps da distro aparecem{})", if ov.flatpak_setup.is_some() { "; para ter o Flathub: hiraku apps flatpak" } else { "" });
            } else if !ov.flathub {
                println!("(o Flathub ainda não está configurado: é adicionado no primeiro install)");
            }
            for c in &ov.categories {
                if category.as_ref().is_some_and(|x| &c.to_lowercase() != x) {
                    continue;
                }
                let rows: Vec<&AppRow> = ov
                    .apps
                    .iter()
                    .filter(|a| &a.category == c)
                    .filter(|a| !installed || !a.installed.is_empty())
                    .filter(|a| !updates || a.installed.iter().any(|i| i.update.is_some()))
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                println!("\n{c}");
                for a in rows {
                    let state = match a.installed.first() {
                        Some(i) => {
                            let mut t = format!("{} {} via {}", i.version, human(i.size), i.label);
                            if let Some(u) = &i.update {
                                t += &format!(" → {}", if u.is_empty() { "atualização" } else { u });
                            }
                            if i.pinned {
                                t += " (fixado)";
                            }
                            if a.duplicate {
                                t += " · DUPLICADO";
                            }
                            t
                        }
                        None => format!("de: {}", a.sources.iter().map(|s| s.label.as_str()).collect::<Vec<_>>().join(", ")),
                    };
                    println!("  {} {:<16} {:<22} {state}", if a.installed.is_empty() { " " } else { "●" }, a.id, a.name);
                }
            }
            if !ov.others.is_empty() && category.is_none() {
                println!("\nOutros Flatpaks instalados");
                for o in &ov.others {
                    println!("  ● {:<38} {} {}", o.id, o.installed.version, human(o.installed.size));
                }
            }
            if ov.updates > 0 {
                println!("\n{} com atualização: hiraku apps update", ov.updates);
            }
            Ok(())
        }
        Some("flatpak") => match services.flatpak_setup_job() {
            Some(j) => run(vec![j]),
            None if ov.flatpak => {
                println!("O flatpak já está instalado.{}", if ov.flathub { "" } else { " Adicionando o Flathub…" });
                if !ov.flathub {
                    println!("{}", services.apps_add_flathub()?);
                }
                Ok(())
            }
            None => Err("aqui não dá para instalar o flatpak pelo gerenciador do sistema".into()),
        },
        Some("search") => {
            let q = pos[1..].join(" ");
            for h in services.apps_search(&q)? {
                println!("  {:<40} {:<24} {}", h.id, h.name, h.description);
            }
            println!("Para instalar: hiraku apps install <id>");
            Ok(())
        }
        Some("install") => {
            let wanted = from.as_deref().map(|f| Kind::from_name(f).ok_or("--from: flatpak, native ou cask")).transpose()?;
            let mut jobs = Vec::new();
            for q in &pos[1..] {
                // id de Flatpak fora do catálogo (de hiraku apps search)
                if q.split('.').count() >= 3 && find(q).is_err() {
                    jobs.push(AppJob { action: "install".into(), kind: Kind::Flatpak, package: q.clone(), name: q.clone(), system: false });
                    continue;
                }
                let a = find(q)?;
                let src = a
                    .sources
                    .iter()
                    .find(|s| wanted.map_or(true, |w| s.kind == w))
                    .ok_or_else(|| format!("{}: não há essa fonte nesta máquina (tem: {})", a.name, a.sources.iter().map(|s| s.label.as_str()).collect::<Vec<_>>().join(", ")))?;
                println!("{}: {} — {}", a.name, src.label, src.trust);
                jobs.push(AppJob { action: "install".into(), kind: src.kind, package: src.package.clone(), name: a.name.clone(), system: false });
            }
            if jobs.is_empty() {
                return Err("uso: hiraku apps install <app>... (veja hiraku apps list)".into());
            }
            run(jobs)
        }
        Some(action @ ("remove" | "update" | "pin" | "unpin")) => {
            if action == "update" && pos.len() == 1 {
                return run(services.apps_update_jobs(&ov));
            }
            let mut jobs = Vec::new();
            for q in &pos[1..] {
                let a = find(q)?;
                if a.installed.is_empty() {
                    return Err(format!("{} não está instalado", a.name));
                }
                for i in &a.installed {
                    jobs.push(AppJob { action: action.into(), kind: i.kind, package: i.package.clone(), name: a.name.clone(), system: i.system });
                }
            }
            if jobs.is_empty() {
                return Err(format!("uso: hiraku apps {action} <app>..."));
            }
            run(jobs)
        }
        Some("info") => {
            let a = find(pos.get(1).ok_or("uso: hiraku apps info <app>")?)?;
            println!("{} — {}\n{}\nPágina oficial: {}", a.name, a.category, a.description, a.homepage);
            for s in &a.sources {
                println!("\nFonte: {} ({})\n  {}", s.label, s.package, s.trust);
            }
            for i in &a.installed {
                println!("\nInstalado via {}: {} {}{}", i.label, i.version, human(i.size), if i.pinned { " (versão fixada)" } else { "" });
            }
            if let Some(src) = a.installed.first().map(|i| (i.kind, i.package.clone(), i.system)).or_else(|| a.sources.first().map(|s| (s.kind, s.package.clone(), false))) {
                let d = services.app_detail(src.0, &src.1, src.2)?;
                if d.permissions.is_empty() {
                    println!("\nPermissões: {}", d.permissions_note);
                } else {
                    println!("\nPermissões ({}):", d.permissions_note);
                    for p in &d.permissions {
                        println!("  · {p}");
                    }
                }
                if !d.dependencies.is_empty() {
                    let more = d.dependencies.len().saturating_sub(12);
                    let shown = d.dependencies.iter().take(12).cloned().collect::<Vec<_>>().join(", ");
                    println!("Depende de: {shown}{}", if more > 0 { format!(" e mais {more}") } else { String::new() });
                }
            }
            Ok(())
        }
        Some(other) => Err(format!("hiraku apps {other}: use list, search, install, remove, update, pin, unpin, info ou flatpak")),
    }
}

fn cmd_devices() -> Result<(), String> {
    let services = hiraku_tui::services::Services::open(None)?;
    let d = services.displays();
    println!(
        "Telas ({}{})",
        if d.backend.is_empty() {
            "só leitura"
        } else {
            &d.backend
        },
        if d.can_change { "" } else { ", só leitura" }
    );
    for x in &d.displays {
        let state = if x.enabled {
            format!(
                "{}x{} a {:.0} Hz{}{}",
                x.width,
                x.height,
                x.refresh,
                if x.rotation != "normal" {
                    format!(", {}", x.rotation)
                } else {
                    String::new()
                },
                x.scale.map(|s| format!(", escala {s}")).unwrap_or_default()
            )
        } else {
            "desligada".into()
        };
        println!(
            "  {:<12} {state}{}",
            x.name,
            if x.primary { " (principal)" } else { "" }
        );
        let modes: Vec<String> = x
            .modes
            .iter()
            .take(6)
            .map(|m| {
                format!(
                    "{}x{}{}",
                    m.width,
                    m.height,
                    if m.rates.len() > 1 {
                        format!(
                            " ({})",
                            m.rates
                                .iter()
                                .map(|r| format!("{r:.0}"))
                                .collect::<Vec<_>>()
                                .join("/")
                        )
                    } else {
                        String::new()
                    }
                )
            })
            .collect();
        if !modes.is_empty() {
            println!("  {:<12} modos: {}", "", modes.join(", "));
        }
    }
    if let Some(n) = &d.note {
        println!("  {n}");
    }
    match services.power_profiles() {
        Some(p) => println!(
            "\nEnergia: {} (perfis: {}){}",
            p.current.unwrap_or_default(),
            p.profiles.join(", "),
            p.degraded
                .map(|d| format!(" — limitado: {d}"))
                .unwrap_or_default()
        ),
        None => println!("\nEnergia: sem o power-profiles-daemon"),
    }
    let a = services.audio();
    println!("\nÁudio");
    for (t, list) in [("saída", &a.outputs), ("entrada", &a.inputs)] {
        for x in list {
            println!(
                "  {} {:<8} {:<34} {:>3}%{}  {}",
                if x.default { "●" } else { " " },
                t,
                x.description,
                x.volume,
                if x.mute { " mudo" } else { "" },
                x.name
            );
        }
    }
    if let Some(n) = &a.note {
        println!("  {n}");
    }
    match services.mice() {
        Some(m) if !m.is_empty() => {
            println!("\nMouse");
            for x in m {
                println!(
                    "  {:<22} {} DPI  ({})",
                    x.name,
                    x.dpi.map(|d| d.to_string()).unwrap_or("?".into()),
                    x.id
                );
            }
        }
        _ => {}
    }
    let r = services.rgb();
    if r.installed {
        println!("\nRGB");
        for x in &r.devices {
            println!(
                "  {:>2}. {:<32} {}  modo: {}",
                x.id,
                x.name,
                x.kind,
                x.mode.clone().unwrap_or_default()
            );
        }
    }
    if let Some(n) = &r.note {
        println!("\nRGB: {n}");
    }
    Ok(())
}

fn cmd_display(args: &[String]) -> Result<(), String> {
    let mut services = hiraku_tui::services::Services::open(None)?;
    services.origin = "terminal".to_string();
    let out = args.first().ok_or(
        "uso: hiraku display <tela> <LxA@Hz> [--rotate r] [--scale s] [--pos X,Y] | --off",
    )?;
    let d = services.displays();
    let cur = d
        .displays
        .iter()
        .find(|x| &x.name == out)
        .ok_or_else(|| format!("{out} não está conectada (veja hiraku devices)"))?;
    let flag = |f: &str| {
        args.iter()
            .position(|a| a == f)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let spec = if args.iter().any(|a| a == "--off") {
        "off".to_string()
    } else {
        let mode = args
            .get(1)
            .filter(|m| !m.starts_with("--"))
            .cloned()
            .unwrap_or_else(|| format!("{}x{}@{:.2}", cur.width, cur.height, cur.refresh));
        let mode = if mode.contains('@') {
            mode
        } else {
            format!("{mode}@{:.2}", cur.refresh)
        };
        let rot = flag("--rotate").unwrap_or_else(|| cur.rotation.clone());
        let pos = flag("--pos").unwrap_or_else(|| format!("{},{}", cur.x, cur.y));
        let scale = flag("--scale")
            .or_else(|| cur.scale.map(|s| s.to_string()))
            .unwrap_or_default();
        format!("{mode}|{rot}|{pos}|{scale}|on")
    };
    let before = services.display_apply(out, &spec)?;
    println!("Mudou. Manter assim? [s/N] (volta sozinha em 15 s)");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut l = String::new();
        let _ = std::io::stdin().read_line(&mut l);
        let _ = tx.send(l);
    });
    let keep = rx
        .recv_timeout(std::time::Duration::from_secs(15))
        .is_ok_and(|l| matches!(l.trim().to_lowercase().as_str(), "s" | "sim" | "y"));
    if keep {
        services.display_confirm(out, &before, &spec)?;
        println!("Mantido. Mudou de ideia? hiraku undo");
    } else {
        services.display_revert(out, &before)?;
        println!("Voltei como estava.");
    }
    Ok(())
}

fn cmd_power(args: &[String]) -> Result<(), String> {
    let mut services = hiraku_tui::services::Services::open(None)?;
    services.origin = "terminal".to_string();
    let p = args
        .first()
        .ok_or("uso: hiraku power performance|balanced|power-saver")?;
    println!("{}\nMudou de ideia? hiraku undo", services.power_set(p)?);
    Ok(())
}

fn cmd_audio(args: &[String]) -> Result<(), String> {
    let services = hiraku_tui::services::Services::open(None)?;
    let (what, name, act) = match args {
        [w, n, a, ..] => (w.as_str(), n.as_str(), a.as_str()),
        _ => {
            return Err(
                "uso: hiraku audio output|input <nome> default|mute|unmute|<volume%>".into(),
            )
        }
    };
    let what = match what {
        "saida" | "saída" => "output",
        "entrada" => "input",
        o => o,
    };
    match act {
        "default" | "padrao" => services.audio_set(what, name, "default", 0)?,
        "mute" | "mudo" => services.audio_set(what, name, "mute", 1)?,
        "unmute" => services.audio_set(what, name, "mute", 0)?,
        v => services.audio_set(
            what,
            name,
            "volume",
            v.trim_end_matches('%')
                .parse()
                .map_err(|_| "volume em %, ex.: 60")?,
        )?,
    }
    println!("Pronto.");
    Ok(())
}

fn cmd_rgb(args: &[String]) -> Result<(), String> {
    let services = hiraku_tui::services::Services::open(None)?;
    if args.first().map(String::as_str) == Some("profile") {
        println!(
            "{}",
            services.rgb_profile(args.get(1).ok_or("uso: hiraku rgb profile <nome>")?)?
        );
        return Ok(());
    }
    let color = args
        .first()
        .ok_or("uso: hiraku rgb <#RRGGBB> [--device N]")?;
    let dev = args
        .iter()
        .position(|a| a == "--device")
        .and_then(|i| args.get(i + 1))
        .and_then(|d| d.parse().ok());
    println!("{}", services.rgb_color(dev, color)?);
    Ok(())
}

fn cmd_doctor(args: &[String]) -> Result<(), String> {
    let mut services = hiraku_tui::services::Services::open(None)?;
    services.origin = "terminal".to_string();
    if args.first().map(String::as_str) == Some("fix") {
        let id = args.get(1).ok_or("uso: hiraku doctor fix <id>")?;
        println!("{}\nMudou de ideia? hiraku undo", services.diagnose_fix(id)?);
        return Ok(());
    }
    for c in services.diagnose()? {
        let mark = match c.level.as_str() {
            "ok" => "✓",
            "info" => "i",
            "warn" => "!",
            _ => "✗",
        };
        println!("{mark} {:<28} {}", c.title, c.detail);
        if let Some((id, label)) = &c.fix {
            println!("  {:<28} {label}: hiraku doctor fix {id}", "");
        }
    }
    Ok(())
}

fn cmd_clean(args: &[String]) -> Result<(), String> {
    use hiraku_tui::maintenance::human;
    let mut services = hiraku_tui::services::Services::open(None)?;
    services.origin = "terminal".to_string();
    match args.first().map(String::as_str) {
        None | Some("list") => {
            for i in services.cleanup_overview()? {
                println!("{:<16} {:<38} {:>9}{}", i.id, i.title, i.size.map(human).unwrap_or_else(|| "?".into()), if i.needs_root { "  (pede senha)" } else { "" });
                println!("{:<16} o quê: {}\n{:<16} risco: {}\n{:<16} volta: {}", "", i.what, "", i.risk, "", i.undo);
                for p in i.parts.iter().take(12) {
                    println!("{:<18}· {:<30} {:>9}", "", p.name, human(p.size));
                }
                println!();
            }
            println!("Limpar: hiraku clean <item> (o cache pede as partes: hiraku clean cache mozilla pip)");
            Ok(())
        }
        Some(id) => {
            println!("{}", services.cleanup_run(id, &args[1..], true)?);
            Ok(())
        }
    }
}

fn cmd_bigfiles(args: &[String]) -> Result<(), String> {
    use hiraku_tui::maintenance::human;
    let mut services = hiraku_tui::services::Services::open(None)?;
    services.origin = "terminal".to_string();
    let min: u64 = args.first().and_then(|a| a.parse().ok()).unwrap_or(100);
    let (files, complete) = services.big_files(min)?;
    if let Some(i) = args.iter().position(|a| a == "--trash") {
        let pick: Vec<String> = args[i + 1..].iter().filter_map(|n| n.parse::<usize>().ok()).filter_map(|n| files.get(n.wrapping_sub(1)).map(|f| f.path.clone())).collect();
        if pick.is_empty() {
            return Err("diga os números (da lista) depois de --trash".into());
        }
        println!("{}\nMudou de ideia? hiraku undo", services.trash_files(&pick)?);
        return Ok(());
    }
    for (n, f) in files.iter().enumerate() {
        println!("{:>3}. {:>9}  {:>5} dias  {}{}", n + 1, human(f.size), f.days, f.path, if f.hidden { "  (pasta de programa)" } else { "" });
    }
    if !complete {
        println!("(a busca parou no limite de tempo: a pasta pessoal é grande)");
    }
    if files.is_empty() {
        println!("Nenhum arquivo de {min} MB para cima.");
    } else {
        println!("\nMandar para a lixeira: hiraku bigfiles {min} --trash 1 3 …");
    }
    Ok(())
}

fn cmd_hw(args: &[String]) -> Result<(), String> {
    let mut m = hiraku_tui::hardware::HwMonitor::new()?;
    if args.first().map(String::as_str) == Some("kill") {
        let pid: u32 = args.get(1).and_then(|p| p.parse().ok()).ok_or("uso: hiraku hw kill <pid>")?;
        println!("{}", m.kill(pid)?);
        return Ok(());
    }
    // a primeira leitura só marca o ponto de partida do uso de CPU e da rede
    std::thread::sleep(std::time::Duration::from_millis(600));
    let s = m.sample();
    let gb = |b: u64| format!("{:.1} GB", b as f64 / 1e9);
    let rate = |b: u64| if b >= 1_000_000 { format!("{:.1} MB/s", b as f64 / 1e6) } else { format!("{} kB/s", b / 1000) };
    let (d, h) = (s.uptime / 86400, s.uptime % 86400 / 3600);
    println!("{} · {} · kernel {} · ligado há {}{}h{:02}", s.host, s.os, s.kernel, if d > 0 { format!("{d}d ") } else { String::new() }, h, s.uptime % 3600 / 60);
    for a in &s.alerts {
        println!("{} {}", if a.level == "err" { "✗" } else { "!" }, a.text);
    }
    println!("\nProcessador  {} · {} núcleos{} · {} MHz · {:.0}% em uso{}", s.cpu.brand, s.cpu.logical, s.cpu.physical.map(|p| format!(" ({p} físicos)")).unwrap_or_default(), s.cpu.freq, s.cpu.usage, s.load.map(|l| format!(" · carga {:.2} {:.2} {:.2}", l[0], l[1], l[2])).unwrap_or_default());
    println!("Memória      {} de {} ({} livres){}", gb(s.mem.used), gb(s.mem.total), gb(s.mem.available), if s.mem.swap_total > 0 { format!(" · swap {} de {}", gb(s.mem.swap_used), gb(s.mem.swap_total)) } else { String::new() });
    for g in &s.gpus {
        let mut extra = Vec::new();
        if let Some(u) = g.usage { extra.push(format!("{u:.0}%")); }
        if let Some(t) = g.temp { extra.push(format!("{t:.0} °C")); }
        if let (Some(u), Some(t)) = (g.mem_used, g.mem_total) { extra.push(format!("{} de {}", gb(u), gb(t))); }
        if let Some(p) = g.power { extra.push(format!("{p:.0} W")); }
        println!("Vídeo        {}{}", g.name, if extra.is_empty() { String::new() } else { format!(" · {}", extra.join(" · ")) });
    }
    if let Some(b) = &s.battery {
        println!("Bateria      {:.0}% · {}{}{}", b.percent, b.status, b.minutes.map(|m| format!(" · {}h{:02}", m / 60, m % 60)).unwrap_or_default(), b.health.map(|h| format!(" · saúde {h:.0}%")).unwrap_or_default());
    }
    println!("\nDiscos");
    for d in &s.disks {
        println!("  {:<22} {:>9} de {:>9} livres  {:.0}% usado  {} {}", d.mount, gb(d.free), gb(d.total), 100.0 - d.free as f64 / d.total as f64 * 100.0, d.fs, d.kind);
    }
    if !s.temps.is_empty() {
        println!("\nTemperaturas");
        for t in &s.temps {
            println!("  {:<30} {:.0} °C", t.label, t.value);
        }
    }
    for f in &s.fans {
        println!("  ventoinha {:<20} {} rpm", f.label, f.rpm);
    }
    if !s.net.is_empty() {
        println!("\nRede");
        for n in &s.net {
            println!("  {:<12} ↓ {:<12} ↑ {}", n.iface, rate(n.rx_rate), rate(n.tx_rate));
        }
    }
    println!("\nQuem mais gasta");
    for p in s.procs.iter().take(10) {
        println!("  {:>7}  {:<24} {:>5.1}% CPU  {:>9}{}", p.pid, p.name, p.cpu, format!("{} MB", p.mem / 1_000_000), if p.mine { "" } else { "  (outro usuário)" });
    }
    Ok(())
}

fn cmd_desktop(args: &[String]) -> Result<(), String> {
    let mut services = hiraku_tui::services::Services::open(None)?;
    services.origin = "terminal".to_string();
    match args.first().map(String::as_str) {
        None | Some("list") => {
            let ov = services.desktop_overview();
            println!("Área de trabalho: {}", ov.label);
            if let Some(n) = &ov.note {
                println!("{n}");
            }
            let mut sec = String::new();
            for d in &ov.settings {
                if d.section != sec {
                    println!("\n{}", d.section);
                    sec = d.section.clone();
                }
                let shown = d.choices.iter().find(|c| c.value == d.value).map_or(d.value.as_str(), |c| c.label.as_str());
                println!("  {:<16} {:<28} {shown}", d.id, d.label);
                if d.kind == "choice" && d.choices.len() <= 10 {
                    println!("  {:<16} {:<28} opções: {}", "", "", d.choices.iter().map(|c| c.value.as_str()).collect::<Vec<_>>().join(", "));
                }
            }
            if !ov.settings.is_empty() {
                println!("\nMudar: hiraku desktop set <id> <valor>   (desfaz com hiraku undo)");
            }
            Ok(())
        }
        Some("set") => {
            let id = args.get(1).ok_or("uso: hiraku desktop set <id> <valor>")?;
            let value = args[2..].join(" ");
            if value.is_empty() {
                return Err("uso: hiraku desktop set <id> <valor>".into());
            }
            println!("{}", services.desktop_set(id, &value)?);
            println!("Mudou de ideia? hiraku undo");
            Ok(())
        }
        Some(o) => Err(format!("hiraku desktop {o}: use list ou set")),
    }
}

fn cmd_startup(args: &[String]) -> Result<(), String> {
    let mut services = hiraku_tui::services::Services::open(None)?;
    services.origin = "terminal".to_string();
    let id = || args.get(1).map(String::as_str).ok_or_else(|| "falta o app (ex.: discord.desktop; veja hiraku startup list)".to_string());
    let msg = match args.first().map(String::as_str) {
        None | Some("list") => {
            for a in services.startup_list()? {
                let origin = match a.origin.as_str() {
                    "user" => "seu",
                    "both" => "do sistema, ajustado",
                    _ => "do sistema",
                };
                let mark = if a.enabled && a.applies { "●" } else { " " };
                let extra = if a.applies { "" } else { " (não vale neste desktop)" };
                println!("{mark} {:<40} {:<26} {origin}{extra}", a.id, a.name);
            }
            println!("\n● = abre no login. Ligar/desligar: hiraku startup on|off <app.desktop>; pôr um app: hiraku startup add <app.desktop>");
            return Ok(());
        }
        Some("on") => services.startup_set(id()?, true)?,
        Some("off") => services.startup_set(id()?, false)?,
        Some("add") => services.startup_add(id()?)?,
        Some("remove") => services.startup_remove(id()?)?,
        Some("apps") => {
            for a in services.installed_apps()? {
                println!("  {:<48} {}", a.id, a.name);
            }
            return Ok(());
        }
        Some(o) => return Err(format!("hiraku startup {o}: use list, on, off, add, remove ou apps")),
    };
    println!("{msg}\nMudou de ideia? hiraku undo");
    Ok(())
}

fn cmd_service(args: &[String]) -> Result<(), String> {
    let mut services = hiraku_tui::services::Services::open(None)?;
    services.origin = "terminal".to_string();
    match args.first().map(String::as_str) {
        None | Some("list") => {
            let system = args.iter().any(|a| a == "--system");
            for u in services.services_list(system)? {
                let st = match (u.unit.active.as_str(), u.unit.state.as_str()) {
                    ("active", _) => "rodando",
                    ("failed", _) => "FALHOU",
                    _ => "parado",
                };
                println!("  {:<38} {:<8} {:<10} {}", u.unit.unit, st, u.unit.state, u.unit.description);
            }
            if system {
                println!("\n(serviços do sistema: só leitura aqui; mexer neles pede root e pode deixar o sistema sem rede, som ou login)");
            }
            Ok(())
        }
        Some(action @ ("start" | "stop" | "restart" | "enable" | "disable")) => {
            let unit = args.get(1).ok_or("falta o serviço (veja hiraku service list)")?;
            let unit = if unit.ends_with(".service") { unit.clone() } else { format!("{unit}.service") };
            println!("{}", services.service_action(&unit, action)?);
            if action != "restart" {
                println!("Mudou de ideia? hiraku undo");
            }
            Ok(())
        }
        Some(o) => Err(format!("hiraku service {o}: use list, start, stop, restart, enable ou disable")),
    }
}

fn cmd_look(args: &[String], what: &str) -> Result<(), String> {
    let flags = parse_flags(args)?;
    let mut services = hiraku_tui::services::Services::open(flags.registry.clone())?;
    services.origin = "terminal".to_string();
    let pos = &flags.positional;
    let done = |(msg, modules): (String, Vec<String>)| {
        println!("{msg}");
        if !modules.is_empty() {
            println!("Para aplicar nos arquivos: hiraku sync   (módulos: {})", modules.join(", "));
        }
        println!("Mudou de ideia? hiraku undo");
    };
    match (what, pos.first().map(String::as_str)) {
        ("theme", None | Some("list")) => {
            for t in services.global_themes() {
                let mark = if t.current { "●" } else { " " };
                let name = match &t.tag {
                    Some(tag) => format!("{} ★ {tag}", t.name),
                    None => t.name.clone(),
                };
                println!(
                    "{mark} {:<16} {:<22} nvim: {:<22} vim: {}",
                    t.id,
                    name,
                    t.nvim_name.as_deref().unwrap_or("-"),
                    t.vim_name.as_deref().unwrap_or("-")
                );
            }
            Ok(())
        }
        ("theme", Some("apply") | Some("use")) => {
            let id = pos.get(1).ok_or("uso: hiraku theme apply <tema> (veja hiraku theme list)")?;
            done(services.apply_global_theme(id)?);
            Ok(())
        }
        ("font", None | Some("list")) => {
            for f in services.fonts() {
                let mark = if f.active { "●" } else { " " };
                let st = match (f.installed, f.enabled) {
                    (true, _) => "instalada",
                    (false, true) => "instala no próximo sync",
                    (false, false) => "não instalada",
                };
                println!("{mark} {:<26} {st}", f.family);
            }
            Ok(())
        }
        ("font", Some("use")) => {
            let family = pos[1..].join(" ");
            if family.is_empty() {
                return Err("uso: hiraku font use <família> (veja hiraku font list)".to_string());
            }
            let real = services
                .fonts()
                .into_iter()
                .find(|f| f.family.eq_ignore_ascii_case(&family) || f.family.to_lowercase().starts_with(&family.to_lowercase()))
                .map(|f| f.family)
                .ok_or_else(|| format!("fonte '{family}' não existe (veja hiraku font list)"))?;
            done(services.apply_font(&real)?);
            Ok(())
        }
        ("icons", Some(v @ ("on" | "off"))) => {
            done(services.set_icons(v == "on")?);
            Ok(())
        }
        _ => Err(format!("uso: hiraku {what} … (veja hiraku help)")),
    }
}
