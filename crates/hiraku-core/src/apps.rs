//! Central de apps: o catálogo de aplicativos recomendados e a parte pura de instalar,
//! remover e atualizar por Flatpak (Flathub) ou pelo gerenciador de pacotes da distro.
//!
//! Só fontes oficiais: o Flathub (sandbox, permissões visíveis), o repositório da
//! distro (assinado por ela), o Homebrew e o winget. Nada de script de terceiros nem
//! `.deb` solto baixado da internet. Aqui ficam o catálogo, as linhas de comando e a
//! leitura da saída de cada ferramenta; rodar fica com quem chama (`hiraku-hub`).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::env::PkgManager;

/// Endereço oficial do Flathub (o que o próprio flathub.org manda adicionar).
pub const FLATHUB_URL: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

/// Ordem das categorias na tela.
pub const CATEGORIES: [&str; 8] = [
    "Navegadores",
    "Produtividade",
    "Desenvolvimento",
    "Design",
    "Multimídia",
    "Comunicação",
    "Jogos",
    "Utilitários",
];

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct CatalogApp {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub homepage: String,
    #[serde(default)]
    pub recommended: bool,
    pub flatpak: Option<String>,
    pub apt: Option<String>,
    pub dnf: Option<String>,
    pub pacman: Option<String>,
    pub zypper: Option<String>,
    /// Fórmula do Homebrew (programa de terminal ou com interface própria).
    pub brew: Option<String>,
    /// Cask do Homebrew (app de macOS).
    pub cask: Option<String>,
    pub winget: Option<String>,
}

#[derive(Deserialize)]
struct CatalogFile {
    app: Vec<CatalogApp>,
}

/// O catálogo embutido (lido uma vez).
pub fn catalog() -> &'static [CatalogApp] {
    static CATALOG: OnceLock<Vec<CatalogApp>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        toml::from_str::<CatalogFile>(include_str!("apps-catalog.toml"))
            .map(|f| f.app)
            .unwrap_or_default()
    })
}

/// De onde vem um app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Flatpak (Flathub).
    Flatpak,
    /// Gerenciador de pacotes desta máquina (apt, dnf, pacman, zypper, brew, winget).
    Native,
    /// Cask do Homebrew.
    Cask,
}

impl Kind {
    pub fn from_name(s: &str) -> Option<Kind> {
        match s {
            "flatpak" => Some(Kind::Flatpak),
            "native" => Some(Kind::Native),
            "cask" => Some(Kind::Cask),
            _ => None,
        }
    }
}

/// Nome curto da fonte, para a tela.
pub fn source_label(kind: Kind, pm: Option<PkgManager>) -> String {
    match (kind, pm) {
        (Kind::Flatpak, _) => "Flathub".to_string(),
        (Kind::Cask, _) => "Homebrew Cask".to_string(),
        (Kind::Native, Some(PkgManager::Brew)) => "Homebrew".to_string(),
        (Kind::Native, Some(PkgManager::Winget)) => "winget".to_string(),
        (Kind::Native, Some(pm)) => format!("Distro ({})", pm.as_str()),
        (Kind::Native, None) => "Distro".to_string(),
    }
}

/// Por que dá para confiar nessa fonte (uma frase).
pub fn source_trust(kind: Kind, pm: Option<PkgManager>) -> &'static str {
    match (kind, pm) {
        (Kind::Flatpak, _) => "Flatpak do Flathub: roda isolado (sandbox) e as permissões ficam à vista; atualiza sem senha.",
        (Kind::Cask, _) | (Kind::Native, Some(PkgManager::Brew)) => "Homebrew: receitas revisadas no repositório oficial, com checagem do arquivo baixado.",
        (Kind::Native, Some(PkgManager::Winget)) => "winget: repositório oficial da Microsoft, com o instalador do próprio fabricante.",
        _ => "Repositório oficial da sua distro: pacote assinado por ela e atualizado junto com o sistema. Pede a senha do sudo.",
    }
}

impl CatalogApp {
    /// O nome do pacote no gerenciador desta máquina.
    pub fn native(&self, pm: PkgManager) -> Option<&str> {
        match pm {
            PkgManager::Apt => self.apt.as_deref(),
            PkgManager::Dnf => self.dnf.as_deref(),
            PkgManager::Pacman => self.pacman.as_deref(),
            PkgManager::Zypper => self.zypper.as_deref(),
            PkgManager::Brew => self.brew.as_deref(),
            PkgManager::Winget => self.winget.as_deref(),
            PkgManager::Scoop => None,
        }
    }

    /// Fontes disponíveis nesta máquina, na ordem de preferência (Flathub primeiro,
    /// quando há flatpak: isolado e sem senha).
    pub fn sources(&self, pm: Option<PkgManager>, flatpak: bool) -> Vec<(Kind, String)> {
        let mut out = Vec::new();
        if flatpak {
            if let Some(f) = &self.flatpak {
                out.push((Kind::Flatpak, f.clone()));
            }
        }
        if let Some(pm) = pm {
            if pm == PkgManager::Brew {
                if let Some(c) = &self.cask {
                    out.push((Kind::Cask, c.clone()));
                }
            }
            if let Some(n) = self.native(pm) {
                out.push((Kind::Native, n.to_string()));
            }
        }
        out
    }
}

fn v(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

fn with_sudo(mut argv: Vec<String>, sudo: bool) -> Vec<String> {
    if sudo {
        argv.insert(0, "sudo".to_string());
    }
    argv
}

/// `system`: Flatpak instalado para todos os usuários (mexer nele precisa de root).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target<'a> {
    pub kind: Kind,
    pub package: &'a str,
    pub pm: Option<PkgManager>,
    pub system: bool,
}

impl Target<'_> {
    /// Precisa de root (fora quando já se é root).
    pub fn needs_root(&self) -> bool {
        match self.kind {
            Kind::Flatpak => self.system,
            Kind::Cask => false,
            Kind::Native => self.pm.is_some_and(|p| p.needs_root()),
        }
    }

    fn scope(&self) -> &'static str {
        if self.system {
            "--system"
        } else {
            "--user"
        }
    }

    /// Linha de comando para instalar.
    pub fn install(&self, sudo: bool) -> Option<Vec<String>> {
        let p = self.package;
        let argv = match self.kind {
            Kind::Flatpak => v(&["flatpak", "install", self.scope(), "-y", "--noninteractive", "flathub", p]),
            Kind::Cask => v(&["brew", "install", "--cask", p]),
            Kind::Native => crate::pkg::pkg_command(self.pm?, p, false, false),
        };
        Some(with_sudo(argv, sudo && self.needs_root()))
    }

    /// Linha de comando para remover.
    pub fn remove(&self, sudo: bool) -> Option<Vec<String>> {
        let p = self.package;
        let argv = match (self.kind, self.pm) {
            (Kind::Flatpak, _) => v(&["flatpak", "uninstall", self.scope(), "-y", "--noninteractive", p]),
            (Kind::Cask, _) => v(&["brew", "uninstall", "--cask", p]),
            (Kind::Native, Some(PkgManager::Apt)) => v(&["apt-get", "remove", "-y", p]),
            (Kind::Native, Some(PkgManager::Dnf)) => v(&["dnf", "remove", "-y", p]),
            (Kind::Native, Some(PkgManager::Pacman)) => v(&["pacman", "-R", "--noconfirm", p]),
            (Kind::Native, Some(PkgManager::Zypper)) => v(&["zypper", "--non-interactive", "remove", p]),
            (Kind::Native, Some(PkgManager::Brew)) => v(&["brew", "uninstall", p]),
            (Kind::Native, Some(PkgManager::Winget)) => v(&["winget", "uninstall", "--exact", "--silent", "--id", p]),
            _ => return None,
        };
        Some(with_sudo(argv, sudo && self.needs_root()))
    }

    /// Linha de comando para atualizar só este app.
    pub fn update(&self, sudo: bool) -> Option<Vec<String>> {
        let p = self.package;
        let argv = match (self.kind, self.pm) {
            (Kind::Flatpak, _) => v(&["flatpak", "update", self.scope(), "-y", "--noninteractive", p]),
            (Kind::Cask, _) => v(&["brew", "upgrade", "--cask", p]),
            (Kind::Native, Some(PkgManager::Apt)) => v(&["apt-get", "install", "--only-upgrade", "-y", p]),
            (Kind::Native, Some(PkgManager::Dnf)) => v(&["dnf", "upgrade", "-y", p]),
            (Kind::Native, Some(PkgManager::Pacman)) => v(&["pacman", "-S", "--needed", "--noconfirm", p]),
            (Kind::Native, Some(PkgManager::Zypper)) => v(&["zypper", "--non-interactive", "update", p]),
            (Kind::Native, Some(pm)) => crate::pkg::pkg_upgrade_command(pm, p, false)?,
            _ => return None,
        };
        Some(with_sudo(argv, sudo && self.needs_root()))
    }

    /// Fixar a versão (não atualizar) ou soltar de novo. Flatpak (`flatpak mask`),
    /// Homebrew (`brew pin`) e apt (`apt-mark hold`).
    pub fn pin(&self, on: bool, sudo: bool) -> Option<Vec<String>> {
        let p = self.package;
        let argv = match (self.kind, self.pm) {
            (Kind::Flatpak, _) if on => v(&["flatpak", "mask", self.scope(), p]),
            (Kind::Flatpak, _) => v(&["flatpak", "mask", self.scope(), "--remove", p]),
            (Kind::Native, Some(PkgManager::Brew)) => v(&["brew", if on { "pin" } else { "unpin" }, p]),
            (Kind::Native, Some(PkgManager::Apt)) => v(&["apt-mark", if on { "hold" } else { "unhold" }, p]),
            _ => return None,
        };
        Some(with_sudo(argv, sudo && self.needs_root()))
    }
}

/// Atualizar todos os Flatpaks de uma instalação.
pub fn flatpak_update_all(system: bool, sudo: bool) -> Vec<String> {
    with_sudo(
        v(&["flatpak", "update", if system { "--system" } else { "--user" }, "-y", "--noninteractive"]),
        sudo && system,
    )
}

/// Adicionar o Flathub para o usuário (sem senha).
pub fn flathub_add() -> Vec<String> {
    v(&["flatpak", "remote-add", "--user", "--if-not-exists", "flathub", FLATHUB_URL])
}

// ------------------------------------------------------------------ leitura da saída

/// Um app Flatpak instalado (`flatpak list --app --columns=application,name,version,size,origin,installation`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FlatpakApp {
    pub id: String,
    pub name: String,
    pub version: String,
    pub size: String,
    pub origin: String,
    /// "user" ou "system".
    pub installation: String,
}

pub fn parse_flatpak_list(text: &str) -> Vec<FlatpakApp> {
    text.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').map(str::trim).collect();
            if c.len() < 6 || c[0].is_empty() || !c[0].contains('.') {
                return None;
            }
            Some(FlatpakApp {
                id: c[0].to_string(),
                name: c[1].to_string(),
                version: c[2].to_string(),
                size: c[3].to_string(),
                origin: c[4].to_string(),
                installation: c[5].to_string(),
            })
        })
        .collect()
}

/// `flatpak remote-ls --updates --app --columns=application,version`: id -> versão nova.
pub fn parse_flatpak_updates(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|l| {
            let mut c = l.split('\t').map(str::trim);
            let id = c.next().filter(|s| s.contains('.'))?;
            Some((id.to_string(), c.next().unwrap_or("").to_string()))
        })
        .collect()
}

/// `flatpak mask`: um padrão por linha (ignora cabeçalhos).
pub fn parse_flatpak_masks(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && l.contains('.') && !l.contains(' '))
        .map(str::to_string)
        .collect()
}

/// `flatpak remotes --columns=name,url,options`: (nome, endereço, instalação).
pub fn parse_flatpak_remotes(text: &str) -> Vec<(String, String, String)> {
    text.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').map(str::trim).collect();
            if c.is_empty() || c[0].is_empty() {
                return None;
            }
            let opts = c.get(2).copied().unwrap_or("");
            let inst = if opts.split(',').any(|o| o.trim() == "user") { "user" } else { "system" };
            Some((c[0].to_string(), c.get(1).copied().unwrap_or("").to_string(), inst.to_string()))
        })
        .collect()
}

/// Um resultado de `flatpak search` (`--columns=application,name,description,version,remotes`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchHit {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub remotes: String,
}

pub fn parse_flatpak_search(text: &str) -> Vec<SearchHit> {
    text.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').map(str::trim).collect();
            if c.len() < 2 || !c[0].contains('.') {
                return None;
            }
            Some(SearchHit {
                id: c[0].to_string(),
                name: c[1].to_string(),
                description: c.get(2).copied().unwrap_or("").to_string(),
                version: c.get(3).copied().unwrap_or("").to_string(),
                remotes: c.get(4).copied().unwrap_or("").to_string(),
            })
        })
        .collect()
}

/// Permissões de um Flatpak (`flatpak info --show-permissions`, ou o `[Context]` dos
/// metadados) em frases curtas. As que mais pesam vêm primeiro.
pub fn summarize_permissions(text: &str) -> Vec<String> {
    let mut ctx: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut in_ctx = false;
    for l in text.lines().map(str::trim) {
        if l.starts_with('[') {
            in_ctx = l == "[Context]";
            continue;
        }
        if !in_ctx {
            continue;
        }
        if let Some((k, val)) = l.split_once('=') {
            ctx.insert(k.trim().to_string(), val.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect());
        }
    }
    let has = |k: &str, x: &str| ctx.get(k).is_some_and(|v| v.iter().any(|i| i == x));
    let mut out = Vec::new();
    let fs = ctx.get("filesystems").cloned().unwrap_or_default();
    if fs.iter().any(|f| f.trim_end_matches(":ro") == "host" || f.trim_end_matches(":rw") == "host") {
        out.push("Todos os arquivos do computador".to_string());
    } else if fs.iter().any(|f| f.starts_with("home")) {
        out.push("Todos os arquivos da sua pasta pessoal".to_string());
    }
    let folders: Vec<String> = fs
        .iter()
        .filter(|f| !f.starts_with("host") && !f.starts_with("home") && !f.starts_with('!'))
        .map(|f| {
            let (p, ro) = match f.strip_suffix(":ro") {
                Some(p) => (p, true),
                None => (f.trim_end_matches(":rw").trim_end_matches(":create"), false),
            };
            let name = match p {
                "xdg-download" => "Downloads".to_string(),
                "xdg-documents" => "Documentos".to_string(),
                "xdg-pictures" => "Imagens".to_string(),
                "xdg-music" => "Música".to_string(),
                "xdg-videos" => "Vídeos".to_string(),
                "xdg-desktop" => "Área de trabalho".to_string(),
                o => o.to_string(),
            };
            if ro {
                format!("{name} (só leitura)")
            } else {
                name
            }
        })
        .collect();
    if !folders.is_empty() {
        out.push(format!("Pastas: {}", folders.join(", ")));
    }
    if has("shared", "network") {
        out.push("Internet".to_string());
    }
    if has("devices", "all") {
        out.push("Todos os dispositivos (câmera, controles, USB)".to_string());
    } else if has("devices", "dri") {
        out.push("Placa de vídeo (aceleração)".to_string());
    }
    if has("sockets", "pulseaudio") {
        out.push("Áudio (tocar e gravar)".to_string());
    }
    if has("sockets", "x11") || has("sockets", "wayland") || has("sockets", "fallback-x11") {
        out.push("Janela na tela".to_string());
    }
    if has("sockets", "system-bus") || has("sockets", "session-bus") {
        out.push("Falar livremente com outros programas (barramento D-Bus)".to_string());
    }
    if out.is_empty() {
        out.push("Nenhuma permissão especial: fica totalmente isolado".to_string());
    }
    out
}

/// Um pacote nativo instalado: versão e tamanho em KiB (quando a ferramenta diz).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NativePkg {
    pub version: String,
    pub size_kib: Option<u64>,
}

/// Comando que lista versão (e tamanho) dos pacotes pedidos.
pub fn native_query(pm: PkgManager, pkgs: &[String], cask: bool) -> Option<Vec<String>> {
    let mut argv = match pm {
        PkgManager::Apt => v(&["dpkg-query", "-W", "-f=${Package}\t${Version}\t${Installed-Size}\t${db:Status-Status}\n"]),
        PkgManager::Dnf | PkgManager::Zypper => v(&["rpm", "-q", "--qf", "%{NAME}\t%{VERSION}-%{RELEASE}\t%{SIZE}\tinstalled\n"]),
        PkgManager::Pacman => v(&["pacman", "-Q"]),
        PkgManager::Brew if cask => v(&["brew", "list", "--cask", "--versions"]),
        PkgManager::Brew => v(&["brew", "list", "--formula", "--versions"]),
        PkgManager::Winget | PkgManager::Scoop => return None,
    };
    argv.extend(pkgs.iter().cloned());
    Some(argv)
}

/// Lê a saída de `native_query`. Pacotes que faltam simplesmente não aparecem.
pub fn parse_native_query(pm: PkgManager, text: &str) -> BTreeMap<String, NativePkg> {
    let mut out = BTreeMap::new();
    for l in text.lines() {
        match pm {
            PkgManager::Apt | PkgManager::Dnf | PkgManager::Zypper => {
                let c: Vec<&str> = l.split('\t').collect();
                if c.len() >= 4 && c[3].trim() == "installed" {
                    let size = c[2].trim().parse::<u64>().ok();
                    // rpm dá bytes, dpkg dá KiB
                    let size_kib = if pm == PkgManager::Apt { size } else { size.map(|b| b / 1024) };
                    out.insert(c[0].to_string(), NativePkg { version: c[1].to_string(), size_kib });
                }
            }
            _ => {
                let mut w = l.split_whitespace();
                if let (Some(n), Some(ver)) = (w.next(), w.next()) {
                    if !n.starts_with("error") && !n.ends_with(':') {
                        out.insert(n.to_string(), NativePkg { version: ver.to_string(), size_kib: None });
                    }
                }
            }
        }
    }
    out
}

/// Comando que lista as atualizações pendentes do gerenciador (sem root, sem baixar nada).
pub fn native_updates_query(pm: PkgManager) -> Option<Vec<String>> {
    Some(match pm {
        PkgManager::Apt => v(&["apt", "list", "--upgradable"]),
        PkgManager::Dnf => v(&["dnf", "-q", "--cacheonly", "check-update"]),
        PkgManager::Pacman => v(&["pacman", "-Qu"]),
        PkgManager::Zypper => v(&["zypper", "-q", "--no-refresh", "list-updates"]),
        PkgManager::Brew => v(&["brew", "outdated", "--verbose"]),
        PkgManager::Winget | PkgManager::Scoop => return None,
    })
}

/// pacote -> versão nova (vazio quando a ferramenta não diz).
pub fn parse_native_updates(pm: PkgManager, text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match pm {
            // tmux/noble-updates 3.4-2 amd64 [upgradable from: 3.4-1]
            PkgManager::Apt => {
                if let Some((name, rest)) = l.split_once('/') {
                    if l.contains("upgradable") {
                        let ver = rest.split_whitespace().nth(1).unwrap_or("");
                        out.insert(name.to_string(), ver.to_string());
                    }
                }
            }
            // firefox.x86_64   133.0-1.fc41   updates
            PkgManager::Dnf => {
                let c: Vec<&str> = l.split_whitespace().collect();
                if c.len() >= 3 && c[0].contains('.') && !l.starts_with("Obsoleting") {
                    let name = c[0].rsplit_once('.').map_or(c[0], |(n, _)| n);
                    out.insert(name.to_string(), c[1].to_string());
                }
            }
            // firefox 132.0-1 -> 133.0-1
            PkgManager::Pacman => {
                let c: Vec<&str> = l.split_whitespace().collect();
                if c.len() >= 4 && c[2] == "->" {
                    out.insert(c[0].to_string(), c[3].to_string());
                }
            }
            // v | Main | firefox | 132 | 133 | x86_64
            PkgManager::Zypper => {
                let c: Vec<&str> = l.split('|').map(str::trim).collect();
                if c.len() >= 5 && c[0] == "v" {
                    out.insert(c[2].to_string(), c[4].to_string());
                }
            }
            // mpv (0.38.0) < 0.39.0
            PkgManager::Brew => {
                let name = l.split_whitespace().next().unwrap_or("");
                let ver = l.rsplit_once(" < ").map_or("", |(_, n)| n.trim());
                if !name.is_empty() {
                    out.insert(name.to_string(), ver.to_string());
                }
            }
            _ => {}
        }
    }
    out
}

/// Pacotes com a versão fixada (`apt-mark showhold`, `brew list --pinned`): um por linha.
pub fn native_pins_query(pm: PkgManager) -> Option<Vec<String>> {
    match pm {
        PkgManager::Apt => Some(v(&["apt-mark", "showhold"])),
        PkgManager::Brew => Some(v(&["brew", "list", "--pinned"])),
        _ => None,
    }
}

/// "123,4 MB" / "1.2 GB" / "800 kB" (flatpak) -> bytes aproximados.
pub fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim().replace('\u{a0}', " ");
    let (num, unit) = s.split_once(' ').unwrap_or((&s, "B"));
    let n: f64 = num.replace(',', ".").parse().ok()?;
    let mult = match unit.trim().to_lowercase().as_str() {
        "b" | "bytes" => 1.0,
        "kb" | "kib" => 1e3,
        "mb" | "mib" => 1e6,
        "gb" | "gib" => 1e9,
        _ => return None,
    };
    Some((n * mult) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_well_formed_and_trusted() {
        let cat = catalog();
        assert!(cat.len() >= 30, "catálogo com {} apps", cat.len());
        let mut ids = std::collections::BTreeSet::new();
        for a in cat {
            assert!(ids.insert(&a.id), "id repetido: {}", a.id);
            assert!(CATEGORIES.contains(&a.category.as_str()), "{}: categoria '{}'", a.id, a.category);
            assert!(a.homepage.starts_with("https://"), "{}: página oficial sem https", a.id);
            assert!(!a.description.is_empty() && !a.name.is_empty());
            let pkgs = [&a.flatpak, &a.apt, &a.dnf, &a.pacman, &a.zypper, &a.brew, &a.cask, &a.winget];
            assert!(pkgs.iter().any(|p| p.is_some()), "{}: sem fonte nenhuma", a.id);
            for p in pkgs.into_iter().flatten() {
                assert!(crate::elevate::valid_package(p), "{}: pacote inválido '{p}'", a.id);
            }
            if let Some(f) = &a.flatpak {
                assert!(f.split('.').count() >= 3, "{}: id de Flatpak estranho '{f}'", a.id);
            }
        }
        for c in CATEGORIES {
            assert!(cat.iter().any(|a| a.category == c && a.recommended), "categoria {c} sem recomendado");
        }
    }

    #[test]
    fn sources_prefer_flathub_and_follow_the_machine() {
        let firefox = catalog().iter().find(|a| a.id == "firefox").unwrap();
        assert_eq!(
            firefox.sources(Some(PkgManager::Dnf), true),
            [(Kind::Flatpak, "org.mozilla.firefox".to_string()), (Kind::Native, "firefox".to_string())]
        );
        // no Ubuntu o firefox do apt é um atalho para o snap: não está no catálogo
        assert_eq!(firefox.sources(Some(PkgManager::Apt), false), []);
        assert_eq!(firefox.sources(Some(PkgManager::Brew), false), [(Kind::Cask, "firefox".to_string())]);
    }

    #[test]
    fn commands() {
        let t = Target { kind: Kind::Flatpak, package: "org.gimp.GIMP", pm: Some(PkgManager::Apt), system: false };
        assert_eq!(t.install(true).unwrap().join(" "), "flatpak install --user -y --noninteractive flathub org.gimp.GIMP");
        assert_eq!(t.pin(true, true).unwrap().join(" "), "flatpak mask --user org.gimp.GIMP");
        let sys = Target { system: true, ..t };
        assert_eq!(sys.remove(true).unwrap().join(" "), "sudo flatpak uninstall --system -y --noninteractive org.gimp.GIMP");
        let n = Target { kind: Kind::Native, package: "gimp", pm: Some(PkgManager::Apt), system: false };
        assert_eq!(n.install(true).unwrap().join(" "), "sudo apt-get install -y gimp");
        assert_eq!(n.install(false).unwrap().join(" "), "apt-get install -y gimp");
        assert_eq!(n.remove(true).unwrap().join(" "), "sudo apt-get remove -y gimp");
        assert_eq!(n.update(true).unwrap().join(" "), "sudo apt-get install --only-upgrade -y gimp");
        assert_eq!(n.pin(true, true).unwrap().join(" "), "sudo apt-mark hold gimp");
        let p = Target { pm: Some(PkgManager::Pacman), ..n };
        assert_eq!(p.remove(true).unwrap().join(" "), "sudo pacman -R --noconfirm gimp");
        assert!(p.pin(true, true).is_none());
        let b = Target { kind: Kind::Cask, package: "gimp", pm: Some(PkgManager::Brew), system: false };
        assert_eq!(b.install(true).unwrap().join(" "), "brew install --cask gimp");
        assert_eq!(flatpak_update_all(false, true).join(" "), "flatpak update --user -y --noninteractive");
    }

    #[test]
    fn reads_flatpak_output() {
        let list = "org.gimp.GIMP\tGNU Image Manipulation Program\t3.0.2\t412,3 MB\tflathub\tuser\n\
                    com.spotify.Client\tSpotify\t1.2.50\t1,1 GB\tflathub\tsystem\n";
        let l = parse_flatpak_list(list);
        assert_eq!(l.len(), 2);
        assert_eq!((l[1].id.as_str(), l[1].installation.as_str()), ("com.spotify.Client", "system"));
        assert_eq!(parse_size(&l[0].size), Some(412_300_000));
        assert_eq!(parse_size("800 kB"), Some(800_000));
        let up = parse_flatpak_updates("org.gimp.GIMP\t3.0.4\n");
        assert_eq!(up.get("org.gimp.GIMP").map(String::as_str), Some("3.0.4"));
        let r = parse_flatpak_remotes("flathub\thttps://dl.flathub.org/repo/\tuser\nfedora\toci+https://registry.fedoraproject.org\tsystem,oci\n");
        assert_eq!(r[0], ("flathub".into(), "https://dl.flathub.org/repo/".into(), "user".into()));
        assert_eq!(r[1].2, "system");
        let s = parse_flatpak_search("org.inkscape.Inkscape\tInkscape\tVector Graphics Editor\t1.4\tflathub\n");
        assert_eq!(s[0].name, "Inkscape");
        assert_eq!(parse_flatpak_masks("org.gimp.GIMP\n"), ["org.gimp.GIMP"]);
    }

    #[test]
    fn permissions_in_plain_words() {
        let info = "[Context]\nshared=network;ipc;\nsockets=x11;wayland;pulseaudio;\ndevices=dri;\nfilesystems=xdg-download;xdg-pictures:ro;\n\n[Session Bus Policy]\norg.freedesktop.Notifications=talk\n";
        assert_eq!(
            summarize_permissions(info),
            ["Pastas: Downloads, Imagens (só leitura)", "Internet", "Placa de vídeo (aceleração)", "Áudio (tocar e gravar)", "Janela na tela"]
        );
        assert_eq!(summarize_permissions("[Context]\nfilesystems=host;\ndevices=all;\n")[..2], ["Todos os arquivos do computador".to_string(), "Todos os dispositivos (câmera, controles, USB)".to_string()]);
        assert_eq!(summarize_permissions(""), ["Nenhuma permissão especial: fica totalmente isolado"]);
    }

    #[test]
    fn reads_native_output() {
        let dpkg = "gimp\t2.10.36-3\t20480\tinstalled\nvlc\t3.0.20\t100\tnot-installed\n";
        let q = parse_native_query(PkgManager::Apt, dpkg);
        assert_eq!(q.len(), 1);
        assert_eq!(q["gimp"], NativePkg { version: "2.10.36-3".into(), size_kib: Some(20480) });
        let rpm = "gimp\t2.10.38-1.fc41\t2097152\tinstalled\npackage vlc is not installed\n";
        assert_eq!(parse_native_query(PkgManager::Dnf, rpm)["gimp"].size_kib, Some(2048));
        assert_eq!(parse_native_query(PkgManager::Pacman, "gimp 2.10.38-2\nerror: package 'vlc' was not found\n").len(), 1);
        assert_eq!(native_query(PkgManager::Apt, &["gimp".into()], false).unwrap().last().unwrap(), "gimp");

        let apt = "Listing... Done\ngimp/noble-updates 2.10.38-1 amd64 [upgradable from: 2.10.36-3]\n";
        assert_eq!(parse_native_updates(PkgManager::Apt, apt)["gimp"], "2.10.38-1");
        let dnf = "gimp.x86_64   2:2.10.38-2.fc41   updates\n";
        assert_eq!(parse_native_updates(PkgManager::Dnf, dnf)["gimp"], "2:2.10.38-2.fc41");
        assert_eq!(parse_native_updates(PkgManager::Pacman, "gimp 2.10.36-1 -> 2.10.38-2\n")["gimp"], "2.10.38-2");
        assert_eq!(parse_native_updates(PkgManager::Brew, "mpv (0.38.0) < 0.39.0\n")["mpv"], "0.39.0");
        assert_eq!(parse_native_updates(PkgManager::Zypper, "S | Repository | Name | Current | Available | Arch\nv | Main | gimp | 2.10.36 | 2.10.38 | x86_64\n")["gimp"], "2.10.38");
    }
}
