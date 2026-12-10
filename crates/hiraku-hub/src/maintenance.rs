//! Manutenção: limpeza (cada item diz o que apaga, o risco e se dá para desfazer),
//! arquivos grandes (vão para a lixeira, com desfazer no Histórico), apps sem uso e um
//! diagnóstico de problemas comuns. Nada de "otimizar tudo": cada ação é escolhida.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use hiraku_core::env::{PkgManager, Privilege};
use hiraku_core::history::{History, SystemChange};
use hiraku_core::maintenance::{self as core, BigFile};
use serde::Serialize;

use crate::apps::capture;
use crate::services::Services;

#[derive(Debug, Clone, Serialize)]
pub struct Part {
    pub name: String,
    pub size: u64,
}

/// Uma coisa que dá para limpar.
#[derive(Debug, Clone, Serialize)]
pub struct CleanItem {
    pub id: String,
    pub title: String,
    /// O que é apagado.
    pub what: String,
    /// O que pode dar errado.
    pub risk: String,
    /// Dá para desfazer? Em uma frase.
    pub undo: String,
    /// Bytes (None = não dá para saber antes).
    pub size: Option<u64>,
    pub needs_root: bool,
    /// Partes que dá para escolher (subpastas do cache).
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnusedApp {
    pub id: String,
    pub name: String,
    /// Dias sem abrir (None = nunca abriu).
    pub days: Option<u64>,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub id: String,
    pub title: String,
    /// ok, info, warn, err
    pub level: String,
    pub detail: String,
    /// Ação que resolve (id para `diagnose_fix`) e o rótulo do botão.
    pub fix: Option<(String, String)>,
    /// Ou uma página/aba do app onde resolver ("system:cleanup", "updates"...).
    pub go: Option<(String, String)>,
}

fn s(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|x| x.to_string()).collect()
}

const SEC: Duration = Duration::from_secs(8);

fn cache_dir(home: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        return home.join("Library/Caches");
    }
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".cache"))
}

fn pkg_cache(pm: PkgManager) -> Option<(&'static str, Vec<&'static str>)> {
    match pm {
        PkgManager::Apt => Some(("/var/cache/apt/archives", vec!["apt-get", "clean"])),
        PkgManager::Dnf => Some(("/var/cache/libdnf5", vec!["dnf", "clean", "packages"])),
        PkgManager::Pacman => Some(("/var/cache/pacman/pkg", vec!["pacman", "-Sc", "--noconfirm"])),
        PkgManager::Zypper => Some(("/var/cache/zypp/packages", vec!["zypper", "clean", "--all"])),
        _ => None,
    }
}

/// Apaga tudo dentro de `dir` (a pasta fica), menos os nomes em `keep`. Devolve bytes.
fn empty_dir(dir: &Path, only: Option<&[String]>, keep: &[&str]) -> Result<u64, String> {
    let before = core::dir_size(dir, 2_000_000, Duration::from_secs(30)).bytes;
    let rd = std::fs::read_dir(dir).map_err(|e| format!("não consegui abrir {}: {e}", dir.display()))?;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if keep.contains(&name.as_str()) {
            continue;
        }
        let is_loose = e.path().symlink_metadata().is_ok_and(|m| !m.is_dir());
        if let Some(only) = only {
            let key = if is_loose { "(arquivos soltos)" } else { name.as_str() };
            if !only.iter().any(|o| o == key) {
                continue;
            }
        }
        // o que não der (arquivo em uso, sem permissão) fica; o resto vai
        let _ = if is_loose { std::fs::remove_file(e.path()) } else { std::fs::remove_dir_all(e.path()) };
    }
    let after = core::dir_size(dir, 2_000_000, Duration::from_secs(30)).bytes;
    Ok(before.saturating_sub(after))
}

pub fn human(b: u64) -> String {
    if b >= 1_000_000_000 {
        format!("{:.1} GB", b as f64 / 1e9)
    } else if b >= 1_000_000 {
        format!("{} MB", b / 1_000_000)
    } else {
        format!("{} kB", b / 1000)
    }
}

impl Services {
    fn mhome(&self) -> Result<PathBuf, String> {
        self.env.home.clone().ok_or_else(|| "não sei qual é a pasta pessoal".to_string())
    }

    fn root_needed(&self) -> bool {
        self.env.privilege != Privilege::Root
    }

    /// O que dá para limpar, com o tamanho de cada coisa.
    pub fn cleanup_overview(&self) -> Result<Vec<CleanItem>, String> {
        let home = self.mhome()?;
        let cache = cache_dir(&home);
        let mut out = Vec::new();
        let thumbs = cache.join("thumbnails");
        if thumbs.is_dir() {
            out.push(CleanItem {
                id: "thumbnails".into(),
                title: "Miniaturas de imagens".into(),
                what: "As prévias que o gerenciador de arquivos guarda das suas fotos e vídeos.".into(),
                risk: "Nenhum: as pastas com muitas imagens ficam um pouco mais lentas na primeira vez.".into(),
                undo: "Não precisa: são refeitas sozinhas.".into(),
                size: Some(core::dir_size(&thumbs, 500_000, SEC).bytes),
                needs_root: false,
                parts: Vec::new(),
            });
        }
        if cache.is_dir() {
            let parts: Vec<Part> = core::children_sizes(&cache, SEC)
                .into_iter()
                .filter(|(n, s)| n != "thumbnails" && n != "hiraku" && s.bytes > 0)
                .map(|(name, s)| Part { name, size: s.bytes })
                .collect();
            out.push(CleanItem {
                id: "cache".into(),
                title: "Cache dos programas".into(),
                what: format!("Arquivos temporários que os programas guardam em {} para abrir mais rápido. Escolha quais.", cache.display()),
                risk: "Baixo: o programa refaz o cache, e pode ficar mais lento na próxima vez. Feche o programa antes (navegador, por exemplo).".into(),
                undo: "Não dá para desfazer, mas não faz falta: cada programa recria o seu.".into(),
                size: Some(parts.iter().map(|p| p.size).sum()),
                needs_root: false,
                parts,
            });
        }
        let trash = core::trash_dir(&home).join("files");
        if trash.is_dir() {
            let t = core::dir_size(&trash, 1_000_000, SEC);
            out.push(CleanItem {
                id: "trash".into(),
                title: "Lixeira".into(),
                what: format!("{} {} na lixeira.", t.files, if t.files == 1 { "arquivo" } else { "arquivos" }),
                risk: "Apaga de vez: confira antes se não há nada que você queira de volta.".into(),
                undo: "Não dá para desfazer.".into(),
                size: Some(t.bytes),
                needs_root: false,
                parts: Vec::new(),
            });
        }
        if hiraku_core::env::command_exists("flatpak") {
            out.push(CleanItem {
                id: "flatpak_unused".into(),
                title: "Bibliotecas do Flatpak sem uso".into(),
                what: "Runtimes (GNOME, KDE, drivers) que nenhum app instalado usa mais, sobras de apps removidos.".into(),
                risk: "Nenhum: o flatpak só remove o que nenhum app precisa.".into(),
                undo: "Se um app novo precisar de algum, ele baixa de novo ao instalar.".into(),
                size: None,
                needs_root: false,
                parts: Vec::new(),
            });
        }
        if let Some((dir, _)) = self.env.pkg_manager.and_then(pkg_cache) {
            if Path::new(dir).is_dir() {
                out.push(CleanItem {
                    id: "pkg_cache".into(),
                    title: "Pacotes baixados do sistema".into(),
                    what: format!("Os instaladores (.deb/.rpm) que o {} guardou depois de instalar ou atualizar.", self.env.pkg_manager.map_or("sistema", |p| p.as_str())),
                    risk: "Nenhum para o que está instalado. Sem eles, voltar um pacote para a versão anterior exige baixar de novo.".into(),
                    undo: "Não dá para desfazer (e não faz falta).".into(),
                    size: Some(core::dir_size(Path::new(dir), 200_000, SEC).bytes),
                    needs_root: self.root_needed(),
                    parts: Vec::new(),
                });
            }
        }
        if hiraku_core::env::command_exists("journalctl") {
            if let Some(size) = capture(&s(&["journalctl", "--disk-usage"]), 10).and_then(|t| core::parse_journal_usage(&t)) {
                out.push(CleanItem {
                    id: "journal".into(),
                    title: "Registros antigos do sistema".into(),
                    what: "O diário do systemd (journal): mantém só as últimas 2 semanas.".into(),
                    risk: "Baixo: some o registro de problemas mais antigos que isso.".into(),
                    undo: "Não dá para desfazer.".into(),
                    size: Some(size),
                    needs_root: self.root_needed(),
                    parts: Vec::new(),
                });
            }
        }
        // nada a limpar: não ocupa a tela
        out.retain(|i| i.size != Some(0));
        Ok(out)
    }

    /// Limpa um item (só as partes escolhidas, no caso do cache). `interactive`: o sudo
    /// pode perguntar a senha no terminal; no app ela já foi dada (`sudo -n`).
    pub fn cleanup_run(&self, id: &str, parts: &[String], interactive: bool) -> Result<String, String> {
        let home = self.mhome()?;
        let cache = cache_dir(&home);
        let root = |argv: Vec<&str>| -> Result<(), String> {
            let mut a: Vec<String> = argv.iter().map(|x| x.to_string()).collect();
            if self.root_needed() {
                a.insert(0, "sudo".into());
                if !interactive {
                    a.insert(1, "-n".into());
                }
            }
            let out = Command::new(&a[0]).args(&a[1..]).stdin(if interactive { Stdio::inherit() } else { Stdio::null() }).output().map_err(|e| e.to_string())?;
            if self.root_needed() {
                hiraku_core::elevate::audit(&a.join(" "), out.status.success());
            }
            if out.status.success() {
                Ok(())
            } else {
                let err = String::from_utf8_lossy(&out.stderr);
                Err(if err.contains("password is required") { "precisa da senha do sudo".into() } else { format!("`{}` falhou: {}", a.join(" "), err.trim().lines().last().unwrap_or("")) })
            }
        };
        let freed = match id {
            "thumbnails" => empty_dir(&cache.join("thumbnails"), None, &[])?,
            "cache" => {
                if parts.is_empty() {
                    return Err("escolha o que limpar".into());
                }
                if parts.iter().any(|p| p.contains('/') || p == ".." || p == "hiraku") {
                    return Err("parte inválida".into());
                }
                empty_dir(&cache, Some(parts), &["hiraku", "thumbnails"])?
            }
            "trash" => {
                let t = core::trash_dir(&home);
                let n = empty_dir(&t.join("files"), None, &[])?;
                let _ = empty_dir(&t.join("info"), None, &[]);
                n
            }
            "flatpak_unused" => {
                let out = Command::new("flatpak").args(["uninstall", "--unused", "-y", "--noninteractive", "--user"]).output().map_err(|e| e.to_string())?;
                // as do sistema pedem senha (polkit): só as do usuário aqui
                if !out.status.success() {
                    return Err(format!("o flatpak não conseguiu: {}", String::from_utf8_lossy(&out.stderr).trim()));
                }
                let txt = String::from_utf8_lossy(&out.stdout);
                return Ok(if txt.contains("Nothing unused") || txt.trim().is_empty() { "Nenhuma biblioteca sem uso.".into() } else { "Bibliotecas sem uso removidas.".into() });
            }
            "pkg_cache" => {
                let (dir, argv) = self.env.pkg_manager.and_then(pkg_cache).ok_or("sem gerenciador de pacotes conhecido")?;
                let before = core::dir_size(Path::new(dir), 200_000, SEC).bytes;
                root(argv)?;
                before.saturating_sub(core::dir_size(Path::new(dir), 200_000, SEC).bytes)
            }
            "journal" => {
                let before = capture(&s(&["journalctl", "--disk-usage"]), 10).and_then(|t| core::parse_journal_usage(&t)).unwrap_or(0);
                root(vec!["journalctl", "--vacuum-time=2weeks"])?;
                before.saturating_sub(capture(&s(&["journalctl", "--disk-usage"]), 10).and_then(|t| core::parse_journal_usage(&t)).unwrap_or(before))
            }
            other => return Err(format!("item desconhecido: {other}")),
        };
        Ok(format!("{} liberados", human(freed)))
    }

    /// Itens de limpeza desta lista que pedem a senha do sudo.
    pub fn cleanup_need_root(&self, ids: &[String]) -> bool {
        self.root_needed() && ids.iter().any(|i| i == "pkg_cache" || i == "journal")
    }

    /// Arquivos grandes na pasta pessoal (100 MB para cima, por padrão).
    pub fn big_files(&self, min_mb: u64) -> Result<(Vec<BigFile>, bool), String> {
        let home = self.mhome()?;
        let skip = [".cache", ".local/share/Trash", ".local/share/flatpak", ".var/app", "snap", ".local/share/containers", ".rustup", ".cargo/registry"];
        Ok(core::big_files(&home, min_mb.max(10) * 1_000_000, &skip, 60, Duration::from_secs(20)))
    }

    /// Manda arquivos para a lixeira (dá para desfazer no Histórico ou pela lixeira).
    pub fn trash_files(&self, paths: &[String]) -> Result<String, String> {
        let home = self.mhome()?;
        let mut changes = Vec::new();
        let mut lines = Vec::new();
        let mut total = 0;
        let mut errors = Vec::new();
        for p in paths {
            let path = PathBuf::from(p);
            // só dentro da pasta pessoal e só arquivos (nada de pasta inteira por aqui)
            if !path.is_absolute() || !path.starts_with(&home) || path.components().any(|c| c.as_os_str() == "..") {
                errors.push(format!("{p}: fora da pasta pessoal"));
                continue;
            }
            let Ok(md) = path.symlink_metadata() else {
                errors.push(format!("{p}: não existe mais"));
                continue;
            };
            if !md.is_file() {
                errors.push(format!("{p}: não é um arquivo"));
                continue;
            }
            match core::trash(&home, &path) {
                Ok(name) => {
                    total += md.len();
                    lines.push(format!("Lixeira · {}: movido ({})", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), human(md.len())));
                    changes.push(SystemChange { key: format!("trash|{name}|{p}"), before: Some("aqui".into()), after: Some("lixeira".into()) });
                }
                Err(e) => errors.push(e),
            }
        }
        if !changes.is_empty() {
            let n = changes.len();
            History::new(&self.state_dir)
                .record_system(&format!("{n} {} para a lixeira ({})", if n == 1 { "arquivo" } else { "arquivos" }, human(total)), lines, changes, &self.origin, None)
                .map_err(|e| e.to_string())?;
        }
        match (paths.len() - errors.len(), errors.is_empty()) {
            (0, _) => Err(errors.join("; ")),
            (n, true) => Ok(format!("{n} na lixeira ({} a mais de espaço quando esvaziar)", human(total))),
            (n, false) => Ok(format!("{n} na lixeira; não deu: {}", errors.join("; "))),
        }
    }

    /// Apps do Flatpak que você não abre há tempo (pela pasta de dados em ~/.var/app).
    pub fn unused_apps(&self, days: u64) -> Result<Vec<UnusedApp>, String> {
        let home = self.mhome()?;
        if !hiraku_core::env::command_exists("flatpak") {
            return Ok(Vec::new());
        }
        let list = capture(&s(&["flatpak", "list", "--app", "--columns=application,name,version,size,origin,installation"]), 20).unwrap_or_default();
        let now = std::time::SystemTime::now();
        let mut out = Vec::new();
        for f in hiraku_core::apps::parse_flatpak_list(&list) {
            let (id, name, size) = (f.id.clone(), f.name.clone(), hiraku_core::apps::parse_size(&f.size).unwrap_or(0));
            let data = home.join(".var/app").join(&id);
            // a pasta de dados muda sempre que o app roda (config, cache, estado)
            let last = ["", "config", "cache", "data", ".local/state"]
                .iter()
                .filter_map(|sub| data.join(sub).metadata().ok()?.modified().ok())
                .max();
            let d = last.and_then(|m| now.duration_since(m).ok()).map(|d| d.as_secs() / 86400);
            if d.is_none_or(|d| d >= days) {
                out.push(UnusedApp { id, name, days: d, size });
            }
        }
        out.sort_by_key(|a| std::cmp::Reverse(a.days.unwrap_or(u64::MAX)));
        Ok(out)
    }

    /// Problemas comuns, com o que fazer.
    pub fn diagnose(&self) -> Result<Vec<Check>, String> {
        let home = self.mhome()?;
        let mut out = Vec::new();
        let mut add = |id: &str, title: &str, level: &str, detail: String, fix: Option<(&str, &str)>, go: Option<(&str, &str)>| {
            out.push(Check {
                id: id.into(),
                title: title.into(),
                level: level.into(),
                detail,
                fix: fix.map(|(a, b)| (a.into(), b.into())),
                go: go.map(|(a, b)| (a.into(), b.into())),
            });
        };
        // espaço na pasta pessoal
        if let Some(d) = capture(&s(&["df", "-P", "-B1", &home.to_string_lossy()]), 5).and_then(|t| {
            let l = t.lines().nth(1)?.split_whitespace().map(str::to_string).collect::<Vec<_>>();
            Some((l.get(1)?.parse::<u64>().ok()?, l.get(3)?.parse::<u64>().ok()?))
        }) {
            let (total, free) = d;
            let p = free as f64 / total.max(1) as f64 * 100.0;
            if p < 5.0 {
                add("disk", "Espaço em disco", "err", format!("Só {} livres ({p:.0}%): programas podem falhar ao salvar e o sistema pode não atualizar.", human(free)), None, Some(("system:cleanup", "Ver o que limpar")));
            } else if p < 12.0 {
                add("disk", "Espaço em disco", "warn", format!("{} livres ({p:.0}%).", human(free)), None, Some(("system:cleanup", "Ver o que limpar")));
            } else {
                add("disk", "Espaço em disco", "ok", format!("{} livres ({p:.0}%).", human(free)), None, None);
            }
        }
        // links quebrados nas pastas de programas do usuário
        let mut broken = Vec::new();
        for d in [home.join(".local/bin"), home.join(".local/share/applications")] {
            broken.extend(core::broken_symlinks(&d));
        }
        if broken.is_empty() {
            add("symlinks", "Atalhos de programas", "ok", "Nenhum atalho quebrado em ~/.local/bin.".into(), None, None);
        } else {
            let names: Vec<String> = broken.iter().take(5).map(|(l, _)| l.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).collect();
            add("symlinks", "Atalhos de programas", "warn", format!("{} quebrado(s), apontando para o que não existe mais: {}.", broken.len(), names.join(", ")), Some(("symlinks", "Tirar os quebrados")), None);
        }
        // ~/.local/bin no PATH do terminal
        let path = std::env::var("PATH").unwrap_or_default();
        let local_bin = home.join(".local/bin");
        if local_bin.is_dir() && !path.split(':').any(|p| Path::new(p) == local_bin) {
            add("path", "Programas instalados sem sudo", "warn", "~/.local/bin não está no PATH desta sessão: o que o Hiraku instala ali pode não abrir pelo nome. Entrar de novo na sessão costuma resolver.".into(), None, None);
        }
        // serviços com falha
        // sem o systemd respondendo (contêiner, WSL), "nenhum com falha" seria chute
        let alive = |scope: &str| capture(&s(&["systemctl", scope, "is-system-running"]), 5).is_some_and(|t| !matches!(t.trim(), "" | "offline" | "unknown"));
        if hiraku_core::env::command_exists("systemctl") && (alive("--user") || alive("--system")) {
            let failed = |scope: &str| -> Vec<String> {
                capture(&s(&["systemctl", scope, "--failed", "--no-legend", "--plain", "--no-pager"]), 10)
                    .map(|t| t.lines().filter_map(|l| l.trim_start_matches(['●', ' ']).split_whitespace().next().map(str::to_string)).filter(|u| !u.is_empty()).collect())
                    .unwrap_or_default()
            };
            let (u, sys) = (failed("--user"), failed("--system"));
            if u.is_empty() && sys.is_empty() {
                add("failed", "Serviços", "ok", "Nenhum serviço com falha.".into(), None, None);
            } else {
                add("failed", "Serviços", "warn", format!("Com falha: {}.", u.iter().chain(&sys).cloned().collect::<Vec<_>>().join(", ")), None, Some(("system:services", "Ver os serviços")));
            }
        }
        // relógio sincronizado (sem isso, sites e atualizações dão erro de certificado)
        if hiraku_core::env::command_exists("timedatectl") {
            if let Some(v) = capture(&s(&["timedatectl", "show", "-p", "NTPSynchronized", "--value"]), 5) {
                match v.trim() {
                    "yes" => add("clock", "Relógio", "ok", "Sincronizado pela internet.".into(), None, None),
                    "no" => add("clock", "Relógio", "warn", "Não está sincronizado: hora errada causa erro de certificado em sites e atualizações. Ligue \"Data e hora automáticas\" nas configurações do sistema.".into(), None, None),
                    _ => {}
                }
            }
        }
        // pacotes quebrados (Debian/Ubuntu)
        if self.env.pkg_manager == Some(PkgManager::Apt) {
            if let Some(t) = capture(&s(&["dpkg", "--audit"]), 15) {
                if t.trim().is_empty() {
                    add("dpkg", "Pacotes do sistema", "ok", "Nenhum pacote pela metade.".into(), None, None);
                } else {
                    add("dpkg", "Pacotes do sistema", "err", "Há pacotes instalados pela metade (uma atualização foi interrompida). No terminal: sudo dpkg --configure -a".into(), None, None);
                }
            }
        }
        // memória de troca
        if let Ok(t) = std::fs::read_to_string("/proc/meminfo") {
            let kb = |k: &str| t.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0);
            let (mem, swap) = (kb("MemTotal:") * 1024, kb("SwapTotal:") * 1024);
            if swap == 0 && mem < 8_000_000_000 {
                add("swap", "Memória de troca (swap)", "info", format!("Sem swap e com {} de RAM: se a memória acabar, programas são fechados à força. Muitas distros usam zram para isso.", human(mem)), None, None);
            }
        }
        // a lixeira grande também é espaço
        let t = core::dir_size(&core::trash_dir(&home).join("files"), 300_000, SEC);
        if t.bytes > 1_000_000_000 {
            add("trash", "Lixeira", "info", format!("{} na lixeira, ocupando espaço.", human(t.bytes)), None, Some(("system:cleanup", "Esvaziar")));
        }
        Ok(out)
    }

    /// Resolve um problema do diagnóstico (só os que têm conserto seguro e com volta).
    pub fn diagnose_fix(&self, id: &str) -> Result<String, String> {
        let home = self.mhome()?;
        match id {
            "symlinks" => {
                let mut changes = Vec::new();
                let mut lines = Vec::new();
                for d in [home.join(".local/bin"), home.join(".local/share/applications")] {
                    for (link, target) in core::broken_symlinks(&d) {
                        std::fs::remove_file(&link).map_err(|e| format!("não consegui tirar {}: {e}", link.display()))?;
                        lines.push(format!("Atalho quebrado · {}: tirado", link.display()));
                        changes.push(SystemChange { key: format!("symlink|{}", link.display()), before: Some(target.to_string_lossy().to_string()), after: None });
                    }
                }
                let n = changes.len();
                History::new(&self.state_dir).record_system(&format!("{n} atalho(s) quebrado(s) tirado(s)"), lines, changes, &self.origin, None).map_err(|e| e.to_string())?;
                Ok(format!("{n} atalho(s) quebrado(s) tirado(s)"))
            }
            other => Err(format!("não sei consertar «{other}» daqui")),
        }
    }
}

/// Para o desfazer do Histórico (chamado pelo `desktop::read_key`/`write_key`).
pub(crate) fn read_trash_key(home: &Path, name: &str, original: &str) -> Option<String> {
    if core::trash_dir(home).join("files").join(name).symlink_metadata().is_ok() {
        Some("lixeira".into())
    } else if Path::new(original).symlink_metadata().is_ok() {
        Some("aqui".into())
    } else {
        None
    }
}

pub(crate) fn write_trash_key(home: &Path, name: &str, original: &str, value: Option<&str>) -> Result<(), String> {
    match value {
        Some("aqui") => core::untrash(home, name, Path::new(original)),
        Some("lixeira") => core::trash(home, Path::new(original)).map(|_| ()),
        _ => Err("valor inválido".into()),
    }
}

pub(crate) fn read_symlink_key(link: &str) -> Option<String> {
    std::fs::read_link(link).ok().map(|t| t.to_string_lossy().to_string())
}

pub(crate) fn write_symlink_key(link: &str, target: Option<&str>) -> Result<(), String> {
    match target {
        #[cfg(unix)]
        Some(t) => std::os::unix::fs::symlink(t, link).map_err(|e| format!("não consegui recriar {link}: {e}")),
        #[cfg(not(unix))]
        Some(_) => Err("links só no Linux/macOS".into()),
        None => std::fs::remove_file(link).map_err(|e| e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hiraku_core::env::{Arch, Environment, Os};

    fn services(home: &Path) -> Services {
        Services {
            env: Environment { os: Os::Linux, arch: Some(Arch::X86_64), distro: None, pkg_manager: Some(PkgManager::Apt), privilege: Privilege::Sudo, use_root: false, home: Some(home.to_path_buf()) },
            state_dir: home.join("state"),
            settings_file: home.join("cfg/settings.toml"),
            manifests: Vec::new(),
            registry_version: 0,
            registry_source: "local".to_string(),
            registry_override: None,
            extensions: Vec::new(),
            origin: "app".to_string(),
        }
    }

    #[test]
    fn trash_big_file_and_undo_from_history() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let s = services(home);
        let f = home.join("Downloads/ubuntu.iso");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, vec![1u8; 2048]).unwrap();
        // fora da pasta pessoal: não
        assert!(s.trash_files(&["/etc/passwd".into()]).is_err());
        let msg = s.trash_files(&[f.to_string_lossy().to_string()]).unwrap();
        assert!(msg.starts_with("1 na lixeira"), "{msg}");
        assert!(!f.exists());
        let e = History::new(&s.state_dir).entries().into_iter().max_by_key(|e| e.id).unwrap();
        assert!(e.system_undoable());
        s.system_undo(e.id).unwrap();
        assert_eq!(std::fs::read(&f).unwrap().len(), 2048, "voltou da lixeira");
    }

    #[cfg(unix)]
    #[test]
    fn broken_shortcuts_fixed_and_undone() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let s = services(home);
        let bin = home.join(".local/bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::os::unix::fs::symlink("/nao/existe/nvim", bin.join("nvim")).unwrap();
        let checks = s.diagnose().unwrap();
        let c = checks.iter().find(|c| c.id == "symlinks").unwrap();
        assert_eq!(c.level, "warn");
        assert!(c.detail.contains("nvim"));
        s.diagnose_fix("symlinks").unwrap();
        assert!(bin.join("nvim").symlink_metadata().is_err());
        let e = History::new(&s.state_dir).entries().into_iter().max_by_key(|e| e.id).unwrap();
        s.system_undo(e.id).unwrap();
        assert_eq!(std::fs::read_link(bin.join("nvim")).unwrap(), Path::new("/nao/existe/nvim"));
    }

    #[test]
    fn cleanup_cache_only_what_was_chosen() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let s = services(home);
        let cache = cache_dir(home); // ~/.cache, ou ~/Library/Caches no macOS
        for (d, n) in [("mozilla", 3000), ("pip", 2000), ("hiraku", 500), ("thumbnails", 100)] {
            std::fs::create_dir_all(cache.join(d)).unwrap();
            std::fs::write(cache.join(d).join("x"), vec![0u8; n]).unwrap();
        }
        let ov = s.cleanup_overview().unwrap();
        let c = ov.iter().find(|i| i.id == "cache").unwrap();
        assert_eq!(c.parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["mozilla", "pip"], "sem o do hiraku nem as miniaturas");
        assert!(s.cleanup_run("cache", &["../..".into()], false).is_err());
        assert_eq!(s.cleanup_run("cache", &["pip".into()], false).unwrap(), "2 kB liberados");
        assert!(cache.join("mozilla/x").exists() && !cache.join("pip").exists() && cache.join("hiraku/x").exists());
        assert!(ov.iter().any(|i| i.id == "thumbnails"));
        assert!(!s.cleanup_need_root(&["cache".into()]) && s.cleanup_need_root(&["journal".into()]));
    }
}
