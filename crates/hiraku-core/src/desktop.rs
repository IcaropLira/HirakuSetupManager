//! Área de trabalho, inicialização e serviços (Linux): a parte pura.
//!
//! - Desktop: qual é (GNOME, KDE), o formato dos valores do `gsettings` (GVariant) e a
//!   saída das ferramentas do Plasma.
//! - Inicialização: os arquivos `.desktop` do XDG autostart (`~/.config/autostart`, que
//!   vale no GNOME, KDE, XFCE, Cinnamon, MATE...). Desligar um app do sistema grava uma
//!   cópia do usuário com `Hidden=true`, como o próprio GNOME faz: nada fora da pasta
//!   pessoal é tocado.
//! - Serviços: a saída do `systemctl` (os do usuário, `--user`, que não pedem root).
//!
//! Rodar os comandos fica com `hiraku-hub`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Desktop {
    Gnome,
    Kde,
    Other,
}

/// Pelo `XDG_CURRENT_DESKTOP` ("ubuntu:GNOME", "KDE", "X-Cinnamon"...). Os derivados do
/// GNOME que usam as mesmas chaves (Ubuntu, Pop, Budgie, Unity) contam como GNOME.
pub fn detect(xdg_current_desktop: &str) -> Desktop {
    let parts: Vec<String> = xdg_current_desktop.split(':').map(|s| s.trim().to_lowercase()).collect();
    if parts.iter().any(|p| p == "kde") {
        Desktop::Kde
    } else if parts.iter().any(|p| matches!(p.as_str(), "gnome" | "gnome-classic" | "gnome-flashback" | "unity" | "pop" | "budgie")) {
        Desktop::Gnome
    } else {
        Desktop::Other
    }
}

// ------------------------------------------------------------------ gsettings

/// Valor como o `gsettings get` mostra -> texto simples ("'Adwaita'" -> "Adwaita",
/// "uint32 24" -> "24").
pub fn gvariant_plain(raw: &str) -> String {
    let t = raw.trim();
    let t = ["uint32 ", "int32 ", "double ", "uint64 ", "int64 "].iter().find_map(|p| t.strip_prefix(p)).unwrap_or(t);
    if t.len() >= 2 && ((t.starts_with('\'') && t.ends_with('\'')) || (t.starts_with('"') && t.ends_with('"'))) {
        let inner = &t[1..t.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut esc = false;
        for c in inner.chars() {
            if esc {
                out.push(c);
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else {
                out.push(c);
            }
        }
        return out;
    }
    t.to_string()
}

/// Texto -> string GVariant entre aspas simples (para `gsettings set`).
pub fn gvariant_string(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// Caminho -> URI `file://` (com os caracteres especiais escapados).
pub fn file_uri(path: &Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// URI `file://` -> caminho (o contrário de `file_uri`).
pub fn uri_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    Some(PathBuf::from(String::from_utf8_lossy(&out).to_string()))
}

// ------------------------------------------------------------------ temas instalados

/// Pastas onde ficam temas e ícones (`themes` ou `icons`), do usuário primeiro.
pub fn theme_dirs(home: &Path, what: &str, data_dirs: &str) -> Vec<PathBuf> {
    let mut v = vec![home.join(format!(".{what}")), home.join(".local/share").join(what)];
    let sys = if data_dirs.trim().is_empty() { "/usr/local/share:/usr/share" } else { data_dirs };
    v.extend(sys.split(':').filter(|d| !d.is_empty()).map(|d| Path::new(d).join(what)));
    v
}

/// Temas que vêm dentro do próprio GTK (não têm pasta).
pub const GTK_BUILTIN: [&str; 3] = ["Adwaita", "Adwaita-dark", "HighContrast"];

/// Os temas de um tipo nessas pastas: "gtk" (tem gtk-3.0 ou gtk-4.0), "icons" (tem
/// index.theme e não é só cursor) ou "cursors" (tem cursors/).
pub fn scan_themes(dirs: &[PathBuf], kind: &str) -> Vec<String> {
    let mut out = std::collections::BTreeSet::new();
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || !p.is_dir() {
                continue;
            }
            let ok = match kind {
                // tema visual (gtk.css); "Emacs" e "Default" só têm atalhos de teclado
                "gtk" => ["gtk-3.0/gtk.css", "gtk-4.0/gtk.css", "gtk-3.0/gtk.gresource"].iter().any(|f| p.join(f).is_file()),
                "cursors" => p.join("cursors").is_dir(),
                _ => {
                    let idx = std::fs::read_to_string(p.join("index.theme")).unwrap_or_default();
                    idx.lines().any(|l| l.trim_start().starts_with("Directories=")) && name != "default" && name != "hicolor"
                }
            };
            if ok {
                out.insert(name);
            }
        }
    }
    out.into_iter().collect()
}

// ------------------------------------------------------------------ Plasma

/// `plasma-apply-colorscheme --list-schemes` / `plasma-apply-cursortheme --list-themes`:
/// (nomes, o atual). Linhas como " * BreezeDark (current color scheme)".
pub fn parse_plasma_list(text: &str) -> (Vec<String>, Option<String>) {
    let mut names = Vec::new();
    let mut current = None;
    for l in text.lines() {
        let Some(rest) = l.trim().strip_prefix("* ") else { continue };
        // cursores: "Breeze [breeze] (current theme)" -> o id entre colchetes
        let (shown, is_current) = match rest.find(" (current") {
            Some(i) => (&rest[..i], true),
            None => (rest, false),
        };
        let id = match (shown.find('['), shown.rfind(']')) {
            (Some(a), Some(b)) if b > a => &shown[a + 1..b],
            _ => shown,
        }
        .trim()
        .to_string();
        if is_current {
            current = Some(id.clone());
        }
        names.push(id);
    }
    (names, current)
}

/// O papel de parede atual do Plasma, em `plasma-org.kde.plasma.desktop-appletsrc`.
pub fn plasma_wallpaper(appletsrc: &str) -> Option<String> {
    let mut in_image = false;
    for l in appletsrc.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            in_image = l.contains("[Wallpaper][org.kde.image][General]");
            continue;
        }
        if in_image {
            if let Some(v) = l.strip_prefix("Image=") {
                return Some(v.strip_prefix("file://").unwrap_or(v).to_string());
            }
        }
    }
    None
}

// ------------------------------------------------------------------ autostart

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DesktopFile {
    pub name: String,
    pub comment: String,
    pub exec: String,
    pub icon: String,
    /// `Hidden=true` (apagado/desligado para o usuário).
    pub hidden: bool,
    /// `X-GNOME-Autostart-enabled` (o GNOME desliga por aqui).
    pub gnome_enabled: Option<bool>,
    pub no_display: bool,
    pub only_show_in: Vec<String>,
    pub not_show_in: Vec<String>,
    /// `Type=Application`
    pub application: bool,
}

/// Lê a seção `[Desktop Entry]` (nome no idioma `lang` quando houver, ex.: "pt_BR").
pub fn parse_desktop_file(text: &str, lang: &str) -> DesktopFile {
    let mut d = DesktopFile::default();
    let mut in_entry = false;
    // "pt_BR.UTF-8" -> "pt_BR" e "pt"
    let lang = lang.split(['.', '@']).next().unwrap_or("");
    let short = lang.split('_').next().unwrap_or("");
    let (mut name_l, mut name_s, mut com_l, mut com_s) = (None, None, None, None);
    for l in text.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            in_entry = l == "[Desktop Entry]";
            continue;
        }
        if !in_entry || l.starts_with('#') {
            continue;
        }
        let Some((k, v)) = l.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim().to_string());
        let list = |v: &str| v.split(';').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
        match k {
            "Name" => d.name = v,
            "Comment" => d.comment = v,
            "Exec" => d.exec = v,
            "Icon" => d.icon = v,
            "Hidden" => d.hidden = v.eq_ignore_ascii_case("true"),
            "NoDisplay" => d.no_display = v.eq_ignore_ascii_case("true"),
            "X-GNOME-Autostart-enabled" => d.gnome_enabled = Some(!v.eq_ignore_ascii_case("false")),
            "OnlyShowIn" => d.only_show_in = list(&v),
            "NotShowIn" => d.not_show_in = list(&v),
            "Type" => d.application = v == "Application",
            _ => {
                if let Some(loc) = k.strip_prefix("Name[").and_then(|x| x.strip_suffix(']')) {
                    if !lang.is_empty() && loc == lang {
                        name_l = Some(v);
                    } else if !short.is_empty() && loc == short {
                        name_s = Some(v);
                    }
                } else if let Some(loc) = k.strip_prefix("Comment[").and_then(|x| x.strip_suffix(']')) {
                    if !lang.is_empty() && loc == lang {
                        com_l = Some(v);
                    } else if !short.is_empty() && loc == short {
                        com_s = Some(v);
                    }
                }
            }
        }
    }
    if let Some(n) = name_l.or(name_s) {
        d.name = n;
    }
    if let Some(c) = com_l.or(com_s) {
        d.comment = c;
    }
    d
}

impl DesktopFile {
    /// Liga no login (sem contar o filtro de desktop).
    pub fn enabled(&self) -> bool {
        !self.hidden && self.gnome_enabled != Some(false)
    }

    /// Vale neste desktop (`OnlyShowIn`/`NotShowIn` contra o `XDG_CURRENT_DESKTOP`).
    pub fn applies(&self, xdg_current_desktop: &str) -> bool {
        let cur: Vec<String> = xdg_current_desktop.split(':').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
        if !self.only_show_in.is_empty() && !self.only_show_in.iter().any(|d| cur.contains(d)) {
            return false;
        }
        !self.not_show_in.iter().any(|d| cur.contains(d))
    }
}

/// O texto do `.desktop` ligado ou desligado no login: mexe só em `Hidden` e em
/// `X-GNOME-Autostart-enabled` da seção `[Desktop Entry]`; o resto fica igual.
pub fn set_autostart_enabled(text: &str, on: bool) -> String {
    let mut out = Vec::new();
    let mut in_entry = false;
    let mut wrote = false;
    let flush = |out: &mut Vec<String>, wrote: &mut bool| {
        if !*wrote {
            out.push(format!("Hidden={}", !on));
            out.push(format!("X-GNOME-Autostart-enabled={on}"));
            *wrote = true;
        }
    };
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            if in_entry {
                // fim da seção: põe as chaves antes da próxima (sem linha vazia no meio)
                while out.last().is_some_and(|x: &String| x.trim().is_empty()) {
                    out.pop();
                }
                flush(&mut out, &mut wrote);
                out.push(String::new());
            }
            in_entry = t == "[Desktop Entry]";
            out.push(l.to_string());
            continue;
        }
        if in_entry {
            let key = t.split_once('=').map(|(k, _)| k.trim());
            if matches!(key, Some("Hidden") | Some("X-GNOME-Autostart-enabled")) {
                continue;
            }
        }
        out.push(l.to_string());
    }
    if in_entry {
        while out.last().is_some_and(|x| x.trim().is_empty()) {
            out.pop();
        }
        flush(&mut out, &mut wrote);
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// Nome de arquivo `.desktop` aceitável (sem barra, sem `..`, sem começar com ponto).
pub fn valid_desktop_id(id: &str) -> bool {
    id.ends_with(".desktop")
        && id.len() <= 200
        && !id.starts_with('.')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+' | '@'))
}

// ------------------------------------------------------------------ systemd

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Unit {
    pub unit: String,
    pub description: String,
    /// enabled, disabled, static, masked, indirect, generated, alias...
    pub state: String,
    /// active, inactive, failed, activating...
    pub active: String,
    /// running, exited, dead...
    pub sub: String,
}

/// Junta `systemctl list-unit-files --type=service --no-legend --plain` (unit, estado)
/// com `systemctl list-units --type=service --all --no-legend --plain` (unit, load,
/// active, sub, descrição). Modelos (`x@.service`) ficam de fora.
pub fn parse_units(files: &str, units: &str) -> Vec<Unit> {
    let mut map: BTreeMap<String, Unit> = BTreeMap::new();
    for l in files.lines() {
        let mut w = l.split_whitespace();
        let (Some(u), Some(state)) = (w.next(), w.next()) else { continue };
        if !u.ends_with(".service") || u.ends_with("@.service") {
            continue;
        }
        map.entry(u.to_string()).or_insert_with(|| Unit { unit: u.to_string(), active: "inactive".into(), sub: "dead".into(), ..Default::default() }).state = state.to_string();
    }
    for l in units.lines() {
        let l = l.trim_start_matches(['●', '*', ' ']);
        let mut w = l.split_whitespace();
        let (Some(u), Some(_load), Some(active), Some(sub)) = (w.next(), w.next(), w.next(), w.next()) else { continue };
        if !u.ends_with(".service") {
            continue;
        }
        let desc = w.collect::<Vec<_>>().join(" ");
        let e = map.entry(u.to_string()).or_insert_with(|| Unit { unit: u.to_string(), state: "static".into(), ..Default::default() });
        e.active = active.to_string();
        e.sub = sub.to_string();
        e.description = desc;
    }
    map.into_values().collect()
}

/// Nome de unidade de serviço aceitável para passar ao systemctl.
pub fn valid_unit(u: &str) -> bool {
    u.ends_with(".service")
        && u.len() <= 200
        && !u.starts_with('-')
        && u.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '@' | ':' | '\\'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_the_desktop() {
        assert_eq!(detect("ubuntu:GNOME"), Desktop::Gnome);
        assert_eq!(detect("KDE"), Desktop::Kde);
        assert_eq!(detect("pop:GNOME"), Desktop::Gnome);
        assert_eq!(detect("X-Cinnamon"), Desktop::Other);
        assert_eq!(detect(""), Desktop::Other);
    }

    #[test]
    fn gvariant_round_trip() {
        assert_eq!(gvariant_plain("'Adwaita-dark'"), "Adwaita-dark");
        assert_eq!(gvariant_plain("uint32 24"), "24");
        assert_eq!(gvariant_plain("1.25"), "1.25");
        assert_eq!(gvariant_plain("'it\\'s'"), "it's");
        assert_eq!(gvariant_string("it's \\ ok"), "'it\\'s \\\\ ok'");
        assert_eq!(gvariant_plain(&gvariant_string("João's 'x'")), "João's 'x'");
        let p = Path::new("/home/ana/Imagens/praia à noite.jpg");
        let uri = file_uri(p);
        assert_eq!(uri, "file:///home/ana/Imagens/praia%20%C3%A0%20noite.jpg");
        assert_eq!(uri_path(&uri).unwrap(), p);
        assert_eq!(uri_path("file:///a/b.png").unwrap(), Path::new("/a/b.png"));
    }

    #[test]
    fn finds_visual_gtk_themes_only() {
        let tmp = tempfile::tempdir().unwrap();
        let t = tmp.path();
        std::fs::create_dir_all(t.join("Emacs/gtk-3.0")).unwrap();
        std::fs::write(t.join("Emacs/gtk-3.0/gtk-keys.css"), "").unwrap();
        std::fs::create_dir_all(t.join("Yaru/gtk-3.0")).unwrap();
        std::fs::write(t.join("Yaru/gtk-3.0/gtk.css"), "").unwrap();
        std::fs::create_dir_all(t.join("Bibata/cursors")).unwrap();
        std::fs::create_dir_all(t.join("Papirus")).unwrap();
        std::fs::write(t.join("Papirus/index.theme"), "[Icon Theme]\nDirectories=16x16/apps\n").unwrap();
        let dirs = [t.to_path_buf()];
        assert_eq!(scan_themes(&dirs, "gtk"), ["Yaru"]);
        assert_eq!(scan_themes(&dirs, "cursors"), ["Bibata"]);
        assert_eq!(scan_themes(&dirs, "icons"), ["Papirus"]);
    }

    #[test]
    fn plasma_output() {
        let (n, c) = parse_plasma_list("You have the following color schemes on your system:\n * BreezeClassic\n * BreezeDark (current color scheme)\n * BreezeLight\n");
        assert_eq!(n, ["BreezeClassic", "BreezeDark", "BreezeLight"]);
        assert_eq!(c.as_deref(), Some("BreezeDark"));
        let (n, c) = parse_plasma_list(" * Breeze [breeze_cursors] (current theme)\n * Adwaita [Adwaita]\n");
        assert_eq!(n, ["breeze_cursors", "Adwaita"]);
        assert_eq!(c.as_deref(), Some("breeze_cursors"));
        let rc = "[Containments][1][Wallpaper][org.kde.image][General]\nImage=file:///usr/share/wallpapers/Next/\nSlidePaths=x\n";
        assert_eq!(plasma_wallpaper(rc).as_deref(), Some("/usr/share/wallpapers/Next/"));
    }

    #[test]
    fn autostart_files() {
        let txt = "[Desktop Entry]\nType=Application\nName=Discord\nName[pt_BR]=Discord BR\nComment=Chat\nExec=discord --start-minimized\nOnlyShowIn=GNOME;KDE;\n\n[Desktop Action New]\nName=Nova\n";
        let d = parse_desktop_file(txt, "pt_BR.UTF-8");
        assert_eq!(d.name, "Discord BR");
        assert!(d.enabled() && d.application);
        assert!(d.applies("ubuntu:GNOME"));
        assert!(!d.applies("XFCE"));
        let off = set_autostart_enabled(txt, false);
        assert!(off.contains("Hidden=true\nX-GNOME-Autostart-enabled=false\n\n[Desktop Action New]"), "{off}");
        assert!(!parse_desktop_file(&off, "").enabled());
        assert_eq!(parse_desktop_file(&off, "").name, "Discord");
        let on = set_autostart_enabled(&off, true);
        assert!(parse_desktop_file(&on, "").enabled());
        assert_eq!(on.matches("Hidden=").count(), 1);
        assert!(on.contains("Exec=discord --start-minimized"));
        let g = parse_desktop_file("[Desktop Entry]\nName=X\nX-GNOME-Autostart-enabled=false\n", "");
        assert!(!g.enabled());
        assert!(valid_desktop_id("org.gnome.Evolution-alarm-notify.desktop"));
        assert!(!valid_desktop_id("../x.desktop") && !valid_desktop_id("a/b.desktop") && !valid_desktop_id(".x.desktop"));
    }

    #[test]
    fn systemd_output() {
        let files = "pipewire.service enabled enabled\nhiraku-sync.service static -\ngpg-agent@.service static -\nfoo.socket enabled enabled\n";
        let units = "pipewire.service loaded active running PipeWire Multimedia Service\n● broken.service loaded failed failed Something broken\n";
        let u = parse_units(files, units);
        assert_eq!(u.len(), 3);
        let p = u.iter().find(|x| x.unit == "pipewire.service").unwrap();
        assert_eq!((p.state.as_str(), p.active.as_str(), p.sub.as_str()), ("enabled", "active", "running"));
        assert_eq!(p.description, "PipeWire Multimedia Service");
        let b = u.iter().find(|x| x.unit == "broken.service").unwrap();
        assert_eq!((b.state.as_str(), b.active.as_str()), ("static", "failed"));
        assert!(valid_unit("hiraku-sync.service") && !valid_unit("-x.service") && !valid_unit("a b.service") && !valid_unit("x.socket"));
    }
}
