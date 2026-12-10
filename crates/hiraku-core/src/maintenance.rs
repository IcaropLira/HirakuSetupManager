//! Manutenção: tamanhos de pastas, arquivos grandes, lixeira (padrão freedesktop, com
//! volta), links quebrados e a leitura da saída de `journalctl`/`dpkg`. Nada aqui apaga
//! sozinho: quem decide e registra no Histórico é o `hiraku-hub`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// Tamanho (bytes) e número de arquivos de uma pasta, sem seguir links. Para em
/// `max_entries` ou no prazo (pasta gigante): aí `complete` vem falso.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct DirSize {
    pub bytes: u64,
    pub files: u64,
    pub complete: bool,
}

pub fn dir_size(path: &Path, max_entries: u64, deadline: Duration) -> DirSize {
    let start = Instant::now();
    let mut out = DirSize { complete: true, ..Default::default() };
    let mut stack = vec![path.to_path_buf()];
    let mut seen = 0u64;
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > max_entries || start.elapsed() > deadline {
                out.complete = false;
                return out;
            }
            let Ok(md) = e.path().symlink_metadata() else { continue };
            if md.is_dir() {
                stack.push(e.path());
            } else if md.is_file() {
                out.bytes += md.len();
                out.files += 1;
            }
        }
    }
    out
}

/// As subpastas (e arquivos soltos, juntos como "(arquivos soltos)") de uma pasta, da
/// maior para a menor.
pub fn children_sizes(path: &Path, deadline: Duration) -> Vec<(String, DirSize)> {
    let Ok(rd) = std::fs::read_dir(path) else { return Vec::new() };
    let mut loose = DirSize { complete: true, ..Default::default() };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let Ok(md) = e.path().symlink_metadata() else { continue };
        if md.is_dir() {
            out.push((e.file_name().to_string_lossy().to_string(), dir_size(&e.path(), 200_000, deadline)));
        } else if md.is_file() {
            loose.bytes += md.len();
            loose.files += 1;
        }
    }
    if loose.files > 0 {
        out.push(("(arquivos soltos)".to_string(), loose));
    }
    out.sort_by_key(|(_, s)| std::cmp::Reverse(s.bytes));
    out
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BigFile {
    pub path: String,
    pub size: u64,
    /// Dias desde a última modificação.
    pub days: u64,
    /// Fica numa pasta escondida (de um programa, não sua).
    pub hidden: bool,
}

/// Arquivos de `min` bytes para cima sob `root`, os maiores primeiro. Pula as pastas em
/// `skip` (relativas a `root`) e não segue links.
pub fn big_files(root: &Path, min: u64, skip: &[&str], limit: usize, deadline: Duration) -> (Vec<BigFile>, bool) {
    let start = Instant::now();
    let now = SystemTime::now();
    let skip: Vec<PathBuf> = skip.iter().map(|s| root.join(s)).collect();
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    let mut complete = true;
    while let Some(d) = stack.pop() {
        if start.elapsed() > deadline {
            complete = false;
            break;
        }
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(md) = p.symlink_metadata() else { continue };
            if md.is_dir() {
                if !skip.iter().any(|s| &p == s) {
                    stack.push(p);
                }
            } else if md.is_file() && md.len() >= min {
                let rel = p.strip_prefix(root).unwrap_or(&p);
                let hidden = rel.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
                let days = md.modified().ok().and_then(|m| now.duration_since(m).ok()).map_or(0, |d| d.as_secs() / 86400);
                out.push(BigFile { path: p.to_string_lossy().to_string(), size: md.len(), days, hidden });
            }
        }
    }
    out.sort_by_key(|f| std::cmp::Reverse(f.size));
    out.truncate(limit);
    (out, complete)
}

// ------------------------------------------------------------------ lixeira (freedesktop)

pub fn trash_dir(home: &Path) -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".local/share")).join("Trash")
}

/// "2026-12-10T09:41:07" (hora local não importa aqui: UTC, como o gio faz sem fuso).
fn iso_date(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rem) = (secs / 86400, secs % 86400);
    // dias desde 1970-01-01 -> data civil (Howard Hinnant)
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn uri_escape(path: &Path) -> String {
    let mut out = String::new();
    for b in path.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Move um arquivo para a lixeira (com o `.trashinfo`, então o gerenciador de arquivos
/// sabe restaurar). Devolve o nome dele dentro da lixeira.
pub fn trash(home: &Path, path: &Path) -> Result<String, String> {
    let t = trash_dir(home);
    let (files, info) = (t.join("files"), t.join("info"));
    std::fs::create_dir_all(&files).and_then(|_| std::fs::create_dir_all(&info)).map_err(|e| format!("não consegui criar a lixeira: {e}"))?;
    let base = path.file_name().ok_or("caminho sem nome")?.to_string_lossy().to_string();
    let mut name = base.clone();
    let mut n = 1;
    while files.join(&name).exists() || info.join(format!("{name}.trashinfo")).exists() {
        n += 1;
        name = match base.rsplit_once('.') {
            Some((a, b)) if !a.is_empty() => format!("{a}.{n}.{b}"),
            _ => format!("{base}.{n}"),
        };
    }
    let abs = if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().map_err(|e| e.to_string())?.join(path) };
    let info_text = format!("[Trash Info]\nPath={}\nDeletionDate={}\n", uri_escape(&abs), iso_date(SystemTime::now()));
    std::fs::write(info.join(format!("{name}.trashinfo")), info_text).map_err(|e| format!("não consegui gravar na lixeira: {e}"))?;
    if let Err(e) = std::fs::rename(&abs, files.join(&name)) {
        let _ = std::fs::remove_file(info.join(format!("{name}.trashinfo")));
        return Err(if e.raw_os_error() == Some(18) {
            format!("{} está em outra partição: apague pelo gerenciador de arquivos", abs.display())
        } else {
            format!("não consegui mover {}: {e}", abs.display())
        });
    }
    Ok(name)
}

/// Tira da lixeira de volta para `original` (não sobrescreve nada que esteja lá).
pub fn untrash(home: &Path, name: &str, original: &Path) -> Result<(), String> {
    if name.contains('/') || name.starts_with('.') && name.len() < 3 {
        return Err("nome inválido".into());
    }
    let t = trash_dir(home);
    if original.exists() {
        return Err(format!("já existe um arquivo em {}: não sobrescrevo", original.display()));
    }
    if let Some(parent) = original.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::rename(t.join("files").join(name), original).map_err(|e| format!("não consegui tirar da lixeira: {e}"))?;
    let _ = std::fs::remove_file(t.join("info").join(format!("{name}.trashinfo")));
    Ok(())
}

// ------------------------------------------------------------------ outros

/// Links quebrados (apontam para o que não existe) numa pasta: (link, destino).
pub fn broken_symlinks(dir: &Path) -> Vec<(PathBuf, PathBuf)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<(PathBuf, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let target = std::fs::read_link(&p).ok()?;
            (!p.exists()).then_some((p, target))
        })
        .collect();
    v.sort();
    v
}

/// "Archived and active journals take up 1.2G in the file system." -> bytes
pub fn parse_journal_usage(text: &str) -> Option<u64> {
    let t = text.split("take up ").nth(1)?.split_whitespace().next()?;
    let (num, unit) = t.split_at(t.find(|c: char| c.is_alphabetic()).unwrap_or(t.len()));
    let n: f64 = num.parse().ok()?;
    let mult = match unit {
        "" | "B" => 1.0,
        "K" => 1024.0,
        "M" => 1024.0 * 1024.0,
        "G" => 1024.0 * 1024.0 * 1024.0,
        "T" => 1024f64.powi(4),
        _ => return None,
    };
    Some((n * mult) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_big_files() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        std::fs::create_dir_all(r.join("a/b")).unwrap();
        std::fs::create_dir_all(r.join(".cache/x")).unwrap();
        std::fs::create_dir_all(r.join(".steam")).unwrap();
        std::fs::write(r.join("a/b/grande.iso"), vec![0u8; 5000]).unwrap();
        std::fs::write(r.join("a/pequeno.txt"), vec![0u8; 10]).unwrap();
        std::fs::write(r.join(".cache/x/c.bin"), vec![0u8; 9000]).unwrap();
        std::fs::write(r.join(".steam/jogo.pak"), vec![0u8; 7000]).unwrap();
        let s = dir_size(r, 1000, Duration::from_secs(5));
        assert_eq!((s.bytes, s.files, s.complete), (21010, 4, true));
        assert!(!dir_size(r, 2, Duration::from_secs(5)).complete);
        let kids = children_sizes(r, Duration::from_secs(5));
        assert_eq!(kids[0].0, ".cache");
        let (big, done) = big_files(r, 1000, &[".cache"], 10, Duration::from_secs(5));
        assert!(done);
        assert_eq!(big.iter().map(|f| f.size).collect::<Vec<_>>(), [7000, 5000]);
        assert!(big[0].hidden && !big[1].hidden);
    }

    #[test]
    fn trash_and_back() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let f = home.join("Vídeos/filme 1.mkv");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "x").unwrap();
        let n = trash(home, &f).unwrap();
        assert_eq!(n, "filme 1.mkv");
        assert!(!f.exists());
        let info = std::fs::read_to_string(trash_dir(home).join("info/filme 1.mkv.trashinfo")).unwrap();
        assert!(info.starts_with("[Trash Info]\nPath=") && info.contains("filme%201.mkv") && info.contains("V%C3%ADdeos"), "{info}");
        assert!(info.contains("DeletionDate=20"));
        // outro com o mesmo nome não sobrescreve
        std::fs::write(&f, "y").unwrap();
        assert_eq!(trash(home, &f).unwrap(), "filme 1.2.mkv");
        untrash(home, &n, &f).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "x");
        assert!(untrash(home, "filme 1.2.mkv", &f).unwrap_err().contains("não sobrescrevo"));
    }

    #[test]
    fn dates_symlinks_and_journal() {
        assert_eq!(iso_date(UNIX_EPOCH + Duration::from_secs(1_765_359_667)), "2025-12-10T09:41:07");
        assert_eq!(iso_date(UNIX_EPOCH), "1970-01-01T00:00:00");
        let tmp = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(tmp.path().join("sumiu"), tmp.path().join("quebrado")).unwrap();
            std::fs::write(tmp.path().join("existe"), "").unwrap();
            std::os::unix::fs::symlink(tmp.path().join("existe"), tmp.path().join("bom")).unwrap();
            let b = broken_symlinks(tmp.path());
            assert_eq!(b.len(), 1);
            assert!(b[0].0.ends_with("quebrado"));
        }
        assert_eq!(parse_journal_usage("Archived and active journals take up 1.5G in the file system."), Some(1_610_612_736));
        assert_eq!(parse_journal_usage("Archived and active journals take up 384.0M in the file system."), Some(402_653_184));
        assert_eq!(parse_journal_usage("nada"), None);
    }
}
