//! Central de apps: o que está instalado (Flatpak e o gerenciador da distro), o que tem
//! atualização, e instalar/remover/atualizar/fixar um app por vez. A parte pura
//! (catálogo, comandos e leitura da saída) fica em `hiraku_core::apps`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use hiraku_core::apps::{self as core, CatalogApp, Kind, Target};
use hiraku_core::elevate;
use hiraku_core::env::{PkgManager, Privilege};
use serde::{Deserialize, Serialize};

use crate::services::Services;

#[derive(Debug, Clone, Serialize)]
pub struct SourceInfo {
    pub kind: Kind,
    pub package: String,
    /// "Flathub", "Distro (apt)", "Homebrew"...
    pub label: String,
    /// Por que dá para confiar (uma frase).
    pub trust: String,
    pub needs_root: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstalledInfo {
    pub kind: Kind,
    pub package: String,
    pub label: String,
    pub version: String,
    /// Bytes (aproximado), quando a ferramenta diz.
    pub size: Option<u64>,
    /// Flatpak instalado para todos os usuários.
    pub system: bool,
    /// Versão nova disponível ("" quando a ferramenta não diz qual).
    pub update: Option<String>,
    pub pinned: bool,
    /// Dá para fixar a versão por esta fonte.
    pub can_pin: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppRow {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub homepage: String,
    pub recommended: bool,
    pub sources: Vec<SourceInfo>,
    pub installed: Vec<InstalledInfo>,
    /// Instalado por mais de uma fonte (ex.: Flatpak e pacote da distro).
    pub duplicate: bool,
}

/// Um Flatpak instalado que não está no catálogo.
#[derive(Debug, Clone, Serialize)]
pub struct OtherApp {
    pub id: String,
    pub name: String,
    pub installed: InstalledInfo,
}

#[derive(Debug, Clone, Serialize)]
pub struct Remote {
    pub name: String,
    pub url: String,
    pub installation: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppsOverview {
    pub apps: Vec<AppRow>,
    pub others: Vec<OtherApp>,
    pub categories: Vec<String>,
    /// O comando `flatpak` existe.
    pub flatpak: bool,
    /// O Flathub está configurado (usuário ou sistema).
    pub flathub: bool,
    /// Gerenciador da distro ("apt", "dnf"...).
    pub pm: Option<String>,
    /// Já roda como root (nada pede senha).
    pub root: bool,
    pub remotes: Vec<Remote>,
    /// Quantos apps (catálogo + outros) têm atualização.
    pub updates: usize,
    /// Sem flatpak numa distro Linux: a ação que o instala (libera o Flathub).
    pub flatpak_setup: Option<AppJob>,
}

/// Uma ação sobre um app: o que a tela manda e o que a CLI monta.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AppJob {
    /// install, remove, update, pin, unpin
    pub action: String,
    pub kind: Kind,
    pub package: String,
    /// Para mostrar ("GIMP").
    pub name: String,
    #[serde(default)]
    pub system: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppDetail {
    /// Permissões em frases (Flatpak).
    pub permissions: Vec<String>,
    /// De onde vieram as permissões ("instalado", "Flathub") ou por que não há.
    pub permissions_note: String,
    /// Do que depende (runtime do Flatpak, pacotes da distro).
    pub dependencies: Vec<String>,
}

/// Roda e devolve o stdout (mesmo com saída != 0: `dpkg-query` reclama dos que faltam).
/// `None` se não deu para rodar ou passou do tempo.
pub(crate) fn capture(argv: &[String], secs: u64) -> Option<String> {
    let (bin, args) = argv.split_first()?;
    let mut child = Command::new(bin)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < Duration::from_secs(secs) => std::thread::sleep(Duration::from_millis(40)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    reader.join().ok()
}

fn s(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|x| x.to_string()).collect()
}

fn has_cmd(name: &str) -> bool {
    hiraku_core::env::command_exists(name)
}

impl Services {
    fn apps_pm(&self) -> Option<PkgManager> {
        self.env.pkg_manager.filter(|p| *p != PkgManager::Scoop)
    }

    /// Tudo o que a página de apps mostra. Lê só o que já está na máquina (as listas
    /// de atualização usam o cache local: nada é baixado aqui).
    pub fn apps_overview(&self) -> AppsOverview {
        let pm = self.apps_pm();
        let flatpak = has_cmd("flatpak");
        let catalog = core::catalog();

        // Flatpak: instalados, atualizações, fixados e repositórios
        let (fl, fl_up, masks, remotes) = if flatpak {
            let list = capture(&s(&["flatpak", "list", "--app", "--columns=application,name,version,size,origin,installation"]), 20)
                .map(|t| core::parse_flatpak_list(&t))
                .unwrap_or_default();
            let mut up = BTreeMap::new();
            for inst in ["--user", "--system"] {
                if let Some(t) = capture(&s(&["flatpak", "remote-ls", inst, "--updates", "--app", "--cached", "--columns=application,version"]), 20) {
                    up.extend(core::parse_flatpak_updates(&t));
                }
            }
            let mut masks = BTreeSet::new();
            for inst in ["--user", "--system"] {
                if let Some(t) = capture(&s(&["flatpak", "mask", inst]), 10) {
                    masks.extend(core::parse_flatpak_masks(&t));
                }
            }
            let remotes = capture(&s(&["flatpak", "remotes", "--columns=name,url,options"]), 10)
                .map(|t| core::parse_flatpak_remotes(&t))
                .unwrap_or_default();
            (list, up, masks, remotes)
        } else {
            Default::default()
        };

        // Distro: versões dos pacotes do catálogo, atualizações e fixados
        let (native, cask, nat_up, nat_pins) = match pm {
            Some(pm) => {
                let pkgs: Vec<String> = catalog.iter().filter_map(|a| a.native(pm).map(str::to_string)).collect();
                let q = |argv: Option<Vec<String>>| argv.and_then(|a| capture(&a, 20)).map(|t| core::parse_native_query(pm, &t)).unwrap_or_default();
                let native = q(core::native_query(pm, &pkgs, false));
                let cask = if pm == PkgManager::Brew {
                    let casks: Vec<String> = catalog.iter().filter_map(|a| a.cask.clone()).collect();
                    q(core::native_query(pm, &casks, true))
                } else {
                    BTreeMap::new()
                };
                let up = core::native_updates_query(pm)
                    .and_then(|a| capture(&a, 30))
                    .map(|t| core::parse_native_updates(pm, &t))
                    .unwrap_or_default();
                let pins: BTreeSet<String> = core::native_pins_query(pm)
                    .and_then(|a| capture(&a, 10))
                    .map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
                    .unwrap_or_default();
                (native, cask, up, pins)
            }
            None => Default::default(),
        };

        let fl_info = |f: &core::FlatpakApp| InstalledInfo {
            kind: Kind::Flatpak,
            package: f.id.clone(),
            label: core::source_label(Kind::Flatpak, pm),
            version: f.version.clone(),
            size: core::parse_size(&f.size),
            system: f.installation == "system",
            update: fl_up.get(&f.id).cloned(),
            pinned: masks.contains(&f.id),
            can_pin: true,
        };

        let mut apps = Vec::new();
        let mut known_flatpaks = BTreeSet::new();
        for a in catalog {
            let sources: Vec<SourceInfo> = a
                .sources(pm, flatpak)
                .into_iter()
                .map(|(kind, package)| {
                    let t = Target { kind, package: &package, pm, system: false };
                    SourceInfo {
                        label: core::source_label(kind, pm),
                        trust: if self.env.privilege == Privilege::Root {
                            core::source_trust(kind, pm).replace(" Pede a senha do sudo.", "")
                        } else {
                            core::source_trust(kind, pm).to_string()
                        },
                        needs_root: t.needs_root() && self.env.privilege != Privilege::Root,
                        kind,
                        package,
                    }
                })
                .collect();
            let mut installed = Vec::new();
            if let Some(id) = &a.flatpak {
                known_flatpaks.insert(id.clone());
                installed.extend(fl.iter().filter(|f| &f.id == id).map(fl_info));
            }
            if let Some(pm) = pm {
                let mut push = |kind: Kind, pkg: &str, table: &BTreeMap<String, core::NativePkg>| {
                    if let Some(n) = table.get(pkg) {
                        installed.push(InstalledInfo {
                            kind,
                            package: pkg.to_string(),
                            label: core::source_label(kind, Some(pm)),
                            version: n.version.clone(),
                            size: n.size_kib.map(|k| k * 1024),
                            system: false,
                            update: nat_up.get(pkg).cloned(),
                            pinned: nat_pins.contains(pkg),
                            can_pin: Target { kind, package: pkg, pm: Some(pm), system: false }.pin(true, false).is_some(),
                        });
                    }
                };
                if let Some(p) = a.native(pm) {
                    push(Kind::Native, p, &native);
                }
                if let Some(c) = &a.cask {
                    push(Kind::Cask, c, &cask);
                }
            }
            if sources.is_empty() && installed.is_empty() {
                continue; // não existe para este sistema
            }
            apps.push(AppRow {
                duplicate: installed.len() > 1,
                id: a.id.clone(),
                name: a.name.clone(),
                category: a.category.clone(),
                description: a.description.clone(),
                homepage: a.homepage.clone(),
                recommended: a.recommended,
                sources,
                installed,
            });
        }
        let others: Vec<OtherApp> = fl
            .iter()
            .filter(|f| !known_flatpaks.contains(&f.id))
            .map(|f| OtherApp { id: f.id.clone(), name: f.name.clone(), installed: fl_info(f) })
            .collect();
        let updates = apps.iter().filter(|a| a.installed.iter().any(|i| i.update.is_some() && !i.pinned)).count()
            + others.iter().filter(|o| o.installed.update.is_some() && !o.installed.pinned).count();
        let categories = core::CATEGORIES.iter().filter(|c| apps.iter().any(|a| &a.category == *c)).map(|c| c.to_string()).collect();
        AppsOverview {
            flathub: remotes.iter().any(|(n, u, _)| n == "flathub" || u.contains("flathub.org")),
            remotes: remotes.into_iter().map(|(name, url, installation)| Remote { name, url, installation }).collect(),
            apps,
            others,
            categories,
            flatpak,
            pm: pm.map(|p| p.as_str().to_string()),
            root: self.env.privilege == Privilege::Root,
            updates,
            flatpak_setup: self.flatpak_setup_job(),
        }
    }

    /// Busca no Flathub (índice local do flatpak, atualizado pelo próprio flatpak).
    pub fn apps_search(&self, query: &str) -> Result<Vec<core::SearchHit>, String> {
        let q = query.trim();
        if q.is_empty() || q.len() > 80 || q.starts_with('-') {
            return Ok(Vec::new());
        }
        if !has_cmd("flatpak") {
            return Err("o flatpak não está instalado: a busca no Flathub precisa dele".to_string());
        }
        let out = capture(&s(&["flatpak", "search", "--columns=application,name,description,version,remotes", q]), 30)
            .ok_or("a busca no Flathub não respondeu")?;
        Ok(core::parse_flatpak_search(&out).into_iter().filter(|h| h.remotes.split(',').any(|r| r.trim() == "flathub")).take(40).collect())
    }

    /// Permissões e dependências de um app.
    pub fn app_detail(&self, kind: Kind, package: &str, system: bool) -> Result<AppDetail, String> {
        if !elevate::valid_package(package) {
            return Err(format!("nome de pacote inválido: {package}"));
        }
        let inst = if system { "--system" } else { "--user" };
        let mut d = AppDetail { permissions: Vec::new(), permissions_note: String::new(), dependencies: Vec::new() };
        match kind {
            Kind::Flatpak => {
                if let Some(info) = capture(&s(&["flatpak", "info", inst, package]), 10).filter(|t| !t.trim().is_empty()) {
                    for l in info.lines() {
                        if let Some(r) = l.trim().strip_prefix("Runtime:") {
                            d.dependencies.push(format!("runtime {}", r.trim()));
                        }
                    }
                    let perms = capture(&s(&["flatpak", "info", inst, "--show-permissions", package]), 10).unwrap_or_default();
                    d.permissions = core::summarize_permissions(&perms);
                    d.permissions_note = "do app instalado".to_string();
                } else if let Some(meta) =
                    capture(&s(&["flatpak", "remote-info", "--show-metadata", "flathub", package]), 20).filter(|t| t.contains("[Context]") || t.contains("[Application]"))
                {
                    d.permissions = core::summarize_permissions(&meta);
                    d.permissions_note = "do Flathub (o que ele vai pedir ao instalar)".to_string();
                    for l in meta.lines() {
                        if let Some(r) = l.trim().strip_prefix("runtime=") {
                            d.dependencies.push(format!("runtime {r}"));
                        }
                    }
                } else {
                    d.permissions_note = "não deu para consultar o Flathub agora (sem internet?); aparecem depois de instalar".to_string();
                }
            }
            Kind::Native if self.apps_pm() == Some(PkgManager::Apt) => {
                if let Some(t) = capture(&s(&["apt-cache", "depends", "--important", package]), 15) {
                    let mut seen = BTreeSet::new();
                    d.dependencies = t
                        .lines()
                        .filter_map(|l| l.trim().strip_prefix("Depends:").map(|x| x.trim().to_string()))
                        .filter(|x| !x.starts_with('<') && seen.insert(x.clone()))
                        .collect();
                }
                d.permissions_note = "pacote da distro: roda com as mesmas permissões que você, sem sandbox".to_string();
            }
            _ => {
                d.permissions_note = "roda com as mesmas permissões que você, sem sandbox".to_string();
            }
        }
        Ok(d)
    }

    /// Confere se a ação pode ser feita: pacote válido e, fora do Flatpak, do catálogo
    /// (só instala da distro o que o catálogo recomenda).
    fn check_job(&self, job: &AppJob) -> Result<(), String> {
        if !elevate::valid_package(&job.package) {
            return Err(format!("nome de pacote inválido: {}", job.package));
        }
        let pm = self.apps_pm();
        let in_catalog = |a: &CatalogApp| match job.kind {
            Kind::Flatpak => a.flatpak.as_deref() == Some(job.package.as_str()),
            Kind::Cask => a.cask.as_deref() == Some(job.package.as_str()),
            Kind::Native => pm.and_then(|p| a.native(p)) == Some(job.package.as_str()),
        };
        // o próprio flatpak, pela distro, para liberar o Flathub
        let flatpak_itself = job.kind == Kind::Native && job.package == "flatpak" && job.action == "install" && pm.is_some_and(|p| p.needs_root());
        if job.kind != Kind::Flatpak && !flatpak_itself && !core::catalog().iter().any(in_catalog) {
            return Err(format!("{} não está no catálogo de apps", job.package));
        }
        if job.kind == Kind::Flatpak && !has_cmd("flatpak") {
            return Err("o flatpak não está instalado".to_string());
        }
        Ok(())
    }

    /// A linha de comando de uma ação (com `sudo` quando precisa e não somos root).
    pub fn app_job_command(&self, job: &AppJob) -> Result<Vec<String>, String> {
        self.check_job(job)?;
        let t = Target { kind: job.kind, package: &job.package, pm: self.apps_pm(), system: job.system };
        let sudo = self.env.privilege != Privilege::Root;
        match job.action.as_str() {
            "install" => t.install(sudo),
            "remove" => t.remove(sudo),
            "update" => t.update(sudo),
            "pin" => t.pin(true, sudo),
            "unpin" => t.pin(false, sudo),
            other => return Err(format!("ação desconhecida: {other}")),
        }
        .ok_or_else(|| format!("«{}» não dá para fazer com {} aqui", job.action, core::source_label(job.kind, self.apps_pm())))
    }

    /// Instalar o flatpak pela distro (quando falta e a distro é Linux), para ter o Flathub.
    pub fn flatpak_setup_job(&self) -> Option<AppJob> {
        let pm = self.apps_pm().filter(|p| p.needs_root())?;
        (!has_cmd("flatpak")).then(|| AppJob {
            action: "install".into(),
            kind: Kind::Native,
            package: "flatpak".into(),
            name: format!("Flatpak (pelo {})", pm.as_str()),
            system: false,
        })
    }

    /// As ações desta lista que pedem a senha do sudo.
    pub fn apps_need_root(&self, jobs: &[AppJob]) -> Vec<String> {
        jobs.iter()
            .filter(|j| self.app_job_command(j).is_ok_and(|a| a.first().map(String::as_str) == Some("sudo")))
            .map(|j| j.name.clone())
            .collect()
    }

    /// Roda uma ação. `interactive`: o sudo pode perguntar a senha no terminal (CLI);
    /// no app a senha já foi dada antes (`sudo -n`, nunca trava esperando).
    pub fn run_app_job(&self, job: &AppJob, interactive: bool) -> Result<String, String> {
        let mut argv = self.app_job_command(job)?;
        let root = argv.first().map(String::as_str) == Some("sudo");
        if root && !interactive {
            argv.insert(1, "-n".to_string());
        }
        if job.action == "install" && job.kind == Kind::Flatpak && !job.system {
            // o Flathub do usuário, se ainda não houver (sem senha)
            let has = capture(&s(&["flatpak", "remotes", "--columns=name"]), 10).is_some_and(|t| t.lines().any(|l| l.trim() == "flathub"));
            if !has {
                self.apps_add_flathub().map_err(|e| {
                    let why = e.trim_start_matches("não deu para adicionar o Flathub: ");
                    format!("{}: o Flathub não está configurado e não deu para adicioná-lo agora (sem internet?). Detalhe: {why}", job.name)
                })?;
            }
        }
        let mut cmd = Command::new(&argv[0]);
        cmd.args(&argv[1..]).env("LC_ALL", "C.UTF-8").stdin(if interactive { Stdio::inherit() } else { Stdio::null() });
        let out = cmd.output().map_err(|e| format!("não consegui rodar {}: {e}", argv[0]))?;
        if root {
            elevate::audit(&argv.join(" "), out.status.success());
        }
        if out.status.success() && job.package == "flatpak" && job.kind == Kind::Native {
            return Ok(match self.apps_add_flathub() {
                Ok(_) => "Flatpak instalado e Flathub adicionado: o catálogo inteiro já aparece".to_string(),
                Err(e) => format!("Flatpak instalado, mas o Flathub não entrou agora ({e}). Tente em Repositórios › Adicionar o Flathub"),
            });
        }
        if out.status.success() {
            let verb = match job.action.as_str() {
                "install" => "instalado",
                "remove" => "removido",
                "update" => "atualizado",
                "pin" => "com a versão fixada",
                _ => "solto para atualizar",
            };
            Ok(format!("{} {verb} ({})", job.name, core::source_label(job.kind, self.apps_pm())))
        } else {
            let err = String::from_utf8_lossy(&out.stderr);
            let last: Vec<&str> = err.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            let tail = last.iter().rev().take(3).rev().copied().collect::<Vec<_>>().join(" · ");
            if root && !interactive && (err.contains("password is required") || err.contains("a terminal is required")) {
                return Err(format!("{}: precisa da senha do sudo", job.name));
            }
            Err(format!("{}: `{}` falhou{}", job.name, argv.join(" "), if tail.is_empty() { String::new() } else { format!(": {tail}") }))
        }
    }

    /// As atualizações de tudo o que tem versão nova (e não está fixado).
    pub fn apps_update_jobs(&self, ov: &AppsOverview) -> Vec<AppJob> {
        let job = |name: &str, i: &InstalledInfo| AppJob { action: "update".into(), kind: i.kind, package: i.package.clone(), name: name.to_string(), system: i.system };
        let mut jobs: Vec<AppJob> = ov
            .apps
            .iter()
            .flat_map(|a| a.installed.iter().filter(|i| i.update.is_some() && !i.pinned).map(move |i| job(&a.name, i)))
            .collect();
        jobs.extend(ov.others.iter().filter(|o| o.installed.update.is_some() && !o.installed.pinned).map(|o| job(&o.name, &o.installed)));
        jobs
    }

    /// Adiciona o Flathub para o usuário.
    pub fn apps_add_flathub(&self) -> Result<String, String> {
        if !has_cmd("flatpak") {
            return Err("instale o flatpak primeiro (pelo gerenciador da distro)".to_string());
        }
        let argv = core::flathub_add();
        let out = Command::new(&argv[0]).args(&argv[1..]).output().map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok("Flathub adicionado: os apps dele já aparecem para instalar".to_string())
        } else {
            Err(format!("não deu para adicionar o Flathub: {}", String::from_utf8_lossy(&out.stderr).trim()))
        }
    }

    /// Confere e conserta os Flatpaks do usuário (arquivos faltando ou corrompidos).
    pub fn apps_repair(&self) -> Result<String, String> {
        if !has_cmd("flatpak") {
            return Err("o flatpak não está instalado".to_string());
        }
        let out = Command::new("flatpak").args(["repair", "--user"]).output().map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok("Flatpaks conferidos: tudo íntegro (o que faltava foi baixado de novo)".to_string())
        } else {
            Err(format!("o reparo falhou: {}", String::from_utf8_lossy(&out.stderr).trim()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hiraku_core::env::{Arch, Environment, Os};

    fn services(pm: Option<PkgManager>, privilege: Privilege) -> (tempfile::TempDir, Services) {
        let tmp = tempfile::tempdir().unwrap();
        let s = Services {
            env: Environment { os: Os::Linux, arch: Some(Arch::X86_64), distro: None, pkg_manager: pm, privilege, use_root: false, home: Some(tmp.path().to_path_buf()) },
            state_dir: tmp.path().join("state"),
            settings_file: tmp.path().join("cfg/settings.toml"),
            manifests: Vec::new(),
            registry_version: 0,
            registry_source: "local".to_string(),
            registry_override: None,
            extensions: Vec::new(),
            origin: "app".to_string(),
        };
        (tmp, s)
    }

    fn job(action: &str, kind: Kind, package: &str) -> AppJob {
        AppJob { action: action.into(), kind, package: package.into(), name: package.into(), system: false }
    }

    #[test]
    fn jobs_are_checked_against_the_catalog() {
        let (_t, s) = services(Some(PkgManager::Apt), Privilege::Sudo);
        assert_eq!(s.app_job_command(&job("install", Kind::Native, "gimp")).unwrap().join(" "), "sudo apt-get install -y gimp");
        // fora do catálogo, pela distro: não
        assert!(s.app_job_command(&job("install", Kind::Native, "netcat")).unwrap_err().contains("catálogo"));
        // nome que viraria opção ou caminho: não
        assert!(s.app_job_command(&job("remove", Kind::Native, "-y")).is_err());
        assert!(s.app_job_command(&job("explode", Kind::Native, "gimp")).is_err());
        // o próprio flatpak pode ser instalado pela distro (e só instalado)
        assert_eq!(s.app_job_command(&job("install", Kind::Native, "flatpak")).unwrap().join(" "), "sudo apt-get install -y flatpak");
        assert!(s.app_job_command(&job("remove", Kind::Native, "flatpak")).is_err());
        assert!(s.app_job_command(&job("pin", Kind::Native, "gimp")).unwrap().join(" ").ends_with("apt-mark hold gimp"));
        assert_eq!(s.apps_need_root(&[job("install", Kind::Native, "gimp"), job("install", Kind::Native, "nada")]), ["gimp"]);
        let (_t, r) = services(Some(PkgManager::Apt), Privilege::Root);
        assert_eq!(r.app_job_command(&job("install", Kind::Native, "gimp")).unwrap()[0], "apt-get");
        let (_t, p) = services(Some(PkgManager::Pacman), Privilege::Sudo);
        assert!(p.app_job_command(&job("pin", Kind::Native, "gimp")).unwrap_err().contains("não dá"));
    }

    #[test]
    fn overview_lists_the_catalog_for_this_machine() {
        let (_t, s) = services(Some(PkgManager::Dnf), Privilege::Sudo);
        let ov = s.apps_overview();
        // sem flatpak aqui (ou com): o GIMP está na distro e no Flathub
        let gimp = ov.apps.iter().find(|a| a.id == "gimp").unwrap();
        assert!(gimp.sources.iter().any(|x| x.kind == Kind::Native && x.package == "gimp" && x.needs_root));
        // apps só do Flathub somem quando não há flatpak
        if !ov.flatpak {
            assert!(!ov.apps.iter().any(|a| a.id == "flatseal"));
        }
        assert!(ov.categories.iter().all(|c| core::CATEGORIES.contains(&c.as_str())));
    }
}
