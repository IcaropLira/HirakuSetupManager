//! `alias vim=nvim` (ou parecido) nos arquivos do shell.
//!
//! Com esse apelido, digitar `vim` abre o Neovim: as opções e os estilos do Vim
//! nunca valem e os do Neovim parecem mudar "os dois". Aqui ficam a busca (para o
//! Verificar integridade e o aviso na página do Vim) e a correção, que só comenta a
//! linha (com backup do arquivo), para dar para voltar atrás.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// Onde o apelido foi encontrado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AliasHit {
    pub file: PathBuf,
    /// Linha (contando de 1).
    pub line: usize,
    pub text: String,
}

const MARK: &str = "# [hiraku] desativado: fazia o vim abrir o Neovim (ou o nvim abrir o Vim). Linha original: ";

/// Arquivos de inicialização de shell onde um apelido costuma morar.
fn candidates(home: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = [
        ".bashrc", ".bash_aliases", ".bash_profile", ".bash_login", ".profile", ".aliases",
        ".zshrc", ".zprofile", ".zshenv", ".zlogin", ".config/fish/config.fish",
        ".config/dotfiles-shell/shellrc.sh",
    ]
    .iter()
    .map(|f| home.join(f))
    .collect();
    for dir in [".bashrc.d", ".zshrc.d", ".config/zsh", ".config/fish/conf.d", ".oh-my-zsh/custom"] {
        if let Ok(entries) = fs::read_dir(home.join(dir)) {
            let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
            files.sort();
            out.extend(files);
        }
    }
    out
}

/// `vim` virando o Neovim, ou `nvim` virando o Vim: o comando de um abre o outro.
fn swaps(name: &str, target: &str) -> bool {
    let first = target
        .trim_matches(|c| c == '\'' || c == '"')
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(|c| c == '\'' || c == '"');
    let base = first.rsplit('/').next().unwrap_or(first);
    match name {
        "vim" => base == "nvim" || target.contains("nvim"),
        "nvim" => base == "vim" || base == "vi" || base.starts_with("vim."),
        _ => false,
    }
}

/// A linha faz `vim` abrir o Neovim (ou `nvim` abrir o Vim)? Alias do bash/zsh,
/// alias/abbr do fish ou função de uma linha.
pub fn is_swap(line: &str) -> bool {
    let t = line.trim();
    if t.starts_with('#') {
        return false;
    }
    let rest = t
        .strip_prefix("alias ")
        .or_else(|| t.strip_prefix("abbr -a "))
        .or_else(|| t.strip_prefix("abbr --add "))
        .or_else(|| t.strip_prefix("abbr "));
    if let Some(rest) = rest {
        let rest = rest.trim_start_matches("-g ").trim_start();
        // bash/zsh: vim=nvim, vim='nvim', nvim="vim -p"; fish: vim nvim, vim 'nvim'
        for name in ["nvim", "vim"] {
            if let Some(after) = rest.strip_prefix(name) {
                if let Some(target) = after.strip_prefix('=').or_else(|| after.strip_prefix(' ')) {
                    return swaps(name, target);
                }
            }
        }
        return false;
    }
    // vim() { nvim "$@"; }  /  function nvim { vim ... }
    let f = t.strip_prefix("function ").unwrap_or(t);
    for name in ["nvim", "vim"] {
        for head in [format!("{name}()"), format!("{name} ()"), format!("{name} {{")] {
            if let Some(body) = f.strip_prefix(head.as_str()) {
                let body = body.trim_start().trim_start_matches('{').trim_start();
                return swaps(name, body);
            }
        }
    }
    false
}

/// Pergunta ao próprio shell: abre o bash/zsh do usuário rastreando a inicialização
/// (`set -x`) e pega a linha que cria o apelido, venha de que arquivo vier (um
/// arquivo incluído por outro, /etc/profile.d...).
pub fn trace(home: &Path) -> Vec<AliasHit> {
    let shell = std::env::var("SHELL").unwrap_or_default();
    let zsh = shell.ends_with("zsh");
    let (prog, args): (&str, Vec<&str>) = if zsh {
        ("zsh", vec!["-f", "-ic", "PS4='+@@%x:%I@@ '; setopt xtrace; for f in /etc/zshrc /etc/zsh/zshrc \"$HOME/.zshrc\"; do [ -f \"$f\" ] && source \"$f\"; done; :"])
    } else {
        ("bash", vec!["--norc", "--noprofile", "-ic", "PS4='+@@${BASH_SOURCE}:${LINENO}@@ '; set -x; [ -f \"$HOME/.bashrc\" ] && . \"$HOME/.bashrc\"; :"])
    };
    let out = std::process::Command::new(prog)
        .args(&args)
        .env("HOME", home)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|child| wait_timeout(child, std::time::Duration::from_secs(6)));
    let Ok(text) = out else { return Vec::new() };
    let mut hits = Vec::new();
    for l in text.lines() {
        let Some(at) = l.find("@@") else { continue };
        let rest = &l[at + 2..];
        let Some(end) = rest.find("@@") else { continue };
        let (loc, cmd) = (&rest[..end], rest[end + 2..].trim());
        // o xtrace mostra `alias vim=nvim` ou `alias 'vim=nvim -p'`
        let unq = cmd.replace('\'', "").replace('"', "");
        let Some(def) = unq.strip_prefix("alias ") else { continue };
        let hit = ["nvim", "vim"].iter().any(|n| def.trim_start().strip_prefix(&format!("{n}=")).is_some_and(|t| swaps(n, t)));
        if !hit {
            continue;
        }
        let Some((file, line)) = loc.rsplit_once(':') else { continue };
        let (Ok(line), false) = (line.parse::<usize>(), file.is_empty()) else { continue };
        let text = fs::read_to_string(file).ok().and_then(|t| t.lines().nth(line.saturating_sub(1)).map(|s| s.trim().to_string())).unwrap_or_else(|| cmd.to_string());
        hits.push(AliasHit { file: PathBuf::from(file), line, text });
    }
    hits
}

fn wait_timeout(mut child: std::process::Child, limit: std::time::Duration) -> std::io::Result<String> {
    use std::io::Read;
    let start = std::time::Instant::now();
    let mut err = child.stderr.take().expect("stderr");
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = err.read_to_end(&mut buf);
        String::from_utf8_lossy(&buf).to_string()
    });
    loop {
        if child.try_wait()?.is_some() {
            break;
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    Ok(reader.join().unwrap_or_default())
}

/// Tudo que achei: nos arquivos de sempre e no rastreio do shell (sem repetir).
pub fn find(home: &Path) -> Vec<AliasHit> {
    let mut all = scan(home);
    for h in trace(home) {
        if !all.iter().any(|a| a.file == h.file && a.line == h.line) {
            all.push(h);
        }
    }
    all
}

pub fn scan(home: &Path) -> Vec<AliasHit> {
    let mut out = Vec::new();
    for file in candidates(home) {
        let Ok(text) = fs::read_to_string(&file) else { continue };
        for (i, line) in text.lines().enumerate() {
            if is_swap(line) {
                out.push(AliasHit { file: file.clone(), line: i + 1, text: line.trim().to_string() });
            }
        }
    }
    out
}

/// Comenta as linhas encontradas (backup `<arquivo>.hiraku-<data>` antes). Devolve o
/// que foi feito, para o log.
pub fn disable(home: &Path) -> Vec<String> {
    let mut done = Vec::new();
    let hits = find(home);
    let mut files: Vec<&PathBuf> = hits.iter().map(|h| &h.file).collect();
    files.sort();
    files.dedup();
    let mut outside = false;
    for file in files {
        // arquivo do sistema (/etc/...): não mexo; vale a trava no fim do rc do usuário
        if !file.starts_with(home) {
            outside = true;
            continue;
        }
        let lines: Vec<usize> = hits.iter().filter(|h| &h.file == file).map(|h| h.line).collect();
        let Ok(text) = fs::read_to_string(file) else { continue };
        let stamp = crate::lockfile::now_secs();
        let backup = PathBuf::from(format!("{}.hiraku-{stamp}", file.display()));
        if let Err(e) = fs::write(&backup, &text) {
            done.push(format!("não consegui fazer backup de {}: {e}", file.display()));
            continue;
        }
        let mut out = String::with_capacity(text.len() + 128);
        for (n, line) in text.split_inclusive('\n').enumerate() {
            let (body, nl) = match line.strip_suffix('\n') {
                Some(b) => (b, "\n"),
                None => (line, ""),
            };
            if is_swap(body) || (lines.contains(&(n + 1)) && !body.trim_start().starts_with('#')) {
                let indent: String = body.chars().take_while(|c| c.is_whitespace()).collect();
                out.push_str(&format!("{indent}{MARK}{}{nl}", body.trim()));
                done.push(format!("{}: desativei `{}` (backup em {})", file.display(), body.trim(), backup.display()));
            } else {
                out.push_str(line);
            }
        }
        crate::history::observe_write(file);
        if let Err(e) = fs::write(file, out) {
            done.push(format!("não consegui gravar {}: {e}", file.display()));
        }
    }
    // Sobrou apelido (arquivo do sistema, ou criado de um jeito que não dá para
    // comentar): uma trava no fim do rc do usuário desfaz o apelido depois de tudo.
    if outside || !trace(home).is_empty() {
        let zsh = std::env::var("SHELL").unwrap_or_default().ends_with("zsh");
        let rc = home.join(if zsh { ".zshrc" } else { ".bashrc" });
        let text = fs::read_to_string(&rc).unwrap_or_default();
        if !text.contains(GUARD) {
            let sep = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
            crate::history::observe_write(&rc);
            match fs::write(&rc, format!("{text}{sep}{GUARD}\n")) {
                Ok(()) => done.push(format!("{}: o apelido vem de um arquivo do sistema; adicionei no fim `unalias vim nvim`", rc.display())),
                Err(e) => done.push(format!("não consegui gravar {}: {e}", rc.display())),
            }
        }
    }
    done
}

const GUARD: &str = "unalias vim nvim 2>/dev/null  # [hiraku] `vim` abre o Vim e `nvim` o Neovim (apelidos trocados desfeitos)";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_the_usual_forms() {
        for yes in [
            "alias vim=nvim",
            "alias vim='nvim'",
            "  alias vim=\"nvim -p\"",
            "alias vim nvim",
            "abbr -a vim nvim",
            "vim() { nvim \"$@\"; }",
            "function vim { nvim \"$@\"; }",
            "alias nvim=vim",
            "alias nvim='vim -p'",
            "nvim() { vim \"$@\"; }",
        ] {
            assert!(is_swap(yes), "{yes}");
        }
        for no in ["# alias vim=nvim", "alias vi=nvim", "alias v=nvim", "alias vimdiff='nvim -d'", "alias vim=vim", "alias nvim=nvim", "alias nvim='nvim --clean'", "alias vim='vim -p'", "export EDITOR=nvim"] {
            assert!(!is_swap(no), "{no}");
        }
    }

    #[test]
    #[cfg(unix)]
    fn trace_finds_aliases_in_sourced_files() {
        if std::process::Command::new("bash").arg("--version").output().is_err() {
            return;
        }
        std::env::set_var("SHELL", "/bin/bash");
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join(".config/x")).unwrap();
        fs::write(home.path().join(".bashrc"), "[ -f ~/.config/x/a.sh ] && . ~/.config/x/a.sh\nalias ll='ls -l'\n").unwrap();
        fs::write(home.path().join(".config/x/a.sh"), "export Z=1\nalias vim='nvim'\n").unwrap();
        let hits = trace(home.path());
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].file.ends_with(".config/x/a.sh"));
        assert_eq!(hits[0].line, 2);
        disable(home.path());
        assert!(trace(home.path()).is_empty());
        assert!(fs::read_to_string(home.path().join(".config/x/a.sh")).unwrap().contains("# [hiraku] desativado"));
    }

    #[test]
    fn disable_comments_the_line_and_keeps_a_backup() {
        let home = tempfile::tempdir().unwrap();
        let rc = home.path().join(".bashrc");
        fs::write(&rc, "export A=1\nalias vim='nvim'\nalias ll='ls -l'\n").unwrap();
        assert_eq!(scan(home.path()).len(), 1);
        let log = disable(home.path());
        assert_eq!(log.len(), 1);
        let text = fs::read_to_string(&rc).unwrap();
        assert!(text.contains("# [hiraku] desativado"));
        assert!(text.contains("alias ll='ls -l'\n"));
        assert!(scan(home.path()).is_empty());
        let backups: Vec<_> = fs::read_dir(home.path()).unwrap().flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".bashrc.hiraku-")).collect();
        assert_eq!(backups.len(), 1);
    }
}
