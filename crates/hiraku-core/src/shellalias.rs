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

const MARK: &str = "# [hiraku] desativado: fazia o `vim` abrir o Neovim. Linha original: ";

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

/// A linha faz `vim` virar `nvim`? (alias do bash/zsh, alias/abbr do fish ou função de uma linha)
pub fn is_vim_to_nvim(line: &str) -> bool {
    let t = line.trim();
    if t.starts_with('#') || !t.contains("nvim") {
        return false;
    }
    let rest = t
        .strip_prefix("alias ")
        .or_else(|| t.strip_prefix("abbr -a "))
        .or_else(|| t.strip_prefix("abbr --add "))
        .or_else(|| t.strip_prefix("abbr "));
    if let Some(rest) = rest {
        let rest = rest.trim_start_matches("-g ").trim_start();
        // bash/zsh: vim=nvim, vim='nvim', vim="nvim -p"; fish: vim nvim, vim 'nvim'
        if let Some(after) = rest.strip_prefix("vim") {
            return after.starts_with('=') || after.starts_with(' ');
        }
        return false;
    }
    // vim() { nvim "$@"; }  /  function vim { nvim ... }
    let f = t.strip_prefix("function ").unwrap_or(t);
    f.starts_with("vim()") || f.starts_with("vim ()") || f.starts_with("vim {")
}

pub fn scan(home: &Path) -> Vec<AliasHit> {
    let mut out = Vec::new();
    for file in candidates(home) {
        let Ok(text) = fs::read_to_string(&file) else { continue };
        for (i, line) in text.lines().enumerate() {
            if is_vim_to_nvim(line) {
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
    let hits = scan(home);
    let mut files: Vec<&PathBuf> = hits.iter().map(|h| &h.file).collect();
    files.dedup();
    for file in files {
        let Ok(text) = fs::read_to_string(file) else { continue };
        let stamp = crate::lockfile::now_secs();
        let backup = PathBuf::from(format!("{}.hiraku-{stamp}", file.display()));
        if let Err(e) = fs::write(&backup, &text) {
            done.push(format!("não consegui fazer backup de {}: {e}", file.display()));
            continue;
        }
        let mut out = String::with_capacity(text.len() + 128);
        for line in text.split_inclusive('\n') {
            let (body, nl) = match line.strip_suffix('\n') {
                Some(b) => (b, "\n"),
                None => (line, ""),
            };
            if is_vim_to_nvim(body) {
                let indent: String = body.chars().take_while(|c| c.is_whitespace()).collect();
                out.push_str(&format!("{indent}{MARK}{}{nl}", body.trim()));
                done.push(format!("{}: desativei `{}` (backup em {})", file.display(), body.trim(), backup.display()));
            } else {
                out.push_str(line);
            }
        }
        if let Err(e) = fs::write(file, out) {
            done.push(format!("não consegui gravar {}: {e}", file.display()));
        }
    }
    done
}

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
        ] {
            assert!(is_vim_to_nvim(yes), "{yes}");
        }
        for no in ["# alias vim=nvim", "alias vi=nvim", "alias v=nvim", "alias vimdiff='nvim -d'", "alias vim=vim", "export EDITOR=nvim"] {
            assert!(!is_vim_to_nvim(no), "{no}");
        }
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
