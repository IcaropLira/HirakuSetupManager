//! Área de trabalho (GNOME e KDE), apps que abrem no login (XDG autostart) e serviços
//! do usuário (systemd --user). Tudo o que muda vai para o Histórico com o valor de
//! antes, e "Desfazer" lá volta cada coisa (só se ninguém mexeu nela depois).
//!
//! Nada aqui pede root: o desktop é do usuário, o autostart fica em
//! `~/.config/autostart` e os serviços são os `--user`. Os do sistema só são listados.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use hiraku_core::desktop::{self as core, Desktop, DesktopFile, Unit};
use hiraku_core::history::{History, SystemChange};
use serde::Serialize;

use crate::apps::capture;
use crate::services::Services;

#[derive(Debug, Clone, Serialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// Uma configuração da área de trabalho, pronta para a tela.
#[derive(Debug, Clone, Serialize)]
pub struct DesktopSetting {
    pub id: String,
    pub label: String,
    pub section: String,
    /// choice, bool, text, font, image
    pub kind: String,
    pub value: String,
    pub choices: Vec<Choice>,
    pub help: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DesktopOverview {
    pub desktop: Desktop,
    /// "GNOME", "KDE Plasma", ou o que o sistema disser.
    pub label: String,
    pub settings: Vec<DesktopSetting>,
    /// Por que não há configurações (desktop não suportado, sem gsettings...).
    pub note: Option<String>,
    /// Famílias de fonte instaladas (para escolher).
    pub fonts: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StartupApp {
    /// Nome do arquivo .desktop.
    pub id: String,
    pub name: String,
    pub comment: String,
    pub exec: String,
    pub enabled: bool,
    /// "user" (só seu), "system" (do sistema) ou "both" (do sistema, com ajuste seu).
    pub origin: String,
    /// Vale neste desktop (OnlyShowIn/NotShowIn).
    pub applies: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServiceInfo {
    #[serde(flatten)]
    pub unit: Unit,
    /// Do próprio Hiraku (o sync agendado).
    pub hiraku: bool,
}

fn s(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|x| x.to_string()).collect()
}

/// Roda e diz se deu certo (com o stderr no erro).
fn run(argv: &[String]) -> Result<(), String> {
    let out = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("não consegui rodar {}: {e}", argv[0]))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(format!("`{}` falhou: {}", argv.join(" "), err.trim().lines().last().unwrap_or("")))
    }
}

fn has(cmd: &str) -> bool {
    hiraku_core::env::command_exists(cmd)
}

/// Uma configuração do GNOME (gsettings).
struct Gs {
    id: &'static str,
    label: &'static str,
    section: &'static str,
    schema: &'static str,
    key: &'static str,
    kind: &'static str,
    /// Valor é string (vai entre aspas no gsettings).
    string: bool,
    choices: &'static [(&'static str, &'static str)],
    help: &'static str,
}

const IFACE: &str = "org.gnome.desktop.interface";
const BG: &str = "org.gnome.desktop.background";

const GNOME: &[Gs] = &[
    Gs { id: "color_scheme", label: "Estilo", section: "Aparência", schema: IFACE, key: "color-scheme", kind: "choice", string: true,
        choices: &[("default", "Padrão"), ("prefer-dark", "Escuro"), ("prefer-light", "Claro")], help: "Claro ou escuro nos apps que seguem o sistema." },
    Gs { id: "accent_color", label: "Cor de destaque", section: "Aparência", schema: IFACE, key: "accent-color", kind: "choice", string: true,
        choices: &[("blue", "Azul"), ("teal", "Verde-azulado"), ("green", "Verde"), ("yellow", "Amarelo"), ("orange", "Laranja"), ("red", "Vermelho"), ("pink", "Rosa"), ("purple", "Roxo"), ("slate", "Ardósia")],
        help: "Botões, seleção e interruptores (GNOME 47 ou mais novo)." },
    Gs { id: "gtk_theme", label: "Tema dos apps (GTK)", section: "Aparência", schema: IFACE, key: "gtk-theme", kind: "choice", string: true, choices: &[],
        help: "Vale para apps GTK 3 e alguns antigos; os de GTK 4 (libadwaita) seguem o Estilo." },
    Gs { id: "icon_theme", label: "Ícones", section: "Aparência", schema: IFACE, key: "icon-theme", kind: "choice", string: true, choices: &[], help: "" },
    Gs { id: "cursor_theme", label: "Cursor", section: "Aparência", schema: IFACE, key: "cursor-theme", kind: "choice", string: true, choices: &[], help: "" },
    Gs { id: "cursor_size", label: "Tamanho do cursor", section: "Aparência", schema: IFACE, key: "cursor-size", kind: "choice", string: false,
        choices: &[("24", "Normal (24)"), ("32", "Médio (32)"), ("48", "Grande (48)"), ("64", "Enorme (64)")], help: "" },
    Gs { id: "wallpaper", label: "Imagem", section: "Papel de parede", schema: BG, key: "picture-uri", kind: "image", string: true, choices: &[],
        help: "Vale para o estilo claro e o escuro." },
    Gs { id: "wallpaper_mode", label: "Como preenche a tela", section: "Papel de parede", schema: BG, key: "picture-options", kind: "choice", string: true,
        choices: &[("zoom", "Preencher (corta as bordas)"), ("scaled", "Caber inteira"), ("centered", "Centralizada"), ("stretched", "Esticada"), ("spanned", "Por todas as telas"), ("wallpaper", "Lado a lado")], help: "" },
    Gs { id: "font", label: "Fonte da interface", section: "Fontes", schema: IFACE, key: "font-name", kind: "font", string: true, choices: &[], help: "Família e tamanho, ex.: Cantarell 11." },
    Gs { id: "document_font", label: "Fonte dos documentos", section: "Fontes", schema: IFACE, key: "document-font-name", kind: "font", string: true, choices: &[], help: "" },
    Gs { id: "mono_font", label: "Fonte monoespaçada", section: "Fontes", schema: IFACE, key: "monospace-font-name", kind: "font", string: true, choices: &[],
        help: "Terminais do GNOME e editores que seguem o sistema (o kitty tem a própria, em Tudo junto)." },
    Gs { id: "text_scaling", label: "Tamanho do texto", section: "Fontes", schema: IFACE, key: "text-scaling-factor", kind: "choice", string: false,
        choices: &[("0.9", "Menor (90%)"), ("1.0", "Normal (100%)"), ("1.1", "Um pouco maior (110%)"), ("1.25", "Grande (125%)"), ("1.5", "Bem grande (150%)")], help: "" },
    Gs { id: "antialiasing", label: "Suavização", section: "Fontes", schema: IFACE, key: "font-antialiasing", kind: "choice", string: true,
        choices: &[("grayscale", "Tons de cinza"), ("rgba", "Subpixel (telas LCD)"), ("none", "Nenhuma")], help: "" },
    Gs { id: "hinting", label: "Ajuste ao pixel (hinting)", section: "Fontes", schema: IFACE, key: "font-hinting", kind: "choice", string: true,
        choices: &[("none", "Nenhum"), ("slight", "Leve"), ("medium", "Médio"), ("full", "Forte")], help: "Leve costuma ficar melhor em telas comuns." },
    Gs { id: "animations", label: "Animações", section: "Comportamento", schema: IFACE, key: "enable-animations", kind: "bool", string: false, choices: &[],
        help: "Desligar deixa tudo instantâneo (bom em máquina lenta ou para quem enjoa com movimento)." },
];

const SESSION: &str = "org.gnome.desktop.session";
const POWER: &str = "org.gnome.settings-daemon.plugins.power";
const MOUSE: &str = "org.gnome.desktop.peripherals.mouse";
const TOUCH: &str = "org.gnome.desktop.peripherals.touchpad";
const KEYB: &str = "org.gnome.desktop.peripherals.keyboard";
const INPUT: &str = "org.gnome.desktop.input-sources";

const SPEED: &[(&str, &str)] = &[
    ("-0.75", "Bem lento"),
    ("-0.5", "Lento"),
    ("-0.25", "Um pouco lento"),
    ("0", "Normal"),
    ("0.25", "Um pouco rápido"),
    ("0.5", "Rápido"),
    ("0.75", "Bem rápido"),
];
const SLEEP_AFTER: &[(&str, &str)] = &[
    ("900", "15 min"),
    ("1200", "20 min"),
    ("1800", "30 min"),
    ("3600", "1 hora"),
    ("7200", "2 horas"),
];

/// Dispositivos no GNOME (Sistema › Dispositivos): energia, mouse, touchpad e teclado.
const GNOME_DEVICES: &[Gs] = &[
    Gs { id: "idle_delay", label: "Apagar a tela depois de", section: "Energia", schema: SESSION, key: "idle-delay", kind: "choice", string: false,
        choices: &[("60", "1 min"), ("120", "2 min"), ("300", "5 min"), ("600", "10 min"), ("900", "15 min"), ("0", "Nunca")], help: "Sem mexer no computador." },
    Gs { id: "sleep_ac", label: "Suspender na tomada", section: "Energia", schema: POWER, key: "sleep-inactive-ac-type", kind: "choice", string: true,
        choices: &[("nothing", "Nunca"), ("suspend", "Sim"), ("hibernate", "Hibernar")], help: "" },
    Gs { id: "sleep_ac_after", label: "… depois de", section: "Energia", schema: POWER, key: "sleep-inactive-ac-timeout", kind: "choice", string: false, choices: SLEEP_AFTER, help: "" },
    Gs { id: "sleep_bat", label: "Suspender na bateria", section: "Energia", schema: POWER, key: "sleep-inactive-battery-type", kind: "choice", string: true,
        choices: &[("nothing", "Nunca"), ("suspend", "Sim"), ("hibernate", "Hibernar")], help: "" },
    Gs { id: "sleep_bat_after", label: "… depois de", section: "Energia", schema: POWER, key: "sleep-inactive-battery-timeout", kind: "choice", string: false, choices: SLEEP_AFTER, help: "" },
    Gs { id: "power_button", label: "Botão de ligar", section: "Energia", schema: POWER, key: "power-button-action", kind: "choice", string: true,
        choices: &[("interactive", "Perguntar"), ("suspend", "Suspender"), ("hibernate", "Hibernar"), ("nothing", "Nada")], help: "" },
    Gs { id: "mouse_speed", label: "Velocidade", section: "Mouse", schema: MOUSE, key: "speed", kind: "choice", string: false, choices: SPEED, help: "" },
    Gs { id: "mouse_accel", label: "Aceleração", section: "Mouse", schema: MOUSE, key: "accel-profile", kind: "choice", string: true,
        choices: &[("default", "Padrão"), ("flat", "Desligada"), ("adaptive", "Ligada")], help: "Desligada: o ponteiro anda sempre o mesmo tanto para o mesmo movimento (o que jogos de tiro preferem)." },
    Gs { id: "mouse_natural", label: "Rolagem natural", section: "Mouse", schema: MOUSE, key: "natural-scroll", kind: "bool", string: false, choices: &[], help: "A página segue o dedo, como no celular." },
    Gs { id: "mouse_left", label: "Canhoto", section: "Mouse", schema: MOUSE, key: "left-handed", kind: "bool", string: false, choices: &[], help: "Troca os botões esquerdo e direito." },
    Gs { id: "tp_tap", label: "Tocar para clicar", section: "Touchpad", schema: TOUCH, key: "tap-to-click", kind: "bool", string: false, choices: &[], help: "" },
    Gs { id: "tp_natural", label: "Rolagem natural", section: "Touchpad", schema: TOUCH, key: "natural-scroll", kind: "bool", string: false, choices: &[], help: "" },
    Gs { id: "tp_speed", label: "Velocidade", section: "Touchpad", schema: TOUCH, key: "speed", kind: "choice", string: false, choices: SPEED, help: "" },
    Gs { id: "tp_typing", label: "Desligar enquanto digita", section: "Touchpad", schema: TOUCH, key: "disable-while-typing", kind: "bool", string: false, choices: &[], help: "Evita cliques sem querer com a palma da mão." },
    Gs { id: "kb_layouts", label: "Layouts", section: "Teclado", schema: INPUT, key: "sources", kind: "layouts", string: false, choices: &[
        ("br", "Português (Brasil, ABNT2)"), ("us", "Inglês (EUA)"), ("us+intl", "Inglês (EUA, internacional com acentos)"), ("us+alt-intl", "Inglês (EUA, alt. internacional)"),
        ("pt", "Português (Portugal)"), ("es", "Espanhol"), ("latam", "Espanhol (América Latina)"), ("gb", "Inglês (Reino Unido)"), ("de", "Alemão"), ("fr", "Francês"), ("it", "Italiano"),
        ("br+thinkpad", "Português (Brasil, ThinkPad)"), ("us+dvorak", "Inglês (Dvorak)"), ("us+colemak", "Inglês (Colemak)"),
    ], help: "O primeiro é o padrão; Super+Espaço troca entre eles." },
    Gs { id: "kb_delay", label: "Repetir tecla depois de", section: "Teclado", schema: KEYB, key: "delay", kind: "choice", string: false,
        choices: &[("150", "150 ms (rápido)"), ("250", "250 ms"), ("500", "500 ms (padrão)"), ("660", "660 ms"), ("900", "900 ms (devagar)")], help: "Quanto tempo segurando até começar a repetir." },
    Gs { id: "kb_interval", label: "Velocidade da repetição", section: "Teclado", schema: KEYB, key: "repeat-interval", kind: "choice", string: false,
        choices: &[("15", "Bem rápida"), ("20", "Rápida"), ("30", "Normal"), ("45", "Lenta"), ("60", "Bem lenta")], help: "" },
];

/// "[('xkb', 'br'), ('xkb', 'us+intl'), ('ibus', 'anthy')]" -> só os do teclado (xkb).
fn parse_layouts(raw: &str) -> Vec<String> {
    raw.split("('xkb', '")
        .skip(1)
        .filter_map(|p| p.split('\'').next())
        .map(str::to_string)
        .collect()
}

/// Lista de layouts -> GVariant, mantendo os métodos de entrada que não são de teclado.
fn layouts_raw(layouts: &[&str], before: &str) -> String {
    let mut items: Vec<String> = layouts
        .iter()
        .map(|l| format!("('xkb', {})", core::gvariant_string(l)))
        .collect();
    for p in before.split("('").skip(1) {
        if !p.starts_with("xkb'") {
            items.push(format!("('{}", p.trim_end_matches([']', ',', ' '])));
        }
    }
    format!("[{}]", items.join(", "))
}

fn gs_key(def: &Gs) -> String {
    format!("gs|{}|{}", def.schema, def.key)
}

/// Lê o valor atual de uma coisa (`None` = não existe / não deu para ler).
pub(crate) fn read_key(key: &str, home: &Path) -> Option<String> {
    let p: Vec<&str> = key.splitn(3, '|').collect();
    match p.as_slice() {
        ["gs", schema, k] => capture(&s(&["gsettings", "get", schema, k]), 10).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()),
        ["kde", "colorscheme"] => capture(&s(&["plasma-apply-colorscheme", "--list-schemes"]), 10).and_then(|t| core::parse_plasma_list(&t).1),
        ["kde", "cursor"] => capture(&s(&["plasma-apply-cursortheme", "--list-themes"]), 10).and_then(|t| core::parse_plasma_list(&t).1),
        ["kde", "icons"] => kread("Icons", "Theme").or(Some("breeze".to_string())),
        ["kde", "anim"] => kread("KDE", "AnimationDurationFactor").or(Some("1".to_string())),
        ["kde", "wallpaper"] => std::fs::read_to_string(home.join(".config/plasma-org.kde.plasma.desktop-appletsrc")).ok().and_then(|t| core::plasma_wallpaper(&t)),
        ["autostart", id] => std::fs::read_to_string(autostart_dir(home).join(id)).ok(),
        ["svc", unit, "enabled"] => capture(&s(&["systemctl", "--user", "is-enabled", unit]), 10).map(|t| t.trim().to_string()),
        ["svc", unit, "active"] => capture(&s(&["systemctl", "--user", "is-active", unit]), 10).map(|t| t.trim().to_string()),
        ["trash", name, original] => crate::maintenance::read_trash_key(home, name, original),
        ["display", backend, output] => crate::devices::read_display_key(backend, output),
        ["power", "profile"] => capture(&s(&["powerprofilesctl", "get"]), 5)
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty()),
        ["ext", id, state_dir] => crate::extensions::read_trust_key(id, state_dir),
        ["symlink", link] => crate::maintenance::read_symlink_key(link),
        ["symlink", a, b] => crate::maintenance::read_symlink_key(&format!("{a}|{b}")),
        _ => None,
    }
}

/// Grava um valor (o mesmo formato que `read_key` devolve).
fn write_key(key: &str, value: Option<&str>, home: &Path) -> Result<(), String> {
    let p: Vec<&str> = key.splitn(3, '|').collect();
    match (p.as_slice(), value) {
        (["gs", schema, k], Some(v)) => run(&s(&["gsettings", "set", schema, k, v])),
        (["gs", schema, k], None) => run(&s(&["gsettings", "reset", schema, k])),
        (["kde", "colorscheme"], Some(v)) => run(&s(&["plasma-apply-colorscheme", v])),
        (["kde", "cursor"], Some(v)) => run(&s(&["plasma-apply-cursortheme", v])),
        (["kde", "wallpaper"], Some(v)) => run(&s(&["plasma-apply-wallpaperimage", v])),
        (["kde", "icons"], Some(v)) => match plasma_changeicons() {
            Some(bin) => run(&[bin.to_string_lossy().to_string(), v.to_string()]),
            None => kwrite("Icons", "Theme", v),
        },
        (["kde", "anim"], Some(v)) => kwrite("KDE", "AnimationDurationFactor", v),
        (["autostart", id], v) => {
            let path = autostart_dir(home).join(id);
            match v {
                Some(text) => {
                    std::fs::create_dir_all(autostart_dir(home)).map_err(|e| e.to_string())?;
                    std::fs::write(&path, text).map_err(|e| format!("não consegui gravar {}: {e}", path.display()))
                }
                None => match std::fs::remove_file(&path) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("não consegui apagar {}: {e}", path.display())),
                    _ => Ok(()),
                },
            }
        }
        (["svc", unit, "enabled"], Some(v)) => run(&s(&[
            "systemctl",
            "--user",
            if v == "enabled" { "enable" } else { "disable" },
            unit,
        ])),
        (["svc", unit, "active"], Some(v)) => run(&s(&[
            "systemctl",
            "--user",
            if v == "active" { "start" } else { "stop" },
            unit,
        ])),
        (["trash", name, original], v) => {
            crate::maintenance::write_trash_key(home, name, original, v)
        }
        (["display", backend, output], v) => crate::devices::write_display_key(backend, output, v),
        (["power", "profile"], Some(v)) => run(&s(&["powerprofilesctl", "set", v])),
        (["ext", id, state_dir], v) => crate::extensions::write_trust_key(id, state_dir, v),
        (["symlink", link], v) => crate::maintenance::write_symlink_key(link, v),
        (["symlink", a, b], v) => crate::maintenance::write_symlink_key(&format!("{a}|{b}"), v),
        _ => Err(format!("não sei voltar «{key}»")),
    }
}

fn kread(group: &str, key: &str) -> Option<String> {
    for bin in ["kreadconfig6", "kreadconfig5"] {
        if has(bin) {
            return capture(&s(&[bin, "--file", "kdeglobals", "--group", group, "--key", key]), 10).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        }
    }
    None
}

fn kwrite(group: &str, key: &str, value: &str) -> Result<(), String> {
    let bin = ["kwriteconfig6", "kwriteconfig5"].into_iter().find(|b| has(b)).ok_or("kwriteconfig não encontrado")?;
    run(&s(&[bin, "--file", "kdeglobals", "--group", group, "--key", key, value]))
}

fn plasma_changeicons() -> Option<PathBuf> {
    ["/usr/lib/x86_64-linux-gnu/libexec/plasma-changeicons", "/usr/libexec/plasma-changeicons", "/usr/lib/plasma-changeicons", "/usr/lib64/libexec/plasma-changeicons"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

fn autostart_dir(home: &Path) -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config")).join("autostart")
}

fn system_autostart_dirs() -> Vec<PathBuf> {
    let dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|d| !d.trim().is_empty()).unwrap_or_else(|| "/etc/xdg".to_string());
    dirs.split(':').filter(|d| !d.is_empty()).map(|d| Path::new(d).join("autostart")).collect()
}

fn app_dirs(home: &Path) -> Vec<PathBuf> {
    let mut v = vec![home.join(".local/share/applications"), home.join(".local/share/flatpak/exports/share/applications")];
    let data = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.trim().is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".to_string());
    v.extend(data.split(':').filter(|d| !d.is_empty()).map(|d| Path::new(d).join("applications")));
    v.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    v
}

fn lang() -> String {
    std::env::var("LC_MESSAGES").or_else(|_| std::env::var("LANG")).unwrap_or_default()
}

fn current_desktop() -> String {
    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()
}

/// Imagens para papel de parede: as do sistema e as da pasta de imagens.
fn wallpapers(home: &Path) -> Vec<Choice> {
    let mut dirs = vec![PathBuf::from("/usr/share/backgrounds"), PathBuf::from("/usr/share/wallpapers")];
    for d in ["Imagens", "Pictures"] {
        dirs.push(home.join(d));
        dirs.push(home.join(d).join("Wallpapers"));
        dirs.push(home.join(d).join("Papéis de parede"));
    }
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    fn rec_walk(dir: &Path, depth: usize, out: &mut Vec<Choice>, seen: &mut std::collections::BTreeSet<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut items: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        items.sort();
        for p in items {
            if out.len() >= 80 {
                return;
            }
            if p.is_dir() && depth < 2 {
                rec_walk(&p, depth + 1, out, seen);
            } else if p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp" | "jxl")) && seen.insert(p.clone()) {
                let label = p.file_stem().map(|x| x.to_string_lossy().replace(['_', '-'], " ")).unwrap_or_default();
                out.push(Choice { value: p.to_string_lossy().to_string(), label });
            }
        }
    }
    for d in dirs {
        rec_walk(&d, 0, &mut out, &mut seen);
    }
    out
}

impl Services {
    fn home(&self) -> Result<PathBuf, String> {
        self.env.home.clone().ok_or_else(|| "não sei qual é a pasta pessoal".to_string())
    }

    fn gs_available(&self) -> std::collections::BTreeMap<&'static str, Vec<String>> {
        let mut m = std::collections::BTreeMap::new();
        let mut schemas: Vec<&'static str> = GNOME
            .iter()
            .chain(GNOME_DEVICES)
            .map(|g| g.schema)
            .collect();
        schemas.dedup();
        for schema in schemas {
            let keys = capture(&s(&["gsettings", "list-keys", schema]), 10)
                .map(|t| t.lines().map(|l| l.trim().to_string()).collect())
                .unwrap_or_default();
            m.insert(schema, keys);
        }
        m
    }

    /// As configurações de uma tabela do GNOME (só as chaves que esta versão tem).
    fn gnome_settings(
        &self,
        table: &[Gs],
        avail: &std::collections::BTreeMap<&'static str, Vec<String>>,
        home: &Path,
        themes: &dyn Fn(&str, &str) -> Vec<String>,
    ) -> Vec<DesktopSetting> {
        let as_choices = |v: Vec<String>| {
            v.into_iter()
                .map(|x| Choice {
                    label: x.clone(),
                    value: x,
                })
                .collect::<Vec<_>>()
        };
        let mut settings = Vec::new();
        for d in table {
            if !avail
                .get(d.schema)
                .is_some_and(|k| k.iter().any(|x| x == d.key))
            {
                continue; // chave que esta versão do GNOME não tem (ex.: accent-color)
            }
            let raw = read_key(&gs_key(d), home).unwrap_or_default();
            let mut value = core::gvariant_plain(&raw);
            let choices = match d.id {
                "gtk_theme" => {
                    let mut v: Vec<String> =
                        core::GTK_BUILTIN.iter().map(|x| x.to_string()).collect();
                    v.extend(
                        themes("themes", "gtk")
                            .into_iter()
                            .filter(|t| !core::GTK_BUILTIN.contains(&t.as_str())),
                    );
                    as_choices(v)
                }
                "icon_theme" => as_choices(themes("icons", "icons")),
                "cursor_theme" => as_choices(themes("icons", "cursors")),
                "wallpaper" => {
                    value = core::uri_path(&value)
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or(value);
                    wallpapers(home)
                }
                _ => d
                    .choices
                    .iter()
                    .map(|(v, l)| Choice {
                        value: v.to_string(),
                        label: l.to_string(),
                    })
                    .collect(),
            };
            if d.kind == "layouts" {
                value = parse_layouts(&raw).join(",");
            } else if d.kind == "choice" && !d.string {
                // números: "0.0" do gsettings casa com a opção "0", "1.25" com "1.25"
                if let Ok(f) = value.parse::<f64>() {
                    if let Some(c) = choices
                        .iter()
                        .find(|c| c.value.parse::<f64>().is_ok_and(|v| (v - f).abs() < 1e-6))
                    {
                        value = c.value.clone();
                    }
                }
            }
            settings.push(DesktopSetting {
                id: d.id.into(),
                label: d.label.into(),
                section: d.section.into(),
                kind: d.kind.into(),
                value,
                choices,
                help: d.help.into(),
            });
        }
        settings
    }

    /// Energia, mouse, touchpad e teclado (GNOME), para Sistema › Dispositivos.
    pub fn device_settings(&self) -> Vec<DesktopSetting> {
        if core::detect(&current_desktop()) != Desktop::Gnome || !has("gsettings") {
            return Vec::new();
        }
        let home = self.home().unwrap_or_default();
        self.gnome_settings(GNOME_DEVICES, &self.gs_available(), &home, &|_, _| {
            Vec::new()
        })
    }

    /// As configurações da área de trabalho deste desktop, com o valor de agora.
    pub fn desktop_overview(&self) -> DesktopOverview {
        let de_raw = current_desktop();
        let desktop = core::detect(&de_raw);
        let home = self.home().unwrap_or_default();
        let fonts: Vec<String> = capture(&s(&["fc-list", ":", "family"]), 15)
            .map(|t| {
                let set: std::collections::BTreeSet<String> = t.lines().filter_map(|l| l.split(',').next()).map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect();
                set.into_iter().collect()
            })
            .unwrap_or_default();
        let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
        let themes = |what: &str, kind: &str| core::scan_themes(&core::theme_dirs(&home, what, &data_dirs), kind);
        let as_choices = |v: Vec<String>| v.into_iter().map(|x| Choice { label: x.clone(), value: x }).collect::<Vec<_>>();
        let mut settings = Vec::new();
        let mut note = None;
        match desktop {
            Desktop::Gnome if has("gsettings") => {
                let avail = self.gs_available();
                settings = self.gnome_settings(GNOME, &avail, &home, &themes);
            }
            Desktop::Gnome => note = Some("O gsettings não foi encontrado: sem ele não dá para mudar o GNOME daqui.".into()),
            Desktop::Kde if has("plasma-apply-colorscheme") => {
                let list = |cmd: &str, flag: &str| capture(&s(&[cmd, flag]), 10).map(|t| core::parse_plasma_list(&t)).unwrap_or_default();
                let (schemes, cur) = list("plasma-apply-colorscheme", "--list-schemes");
                settings.push(DesktopSetting { id: "kde_colorscheme".into(), label: "Esquema de cores".into(), section: "Aparência".into(), kind: "choice".into(), value: cur.unwrap_or_default(), choices: as_choices(schemes), help: "BreezeDark e BreezeLight são o escuro e o claro do Plasma.".into() });
                settings.push(DesktopSetting { id: "kde_icons".into(), label: "Ícones".into(), section: "Aparência".into(), kind: "choice".into(), value: read_key("kde|icons", &home).unwrap_or_default(), choices: as_choices(themes("icons", "icons")), help: String::new() });
                if has("plasma-apply-cursortheme") {
                    let (cursors, cur) = list("plasma-apply-cursortheme", "--list-themes");
                    settings.push(DesktopSetting { id: "kde_cursor".into(), label: "Cursor".into(), section: "Aparência".into(), kind: "choice".into(), value: cur.unwrap_or_default(), choices: as_choices(cursors), help: String::new() });
                }
                if has("plasma-apply-wallpaperimage") {
                    settings.push(DesktopSetting { id: "kde_wallpaper".into(), label: "Imagem".into(), section: "Papel de parede".into(), kind: "image".into(), value: read_key("kde|wallpaper", &home).unwrap_or_default(), choices: wallpapers(&home), help: "Vale para todas as telas.".into() });
                }
                if has("kwriteconfig6") || has("kwriteconfig5") {
                    let on = read_key("kde|anim", &home).map_or(true, |v| v.trim() != "0");
                    settings.push(DesktopSetting { id: "kde_animations".into(), label: "Animações".into(), section: "Comportamento".into(), kind: "bool".into(), value: on.to_string(), choices: Vec::new(), help: "Desligar deixa tudo instantâneo.".into() });
                }
            }
            Desktop::Kde => note = Some("As ferramentas do Plasma (plasma-apply-*) não foram encontradas.".into()),
            Desktop::Other => {
                note = Some(if de_raw.is_empty() {
                    "Não deu para saber qual é a área de trabalho (a variável XDG_CURRENT_DESKTOP está vazia). Por enquanto: GNOME e KDE Plasma.".into()
                } else {
                    format!("A área de trabalho «{de_raw}» ainda não é suportada aqui (por enquanto: GNOME e KDE Plasma). A inicialização e os serviços funcionam em qualquer uma.")
                })
            }
        }
        let label = match desktop {
            Desktop::Gnome => "GNOME".to_string(),
            Desktop::Kde => "KDE Plasma".to_string(),
            Desktop::Other => if de_raw.is_empty() { "desconhecida".to_string() } else { de_raw.clone() },
        };
        DesktopOverview { desktop, label, settings, note, fonts }
    }

    /// Muda uma configuração da área de trabalho (vai para o Histórico).
    pub fn desktop_set(&self, id: &str, value: &str) -> Result<String, String> {
        let home = self.home()?;
        let mut all = self.desktop_overview().settings;
        all.extend(self.device_settings());
        let def = all
            .iter()
            .find(|d| d.id == id)
            .ok_or_else(|| format!("configuração «{id}» não existe neste desktop"))?;
        let value = value.trim();
        match def.kind.as_str() {
            "layouts" => {
                let l: Vec<&str> = value
                    .split(',')
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .collect();
                if l.is_empty() || l.iter().any(|x| !def.choices.iter().any(|c| c.value == *x)) {
                    return Err("escolha pelo menos um layout da lista".to_string());
                }
            }
            "choice" if !def.choices.iter().any(|c| c.value == value) => {
                return Err(format!("«{value}» não é uma opção de {}", def.label))
            }
            "bool" if !matches!(value, "true" | "false") => {
                return Err("use true ou false".to_string())
            }
            "font"
                if value.is_empty()
                    || value.len() > 120
                    || value.chars().any(|c| c.is_control())
                    || !value
                        .rsplit(' ')
                        .next()
                        .is_some_and(|n| n.parse::<f32>().is_ok()) =>
            {
                return Err("escreva a família e o tamanho, ex.: Cantarell 11".to_string())
            }
            "image" => {
                let p = Path::new(value);
                let ok_ext = p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp" | "jxl" | "svg"));
                if !p.is_absolute() || !p.is_file() || !ok_ext {
                    return Err("escolha um arquivo de imagem que exista (jpg, png, webp)".to_string());
                }
            }
            _ => {}
        }
        // o que gravar, em cada chave
        let mut writes: Vec<(String, String)> = Vec::new();
        if let Some(g) = GNOME.iter().chain(GNOME_DEVICES).find(|g| g.id == id) {
            let raw = |v: &str| {
                if g.string {
                    core::gvariant_string(v)
                } else {
                    v.to_string()
                }
            };
            if g.kind == "layouts" {
                let before = read_key(&gs_key(g), &home).unwrap_or_default();
                let l: Vec<&str> = value
                    .split(',')
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .collect();
                writes.push((gs_key(g), layouts_raw(&l, &before)));
            } else if id == "wallpaper" {
                let uri = core::file_uri(Path::new(value));
                writes.push((gs_key(g), core::gvariant_string(&uri)));
                if self.gs_available().get(BG).is_some_and(|k| k.iter().any(|x| x == "picture-uri-dark")) {
                    writes.push((format!("gs|{BG}|picture-uri-dark"), core::gvariant_string(&uri)));
                }
            } else {
                writes.push((gs_key(g), raw(value)));
            }
        } else {
            let key = match id {
                "kde_colorscheme" => "kde|colorscheme",
                "kde_icons" => "kde|icons",
                "kde_cursor" => "kde|cursor",
                "kde_wallpaper" => "kde|wallpaper",
                "kde_animations" => "kde|anim",
                _ => return Err(format!("configuração «{id}» não existe")),
            };
            let v = if id == "kde_animations" { if value == "true" { "1" } else { "0" }.to_string() } else { value.to_string() };
            writes.push((key.to_string(), v));
        }
        let shown = |v: &str| {
            def.choices
                .iter()
                .find(|c| c.value == v)
                .map(|c| c.label.clone())
                .unwrap_or_else(|| match (def.kind.as_str(), v) {
                    ("bool", "true") => "ligadas".into(),
                    ("bool", "false") => "desligadas".into(),
                    ("image", p) => Path::new(p)
                        .file_name()
                        .map(|f| f.to_string_lossy().to_string())
                        .unwrap_or_else(|| p.to_string()),
                    ("layouts", l) => l
                        .split(',')
                        .map(|x| x.trim())
                        .collect::<Vec<_>>()
                        .join(" + "),
                    _ => v.to_string(),
                })
        };
        // energia, mouse, touchpad, teclado: o nome da seção; o resto é da área de trabalho
        let area = if GNOME_DEVICES.iter().any(|g| g.id == id) {
            def.section.as_str()
        } else {
            "Área de trabalho"
        };
        let label = def.label.trim_start_matches("… ");
        let line = format!("{area} · {label}: {} → {}", shown(&def.value), shown(value));
        self.apply_and_record(
            &home,
            &format!("{area}: {label}"),
            vec![line.clone()],
            writes,
        )?;
        Ok(line.trim_start_matches(&format!("{area} · ")).to_string())
    }

    /// Grava cada chave e registra no Histórico o antes e o depois.
    fn apply_and_record(&self, home: &Path, title: &str, lines: Vec<String>, writes: Vec<(String, String)>) -> Result<(), String> {
        let mut changes = Vec::new();
        for (key, v) in writes {
            let before = read_key(&key, home);
            write_key(&key, Some(&v), home)?;
            let after = read_key(&key, home);
            // o comando "deu certo" mas o valor não mudou: não fingir que mudou
            if after.is_some() && after == before && before.as_deref() != Some(v.as_str()) {
                return Err(format!(
                    "a área de trabalho não aceitou a mudança (continua {}). O serviço de configurações da sessão (dconf) está rodando?",
                    core::gvariant_plain(before.as_deref().unwrap_or(""))
                ));
            }
            changes.push(SystemChange { key, before, after: after.or(Some(v)) });
        }
        History::new(&self.state_dir).record_system(title, lines, changes, &self.origin, None).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn record_one(&self, title: &str, line: String, key: String, before: Option<String>, after: Option<String>) -> Result<(), String> {
        History::new(&self.state_dir)
            .record_system(title, vec![line], vec![SystemChange { key, before, after }], &self.origin, None)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Desfaz uma mudança do sistema: volta cada coisa que ainda está como a mudança
    /// deixou (o que foi mudado de novo depois fica). Registra o desfazer.
    pub fn system_undo(&self, id: u64) -> Result<String, String> {
        let home = self.home()?;
        let h = History::new(&self.state_dir);
        let e = h.get(id).ok_or_else(|| format!("a entrada {id} não existe no histórico"))?;
        if !e.system_undoable() {
            return Err("esta entrada não é uma mudança do sistema".to_string());
        }
        let mut done = Vec::new();
        let mut skipped = 0;
        for c in e.system.iter().rev() {
            let now = read_key(&c.key, &home);
            if now != c.after {
                skipped += 1;
                continue;
            }
            write_key(&c.key, c.before.as_deref(), &home)?;
            done.push(SystemChange { key: c.key.clone(), before: now, after: read_key(&c.key, &home) });
        }
        if done.is_empty() {
            return Ok("Nada a desfazer: o que essa mudança fez já foi mudado de novo depois.".to_string());
        }
        // "X: a → b" volta a ser "X: b → a"
        let lines: Vec<String> = e
            .changes
            .iter()
            .map(|l| match l.rsplit_once(": ").and_then(|(head, tail)| tail.split_once(" → ").map(|(a, b)| (head, a, b))) {
                Some((head, a, b)) => format!("{head}: {b} → {a}"),
                None => format!("desfeito: {l}"),
            })
            .collect();
        h.record_system(&format!("Desfeito: {}", e.title), lines, done, &self.origin, Some(id)).map_err(|e| e.to_string())?;
        Ok(if skipped > 0 { format!("Desfeito: {} (parte já tinha mudado de novo e ficou)", e.title) } else { format!("Desfeito: {}", e.title) })
    }

    // ------------------------------------------------------------------ inicialização

    /// Apps que abrem no login: os seus e os do sistema (com o seu ajuste, se houver).
    pub fn startup_list(&self) -> Result<Vec<StartupApp>, String> {
        let home = self.home()?;
        let (lang, de) = (lang(), current_desktop());
        let mut map: std::collections::BTreeMap<String, (Option<DesktopFile>, Option<DesktopFile>)> = Default::default();
        let read_dir = |dir: &Path| -> Vec<(String, DesktopFile)> {
            std::fs::read_dir(dir)
                .map(|rd| {
                    rd.flatten()
                        .filter_map(|e| {
                            let id = e.file_name().to_string_lossy().to_string();
                            if !core::valid_desktop_id(&id) {
                                return None;
                            }
                            std::fs::read_to_string(e.path()).ok().map(|t| (id, core::parse_desktop_file(&t, &lang)))
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        for d in system_autostart_dirs() {
            for (id, f) in read_dir(&d) {
                map.entry(id).or_default().1.get_or_insert(f);
            }
        }
        for (id, f) in read_dir(&autostart_dir(&home)) {
            map.entry(id).or_default().0 = Some(f);
        }
        let mut out: Vec<StartupApp> = map
            .into_iter()
            .filter_map(|(id, (user, sys))| {
                let f = user.clone().or(sys.clone())?;
                if !f.application && !f.exec.is_empty() && f.name.is_empty() {
                    return None;
                }
                // do sistema e desligado só pelo NoDisplay/sem nome: não interessa
                if f.name.is_empty() {
                    return None;
                }
                Some(StartupApp {
                    applies: f.applies(&de),
                    enabled: f.enabled(),
                    origin: match (&user, &sys) {
                        (Some(_), Some(_)) => "both",
                        (Some(_), None) => "user",
                        _ => "system",
                    }
                    .to_string(),
                    name: f.name,
                    comment: f.comment,
                    exec: f.exec,
                    id,
                })
            })
            .collect();
        out.sort_by(|a, b| (b.applies, a.origin == "system", a.name.to_lowercase()).cmp(&(a.applies, b.origin == "system", b.name.to_lowercase())));
        Ok(out)
    }

    /// Liga ou desliga um app no login (grava/ajusta o arquivo em ~/.config/autostart).
    pub fn startup_set(&self, id: &str, on: bool) -> Result<String, String> {
        if !core::valid_desktop_id(id) {
            return Err(format!("nome inválido: {id}"));
        }
        let home = self.home()?;
        let user = std::fs::read_to_string(autostart_dir(&home).join(id)).ok();
        let base = match &user {
            Some(t) => t.clone(),
            None => system_autostart_dirs()
                .iter()
                .find_map(|d| std::fs::read_to_string(d.join(id)).ok())
                .ok_or_else(|| format!("{id} não está na inicialização"))?,
        };
        let name = core::parse_desktop_file(&base, &lang()).name;
        let text = core::set_autostart_enabled(&base, on);
        let key = format!("autostart|{id}");
        write_key(&key, Some(&text), &home)?;
        let state = |b: bool| if b { "abre no login" } else { "não abre" };
        self.record_one(
            &format!("Inicialização: {name} {}", if on { "ligado" } else { "desligado" }),
            format!("Inicialização · {name}: {} → {}", state(!on), state(on)),
            key,
            user,
            Some(text),
        )?;
        Ok(format!("{name}: {}", if on { "abre no login" } else { "não abre mais no login" }))
    }

    /// Apps instalados (para pôr na inicialização).
    pub fn installed_apps(&self) -> Result<Vec<AppEntry>, String> {
        let home = self.home()?;
        let lang = lang();
        let mut seen = std::collections::BTreeMap::new();
        for d in app_dirs(&home) {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let id = e.file_name().to_string_lossy().to_string();
                if !core::valid_desktop_id(&id) || seen.contains_key(&id) {
                    continue;
                }
                let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
                let f = core::parse_desktop_file(&t, &lang);
                if f.application && !f.no_display && !f.hidden && !f.name.is_empty() && !f.exec.is_empty() {
                    seen.insert(id.clone(), AppEntry { id, name: f.name, comment: f.comment });
                }
            }
        }
        let mut v: Vec<AppEntry> = seen.into_values().collect();
        v.sort_by_key(|a| a.name.to_lowercase());
        Ok(v)
    }

    /// Põe um app instalado para abrir no login.
    pub fn startup_add(&self, app_id: &str) -> Result<String, String> {
        if !core::valid_desktop_id(app_id) {
            return Err(format!("nome inválido: {app_id}"));
        }
        let home = self.home()?;
        let text = app_dirs(&home).iter().find_map(|d| std::fs::read_to_string(d.join(app_id)).ok()).ok_or_else(|| format!("{app_id} não está instalado"))?;
        if std::fs::read_to_string(autostart_dir(&home).join(app_id)).is_ok() || system_autostart_dirs().iter().any(|d| d.join(app_id).is_file()) {
            return self.startup_set(app_id, true);
        }
        let name = core::parse_desktop_file(&text, &lang()).name;
        let text = core::set_autostart_enabled(&text, true);
        let key = format!("autostart|{app_id}");
        write_key(&key, Some(&text), &home)?;
        self.record_one(&format!("Inicialização: {name} adicionado"), format!("Inicialização · {name}: adicionado (abre no login)"), key, None, Some(text))?;
        Ok(format!("{name} vai abrir no login"))
    }

    /// Tira da inicialização um app que só você pôs lá (os do sistema: desligue).
    pub fn startup_remove(&self, id: &str) -> Result<String, String> {
        if !core::valid_desktop_id(id) {
            return Err(format!("nome inválido: {id}"));
        }
        if system_autostart_dirs().iter().any(|d| d.join(id).is_file()) {
            return Err("este vem do sistema: dá para desligar, não para tirar".to_string());
        }
        let home = self.home()?;
        let key = format!("autostart|{id}");
        let before = read_key(&key, &home).ok_or_else(|| format!("{id} não está na inicialização"))?;
        let name = core::parse_desktop_file(&before, &lang()).name;
        write_key(&key, None, &home)?;
        self.record_one(&format!("Inicialização: {name} removido"), format!("Inicialização · {name}: removido"), key, Some(before), None)?;
        Ok(format!("{name} saiu da inicialização"))
    }

    // ------------------------------------------------------------------ serviços

    /// Serviços do usuário (`system = false`) ou do sistema (só leitura).
    pub fn services_list(&self, system: bool) -> Result<Vec<ServiceInfo>, String> {
        if !has("systemctl") {
            return Err("este sistema não usa systemd".to_string());
        }
        let scope = if system { "--system" } else { "--user" };
        // sem o gerenciador rodando, list-units sai vazio e tudo pareceria "parado"
        let state = capture(&s(&["systemctl", scope, "is-system-running"]), 10).unwrap_or_default();
        let state = state.trim();
        if state.is_empty() || state == "offline" || state == "unknown" {
            return Err(if system {
                "o systemd do sistema não está respondendo".into()
            } else {
                "o systemd do usuário não está rodando nesta sessão (é comum em contêiner ou WSL): sem ele não dá para ver nem mexer nos serviços".into()
            });
        }
        let files = capture(&s(&["systemctl", scope, "list-unit-files", "--type=service", "--no-legend", "--no-pager", "--plain"]), 15);
        let units = capture(&s(&["systemctl", scope, "list-units", "--type=service", "--all", "--no-legend", "--no-pager", "--plain"]), 15);
        let (Some(files), Some(units)) = (files, units) else {
            return Err(if system { "não deu para ler os serviços do sistema".into() } else { "não deu para falar com o systemd do usuário (sessão sem systemd --user?)".into() });
        };
        if files.trim().is_empty() && units.trim().is_empty() && !system {
            return Err("não deu para falar com o systemd do usuário (sessão sem systemd --user?)".into());
        }
        Ok(core::parse_units(&files, &units).into_iter().map(|u| ServiceInfo { hiraku: u.unit.starts_with("hiraku"), unit: u }).collect())
    }

    /// start, stop, restart, enable, disable (só serviços do usuário).
    pub fn service_action(&self, unit: &str, action: &str) -> Result<String, String> {
        if !core::valid_unit(unit) {
            return Err(format!("nome de serviço inválido: {unit}"));
        }
        let home = self.home()?;
        let name = unit.trim_end_matches(".service");
        let (key, value, title, line) = match action {
            "start" | "stop" => {
                let v = if action == "start" { "active" } else { "inactive" };
                (format!("svc|{unit}|active"), v, format!("Serviço {name} {}", if action == "start" { "iniciado" } else { "parado" }), "rodando")
            }
            "enable" | "disable" => {
                let v = if action == "enable" { "enabled" } else { "disabled" };
                (format!("svc|{unit}|enabled"), v, format!("Serviço {name}: {} no login", if action == "enable" { "liga" } else { "não liga" }), "liga no login")
            }
            "restart" => {
                run(&s(&["systemctl", "--user", "restart", unit]))?;
                return Ok(format!("{name} reiniciado"));
            }
            other => return Err(format!("ação desconhecida: {other}")),
        };
        let before = read_key(&key, &home);
        write_key(&key, Some(value), &home)?;
        let after = read_key(&key, &home);
        let yes = |v: &Option<String>| v.as_deref().is_some_and(|x| x == "active" || x == "enabled");
        let say = |b: bool| if b { "sim" } else { "não" };
        self.record_one(&title, format!("Serviço {name} · {line}: {} → {}", say(yes(&before)), say(yes(&after))), key, before, after)?;
        Ok(title)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gnome_setting_is_consistent() {
        let mut ids = std::collections::BTreeSet::new();
        for g in GNOME {
            assert!(ids.insert(g.id), "id repetido {}", g.id);
            assert!(matches!(g.kind, "choice" | "bool" | "font" | "image"), "{}", g.id);
            if g.kind == "choice" && !matches!(g.id, "gtk_theme" | "icon_theme" | "cursor_theme") {
                assert!(!g.choices.is_empty(), "{} sem opções", g.id);
            }
        }
    }

    #[test]
    fn autostart_round_trip_and_undo() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let key = "autostart|teste.desktop";
        assert_eq!(read_key(key, home), None);
        write_key(key, Some("[Desktop Entry]\nName=Teste\n"), home).unwrap();
        assert_eq!(read_key(key, home).as_deref(), Some("[Desktop Entry]\nName=Teste\n"));
        write_key(key, None, home).unwrap();
        assert_eq!(read_key(key, home), None);
        // apagar o que não existe não é erro
        write_key(key, None, home).unwrap();
        assert!(write_key("nada|x", Some("y"), home).is_err());
    }
}
