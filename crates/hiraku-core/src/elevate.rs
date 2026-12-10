//! Obtenção de privilégio de root. Cada frontend implementa a sua estratégia.
//!
//! `SudoElevator` roda `sudo -v` com o terminal herdado: a TUI precisa ser
//! suspensa (sair do modo raw) ANTES de chamar `ensure_root`, e retomada depois.
//! O app nunca vê a senha; só reaproveita a credencial em cache do sudo.

use std::process::Command;

use crate::error::{Error, Result};

pub trait Elevator {
    fn ensure_root(&mut self) -> Result<()>;
    /// `argv` (sem "sudo") já roda sem senha? Ex.: regra do "lembrar o sudo".
    fn allows_without_password(&mut self, _argv: &[String]) -> bool {
        false
    }
}

/// Para quando já se é root, ou no modo --user.
pub struct NoElevation;

impl Elevator for NoElevation {
    fn ensure_root(&mut self) -> Result<()> {
        Ok(())
    }
}

pub struct SudoElevator;

impl Elevator for SudoElevator {
    fn ensure_root(&mut self) -> Result<()> {
        let status = Command::new("sudo")
            .arg("-v")
            .status()
            .map_err(|e| Error::Elevation(format!("não consegui executar sudo: {e}")))?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::Elevation(format!("`sudo -v` terminou com {status}")))
        }
    }
    fn allows_without_password(&mut self, argv: &[String]) -> bool {
        sudo_allows(argv)
    }
}

/// Para execuções agendadas: só funciona com sudo sem senha (ou credencial em cache).
/// Nunca bloqueia esperando senha.
pub struct NonInteractiveSudo;

impl Elevator for NonInteractiveSudo {
    fn ensure_root(&mut self) -> Result<()> {
        let status = Command::new("sudo")
            .args(["-n", "true"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|e| Error::Elevation(format!("não consegui executar sudo: {e}")))?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::Elevation(
                "precisa de root e o sudo exige senha (modo não interativo)".to_string(),
            ))
        }
    }
    fn allows_without_password(&mut self, argv: &[String]) -> bool {
        sudo_allows(argv)
    }
}

// ------------------------------------------------------------------ lembrar o sudo
//
// "Lembrar o sudo" = uma regra em /etc/sudoers.d que deixa o usuário instalar sem
// senha SÓ os pacotes que os módulos do registry usam, um comando exato por pacote
// (ex.: `/usr/bin/apt-get install -y tmux`). Sem curinga: um `.deb`/`.rpm` local ou
// qualquer outro pacote continua pedindo senha. Nenhuma senha é guardada: quem
// passa a não pedir é o próprio sudo.
//
// Até a v0.1.13 a regra era `install -y *` (qualquer argumento). `SudoRuleStatus::wide`
// detecta esse caso para o app oferecer trocar pela regra restrita.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::env::PkgManager;
use crate::manifest::{Manifest, Method};
use crate::pkg::pkg_command;

/// Pacote que não existe: só uma regra com curinga deixa instalá-lo sem senha.
const PROBE: &str = "hiraku-probe-curinga";

/// Arquivo da regra. O sudo ignora nomes com '.', então o '.' do usuário vira '_'.
pub fn sudoers_file(user: &str) -> PathBuf {
    Path::new("/etc/sudoers.d").join(format!("hiraku-{}", user.replace('.', "_")))
}

/// Nome de usuário seguro para entrar numa linha do sudoers.
pub fn valid_user(user: &str) -> bool {
    let mut chars = user.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c == '_')
        && user.len() <= 32
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.'))
}

/// Nome de pacote que entra na regra sem escape nenhum: letras, dígitos e `.+-_`,
/// começando por letra ou dígito (nunca uma opção `-x` nem um caminho `/x` ou `./x`).
pub fn valid_package(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphanumeric())
        && name.len() <= 100
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | '_'))
}

/// Usuário atual (`id -un`), ou vazio se não der para saber.
pub fn current_user() -> String {
    Command::new("id")
        .arg("-un")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Pacotes do gerenciador `pm` que os módulos do registry instalam (ordenados, sem
/// repetição, só nomes válidos). É exatamente o que a regra libera.
pub fn registry_packages<'a>(manifests: impl IntoIterator<Item = &'a Manifest>, pm: PkgManager) -> Vec<String> {
    let mut out: Vec<String> = manifests
        .into_iter()
        .flat_map(|m| m.install.iter())
        .filter_map(|step| match &step.method {
            Method::Pkg { names, .. } => names.get(pm.as_str()).cloned(),
            _ => None,
        })
        .filter(|p| valid_package(p))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Só diretórios do sistema: um `dnf` em ~/.local/bin (gravável pelo usuário) virar
/// root seria uma escalada de privilégio.
const SYSTEM_DIRS: [&str; 4] = ["/usr/bin", "/usr/sbin", "/bin", "/sbin"];

fn system_binary(name: &str) -> Option<PathBuf> {
    SYSTEM_DIRS
        .iter()
        .map(|d| Path::new(d).join(name))
        .find(|p| root_owned_not_writable(p))
}

#[cfg(unix)]
fn root_owned_not_writable(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.uid() == 0 && m.mode() & 0o022 == 0)
}

#[cfg(not(unix))]
fn root_owned_not_writable(_path: &Path) -> bool {
    false
}

/// Texto da regra (puro, para testar): um comando exato por pacote, juntos num
/// `Cmnd_Alias`. `None` se o usuário for inválido ou não sobrar pacote válido.
pub fn render_rule(user: &str, bin: &Path, args: &[String], packages: &[String]) -> Option<String> {
    let bin = bin.to_str().filter(|b| b.starts_with('/') && b.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)))?;
    if !valid_user(user) || args.iter().any(|a| !a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
        return None;
    }
    let mut pkgs: Vec<&str> = packages.iter().map(String::as_str).filter(|p| valid_package(p)).collect();
    pkgs.sort_unstable();
    pkgs.dedup();
    if pkgs.is_empty() {
        return None;
    }
    let alias = format!("HIRAKU_{}", user.to_ascii_uppercase().replace(['.', '-'], "_"));
    let args = args.join(" ");
    let cmds: Vec<String> = pkgs.iter().map(|p| format!("{bin} {args} {p}")).collect();
    Some(format!(
        "# Gerado pelo Hiraku Setup Manager. Deixa {user} instalar SEM SENHA só os pacotes\n\
         # abaixo, os que os módulos do hiraku usam: um comando exato por pacote, sem curinga.\n\
         # Atenção: instalar um pacote roda os scripts de instalação dele como root.\n\
         # Para desfazer: desligue em Configurações > Sistema, rode  hiraku sudo forget\n\
         # ou apague este arquivo:  sudo rm {file}\n\
         Cmnd_Alias {alias} = \\\n    {list}\n\
         {user} ALL=(root) NOPASSWD: {alias}\n",
        file = sudoers_file(user).display(),
        list = cmds.join(", \\\n    "),
    ))
}

/// A regra para `user` com o gerenciador `pm` (que precisa de root) e estes pacotes.
pub fn sudo_rule(user: &str, pm: PkgManager, packages: &[String]) -> Option<String> {
    if !pm.needs_root() {
        return None;
    }
    let mut argv = pkg_command(pm, "", false, false);
    argv.pop(); // o lugar do pacote
    let bin = system_binary(&argv[0])?;
    render_rule(user, &bin, &argv[1..], packages)
}

/// O sudo deixa rodar `argv` (sem o "sudo" na frente) sem pedir senha agora?
/// Vale por regra NOPASSWD que case com o comando ou por ticket em cache.
pub fn sudo_allows(argv: &[String]) -> bool {
    !argv.is_empty() && (rule_allows(&nopasswd_entries(), argv) || ticket_cached())
}

/// Há credencial do sudo em cache (`sudo -n true` passa)? `true` como root é inofensivo.
fn ticket_cached() -> bool {
    Command::new("sudo")
        .args(["-n", "true"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Uma entrada NOPASSWD do sudoers que vale para rodar como root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NopasswdEntry {
    /// Arquivo de onde veio (o sudo 1.9 mostra; o 1.8, não).
    pub source: Option<String>,
    /// `ALL`, `/caminho` (qualquer argumento) ou `/caminho args` (com curingas).
    pub command: String,
}

/// Entradas NOPASSWD do usuário, lidas de `sudo -n -ll`. Não dá para usar
/// `sudo -l <comando>`: com qualquer NOPASSWD no sudoers o sudo deixa listar sem
/// senha e responde "pode" para tudo o que o usuário roda COM senha também.
/// Se a listagem pedir senha, não há NOPASSWD (ou não dá para saber): lista vazia.
pub fn nopasswd_entries() -> Vec<NopasswdEntry> {
    Command::new("sudo")
        .args(["-n", "-ll"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .env("LC_ALL", "C")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| parse_nopasswd(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

/// Lê o formato longo do `sudo -ll`: blocos "Sudoers entry", com RunAsUsers,
/// Options (`!authenticate` = NOPASSWD) e um comando por linha em Commands.
pub fn parse_nopasswd(listing: &str) -> Vec<NopasswdEntry> {
    struct Block {
        source: Option<String>,
        root: bool,
        nopasswd: bool,
        commands: Vec<String>,
    }
    let mut blocks: Vec<Block> = Vec::new();
    let mut in_commands = false;
    for line in listing.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Sudoers entry") {
            let src = rest.trim_start_matches(':').trim();
            blocks.push(Block {
                source: (!src.is_empty()).then(|| src.to_string()),
                root: true, // sem RunAsUsers, o padrão é root
                nopasswd: false,
                commands: Vec::new(),
            });
            in_commands = false;
            continue;
        }
        let Some(b) = blocks.last_mut() else { continue };
        if let Some(users) = t.strip_prefix("RunAsUsers:") {
            b.root = users.split(',').map(str::trim).any(|u| u == "root" || u == "ALL");
            in_commands = false;
        } else if let Some(opts) = t.strip_prefix("Options:") {
            b.nopasswd = opts.split(',').map(str::trim).any(|o| o == "!authenticate");
            in_commands = false;
        } else if t == "Commands:" {
            in_commands = true;
        } else if t.is_empty() {
            in_commands = false;
        } else if in_commands && line.starts_with(char::is_whitespace) && !t.starts_with('!') {
            b.commands.push(t.to_string());
        } else if !line.starts_with(char::is_whitespace) {
            in_commands = false;
        }
    }
    blocks
        .into_iter()
        .filter(|b| b.root && b.nopasswd)
        .flat_map(|b| {
            let source = b.source;
            b.commands.into_iter().map(move |command| NopasswdEntry { source: source.clone(), command })
        })
        .collect()
}

/// Onde o sudo acha `name` (a ordem do secure_path comum).
fn resolve_for_sudo(name: &str) -> Option<PathBuf> {
    if name.starts_with('/') {
        return Some(PathBuf::from(name));
    }
    ["/usr/local/sbin", "/usr/local/bin", "/usr/sbin", "/usr/bin", "/sbin", "/bin"]
        .iter()
        .map(|d| Path::new(d).join(name))
        .find(|p| p.is_file())
}

fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
}

/// Curinga do sudoers nos argumentos: `*` qualquer sequência (inclusive espaços), `?` um caractere.
fn glob(pat: &[u8], s: &[u8]) -> bool {
    match pat.split_first() {
        None => s.is_empty(),
        Some((b'*', rest)) => (0..=s.len()).any(|i| glob(rest, &s[i..])),
        Some((b'?', rest)) => !s.is_empty() && glob(rest, &s[1..]),
        Some((c, rest)) => s.first() == Some(c) && glob(rest, &s[1..]),
    }
}

/// Alguma entrada NOPASSWD deixa rodar `argv` como root sem senha?
pub fn rule_allows(entries: &[NopasswdEntry], argv: &[String]) -> bool {
    let Some((name, args)) = argv.split_first() else { return false };
    let Some(bin) = resolve_for_sudo(name) else { return false };
    let args = args.join(" ");
    entries.iter().any(|e| {
        if e.command == "ALL" {
            return true;
        }
        let (path, pat) = e.command.split_once(char::is_whitespace).unwrap_or((&e.command, ""));
        if !same_file(Path::new(path), &bin) {
            return false;
        }
        let pat = pat.trim();
        // só o caminho = qualquer argumento; "" = nenhum argumento
        pat.is_empty() && !e.command.contains(char::is_whitespace)
            || if pat == "\"\"" { args.is_empty() } else { glob(pat.as_bytes(), args.as_bytes()) }
    })
}

/// Situação do "lembrar o sudo" para os pacotes do registry.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct SudoRuleStatus {
    /// A regra do hiraku existe (algum pacote dela instala sem senha).
    pub on: bool,
    /// A regra do hiraku é a antiga, ampla: qualquer pacote, até um arquivo local.
    pub wide: bool,
    /// Pacotes do registry que instalam sem senha (por qualquer regra) / que pedem senha.
    pub covered: Vec<String>,
    pub missing: Vec<String>,
}

/// Situação da regra do hiraku (`ours` = o arquivo dela) para estes pacotes,
/// a partir das entradas NOPASSWD já lidas.
pub fn status_from(entries: &[NopasswdEntry], pm: PkgManager, packages: &[String], ours: &Path) -> SudoRuleStatus {
    let mut st = SudoRuleStatus::default();
    if !pm.needs_root() {
        return st;
    }
    let ours = ours.display().to_string();
    // Sudo 1.8 não diz o arquivo: aí qualquer entrada que não seja ALL conta como nossa.
    let mine: Vec<NopasswdEntry> = entries
        .iter()
        .filter(|e| e.source.as_deref().map_or(e.command != "ALL", |s| s == ours))
        .cloned()
        .collect();
    let cmd = |p: &str| pkg_command(pm, p, false, false);
    st.wide = rule_allows(&mine, &cmd(PROBE));
    for p in packages {
        if rule_allows(entries, &cmd(p)) {
            st.covered.push(p.clone());
        } else {
            st.missing.push(p.clone());
        }
        if rule_allows(&mine, &cmd(p)) {
            st.on = true;
        }
    }
    st.on |= st.wide;
    st
}

/// `status_from` com as entradas do `sudo -n -ll` deste usuário.
pub fn rule_status(pm: PkgManager, packages: &[String]) -> SudoRuleStatus {
    if !pm.needs_root() {
        return SudoRuleStatus::default();
    }
    status_from(&nopasswd_entries(), pm, packages, &sudoers_file(&current_user()))
}

// ------------------------------------------------------------------ registro de ações com root
//
// Toda ação feita com sudo (install de pacote, gravar/apagar a regra) vira uma linha
// em `<estado>/root.log`: data UTC, resultado e o comando. Só acrescenta; nunca falha.

/// Onde fica o registro: `$XDG_DATA_HOME/hiraku/root.log` (ou ~/.local/share/hiraku)
/// no Linux, ~/Library/Application Support/hiraku no macOS.
pub fn audit_log_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("HIRAKU_ROOT_LOG") {
        return Some(PathBuf::from(p));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let dir = if cfg!(target_os = "macos") {
        home.join("Library/Application Support/hiraku")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map_or_else(|| home.join(".local/share/hiraku"), |p| p.join("hiraku"))
    };
    Some(dir.join("root.log"))
}

/// Acrescenta uma linha ao registro (com rotação simples em 256 KiB).
pub fn audit(what: &str, ok: bool) {
    let Some(path) = audit_log_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::rename(&path, path.with_extension("log.1"));
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let line = format!("{}  {}  {}\n", utc_iso(secs), if ok { "ok   " } else { "falha" }, what.replace('\n', " "));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// As últimas `n` linhas do registro (a mais nova por último).
pub fn audit_tail(n: usize) -> Vec<String> {
    let Some(path) = audit_log_path() else { return Vec::new() };
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].iter().map(|l| l.to_string()).collect()
}

/// `AAAA-MM-DD HH:MM:SSZ` (UTC) a partir de segundos Unix.
pub fn utc_iso(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // dias desde 1970-01-01 -> data civil (algoritmo de Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", rem / 3600, rem / 60 % 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule_for(pm: PkgManager, pkgs: &[&str]) -> Option<String> {
        let mut argv = pkg_command(pm, "", false, false);
        argv.pop();
        let bin = PathBuf::from(format!("/usr/bin/{}", argv[0])); // com "/" também no Windows
        let pkgs: Vec<String> = pkgs.iter().map(|s| s.to_string()).collect();
        render_rule("icaro", &bin, &argv[1..], &pkgs)
    }

    #[test]
    fn names_that_can_enter_the_rule() {
        assert!(valid_user("icaro"));
        assert!(valid_user("joao.silva"));
        assert!(!valid_user("root ALL=(ALL)"));
        assert!(!valid_user("a\nb"));
        assert!(!valid_user(""));
        assert_eq!(sudoers_file("joao.silva"), PathBuf::from("/etc/sudoers.d/hiraku-joao_silva"));

        for ok in ["tmux", "vim-enhanced", "g++", "python3.12", "lib_x"] {
            assert!(valid_package(ok), "{ok}");
        }
        for bad in ["", "-y", "--reinstall", "/tmp/x.deb", "./x.deb", "a b", "a,b", "a*", "a:b", "a\\b", "x\n"] {
            assert!(!valid_package(bad), "{bad:?}");
        }
    }

    /// Cada gerenciador: uma linha exata por pacote, nenhum curinga, nada fora da lista.
    #[test]
    fn rule_lists_each_package_exactly_for_every_manager() {
        let cases = [
            (PkgManager::Dnf, "/usr/bin/dnf install -y tmux"),
            (PkgManager::Apt, "/usr/bin/apt-get install -y tmux"),
            (PkgManager::Pacman, "/usr/bin/pacman -S --needed --noconfirm tmux"),
            (PkgManager::Zypper, "/usr/bin/zypper --non-interactive install tmux"),
        ];
        for (pm, tmux_line) in cases {
            let rule = rule_for(pm, &["tmux", "git", "tmux", "-y", "/tmp/evil.deb", "*"]).unwrap();
            assert!(!rule.contains('*'), "{pm:?}: curinga na regra\n{rule}");
            assert!(!rule.contains("evil"), "{rule}");
            assert!(rule.contains(&format!("    {tmux_line}")), "{pm:?}\n{rule}");
            assert_eq!(rule.matches(" tmux").count(), 1, "pacote repetido\n{rule}");
            assert!(rule.contains(" git,") || rule.contains(" git \\"), "{rule}");
            assert!(rule.lines().last().unwrap() == "icaro ALL=(root) NOPASSWD: HIRAKU_ICARO", "{rule}");
        }
        // sem pacote válido não há regra; gerenciador sem root também não
        assert!(rule_for(PkgManager::Apt, &["-y", "/x.deb"]).is_none());
        assert!(sudo_rule("icaro", PkgManager::Brew, &["tmux".into()]).is_none());
        assert!(render_rule("x y", Path::new("/usr/bin/dnf"), &[], &["tmux".into()]).is_none());
        assert!(render_rule("icaro", Path::new("/home/icaro/bin/dnf x"), &[], &["tmux".into()]).is_none());
        // usuário com ponto/hífen: o alias só tem maiúsculas, dígitos e _
        let r = render_rule("joao.da-silva", Path::new("/usr/bin/dnf"), &["install".into()], &["tmux".into()]).unwrap();
        assert!(r.contains("Cmnd_Alias HIRAKU_JOAO_DA_SILVA = "), "{r}");
    }

    /// Se o visudo existir aqui, a regra de cada gerenciador tem que passar nele.
    #[test]
    fn visudo_accepts_the_rule() {
        let Some(visudo) = SYSTEM_DIRS.iter().map(|d| Path::new(d).join("visudo")).find(|p| p.is_file()) else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        for pm in [PkgManager::Dnf, PkgManager::Apt, PkgManager::Pacman, PkgManager::Zypper] {
            let rule = rule_for(pm, &["git", "gcc", "vim-enhanced", "g++", "python3.12"]).unwrap();
            let f = dir.path().join("hiraku-icaro");
            std::fs::write(&f, &rule).unwrap();
            let out = Command::new(&visudo).args(["-c", "-q", "-f"]).arg(&f).output().unwrap();
            assert!(out.status.success(), "{pm:?}: {}\n{rule}", String::from_utf8_lossy(&out.stderr));
        }
    }

    #[test]
    fn only_root_owned_system_binaries() {
        // um binário do usuário (gravável por ele) nunca entra na regra
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("dnf");
        std::fs::write(&fake, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o777)).unwrap();
        }
        assert!(!root_owned_not_writable(&fake));
        assert!(system_binary("hiraku-nao-existe").is_none());
    }

    #[test]
    fn registry_packages_come_from_the_manifests() {
        let src = r#"
schema = 1
id = "t"
name = "T"
[[install]]
group = "a"
method = "pkg"
names = { apt = "tmux", dnf = "tmux" }
[[install]]
group = "b"
method = "pkg"
names = { apt = "-y", dnf = "vim-enhanced" }
"#;
        let m = Manifest::from_toml_str(src, "t").unwrap();
        assert_eq!(registry_packages([&m], PkgManager::Apt), vec!["tmux"]);
        assert_eq!(registry_packages([&m], PkgManager::Dnf), vec!["tmux", "vim-enhanced"]);
        assert!(registry_packages([&m], PkgManager::Pacman).is_empty());
    }

    const LISTING: &str = "\
Matching Defaults entries for icaro on vm:
    env_reset, secure_path=/usr/sbin\\:/usr/bin

User icaro may run the following commands on vm:

Sudoers entry: /etc/sudoers
    RunAsUsers: ALL
    RunAsGroups: ALL
    Commands:
\tALL

Sudoers entry: /etc/sudoers.d/hiraku-icaro
    RunAsUsers: root
    Options: !authenticate
    Commands:
\t/usr/bin/apt-get install -y git
\t/usr/bin/apt-get install -y tmux

Sudoers entry: /etc/sudoers.d/zz
    RunAsUsers: root
    Options: authenticate
    Commands:
\t/usr/bin/id

Sudoers entry: /etc/sudoers.d/zz
    RunAsUsers: postgres
    Options: !authenticate
    Commands:
\t/usr/bin/psql
";

    fn argv(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    /// Só o que é NOPASSWD e como root; o `ALL` com senha do grupo sudo não conta.
    #[test]
    fn reads_only_nopasswd_root_entries() {
        let e = parse_nopasswd(LISTING);
        assert_eq!(
            e.iter().map(|x| x.command.as_str()).collect::<Vec<_>>(),
            ["/usr/bin/apt-get install -y git", "/usr/bin/apt-get install -y tmux"]
        );
        assert_eq!(e[0].source.as_deref(), Some("/etc/sudoers.d/hiraku-icaro"));
        // formato do sudo 1.8: sem o arquivo
        let old = "User x may run the following commands on h:\n\nSudoers entry:\n    RunAsUsers: root\n    Options: !authenticate\n    Commands:\n\t/usr/bin/dnf install -y tmux\n";
        let e = parse_nopasswd(old);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].source, None);
        assert!(parse_nopasswd("").is_empty());
    }

    #[test]
    fn matching_follows_sudoers_semantics() {
        let Some(apt) = resolve_for_sudo("apt-get").or_else(|| resolve_for_sudo("sh")) else { return };
        let name = apt.file_name().unwrap().to_str().unwrap().to_string();
        let p = apt.display().to_string();
        let entry = |c: &str| vec![NopasswdEntry { source: None, command: c.replace("BIN", &p) }];
        let run = |a: &str| argv(&format!("{name} {a}"));

        let exact = entry("BIN install -y tmux");
        assert!(rule_allows(&exact, &run("install -y tmux")));
        assert!(!rule_allows(&exact, &run("install -y tmux vim")));
        assert!(!rule_allows(&exact, &run("install -y ./evil.deb")));
        assert!(!rule_allows(&exact, &run("remove -y tmux")));
        assert!(!rule_allows(&exact, &argv("bash")));

        let wide = entry("BIN install -y *");
        assert!(rule_allows(&wide, &run("install -y ./evil.deb")));
        assert!(rule_allows(&wide, &run("install -y a b c")));
        assert!(!rule_allows(&wide, &run("remove -y tmux")));

        assert!(rule_allows(&entry("BIN"), &run("remove -y tmux")), "só o caminho = qualquer argumento");
        assert!(!rule_allows(&entry("BIN \"\""), &run("install")));
        assert!(rule_allows(&entry("ALL"), &argv("bash")));
        assert!(!rule_allows(&[], &run("install -y tmux")));
    }

    #[test]
    fn status_tells_our_rule_from_others() {
        let Some(apt) = resolve_for_sudo("apt-get") else { return };
        let p = apt.display().to_string();
        let ours = Path::new("/etc/sudoers.d/hiraku-icaro");
        let mk = |src: Option<&str>, c: &str| NopasswdEntry { source: src.map(String::from), command: c.replace("BIN", &p) };
        let pk = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let pkgs = pk(&["git", "tmux", "vim"]);

        let exact = [mk(Some("/etc/sudoers.d/hiraku-icaro"), "BIN install -y git"), mk(Some("/etc/sudoers.d/hiraku-icaro"), "BIN install -y tmux")];
        let st = status_from(&exact, PkgManager::Apt, &pkgs, ours);
        assert!(st.on && !st.wide);
        assert_eq!(st.covered, pk(&["git", "tmux"]));
        assert_eq!(st.missing, pk(&["vim"]), "pacote novo no registry: a regra está desatualizada");

        let legacy = [mk(Some("/etc/sudoers.d/hiraku-icaro"), "BIN install -y *")];
        let st = status_from(&legacy, PkgManager::Apt, &pkgs, ours);
        assert!(st.on && st.wide && st.missing.is_empty());

        // NOPASSWD: ALL do próprio usuário: instala sem senha, mas não é a nossa regra
        let all = [mk(Some("/etc/sudoers.d/admin"), "ALL")];
        let st = status_from(&all, PkgManager::Apt, &pkgs, ours);
        assert!(!st.on && !st.wide);
        assert_eq!(st.covered, pkgs);

        let none = status_from(&[], PkgManager::Apt, &pkgs, ours);
        assert!(!none.on && none.covered.is_empty() && none.missing == pkgs);
    }

    #[test]
    fn audit_dates_and_log() {
        assert_eq!(utc_iso(0), "1970-01-01 00:00:00Z");
        assert_eq!(utc_iso(951_782_400), "2000-02-29 00:00:00Z");
        assert_eq!(utc_iso(1_796_822_130), "2026-12-09 13:15:30Z");
    }
}
