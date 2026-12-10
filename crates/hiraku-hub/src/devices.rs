//! Dispositivos: telas, perfil de energia, áudio, mouse de jogo (ratbag/Piper) e RGB
//! (OpenRGB). Conversa com as ferramentas especializadas; não implementa protocolo de
//! hardware. Energia, mouse, touchpad e teclado do GNOME ficam no `desktop.rs` (mesma
//! máquina de gsettings, com desfazer).
//!
//! Telas: mudar resolução pode deixar a tela preta. Por isso `display_apply` não grava
//! no Histórico: a tela pergunta "manter?" e, sem resposta em 15 s, volta sozinha com o
//! `before` que ele devolveu. Só `display_confirm` registra (aí dá para desfazer depois).

use std::path::PathBuf;
use std::process::{Command, Stdio};

use hiraku_core::devices::{self as core, AudioDev, Display, PowerProfiles, RgbDevice};
use hiraku_core::history::{History, SystemChange};
use serde::Serialize;

use crate::apps::capture;
use crate::services::Services;

fn s(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|x| x.to_string()).collect()
}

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
        let msg = err.trim().lines().last().unwrap_or("").to_string();
        Err(format!(
            "`{}` falhou{}",
            argv.join(" "),
            if msg.is_empty() {
                String::new()
            } else {
                format!(": {msg}")
            }
        ))
    }
}

fn has(cmd: &str) -> bool {
    hiraku_core::env::command_exists(cmd)
}

#[derive(Debug, Clone, Serialize)]
pub struct Displays {
    /// "kscreen", "xrandr", "gnome-wayland" ou "" (nenhum jeito de ler).
    pub backend: String,
    pub can_change: bool,
    pub note: Option<String>,
    pub displays: Vec<Display>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Audio {
    pub available: bool,
    pub outputs: Vec<AudioDev>,
    pub inputs: Vec<AudioDev>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Mouse {
    pub id: String,
    pub name: String,
    pub dpi: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Rgb {
    pub installed: bool,
    pub devices: Vec<RgbDevice>,
    pub profiles: Vec<String>,
    pub note: Option<String>,
}

fn backend() -> &'static str {
    let de = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_uppercase();
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland");
    if de.contains("KDE") && has("kscreen-doctor") {
        "kscreen"
    } else if !wayland && std::env::var_os("DISPLAY").is_some() && has("xrandr") {
        "xrandr"
    } else if wayland && de.contains("GNOME") {
        "gnome-wayland"
    } else if wayland {
        "wayland"
    } else {
        ""
    }
}

/// Telas conectadas pelo /sys (só leitura: nome e resolução preferida pelo EDID).
fn drm_displays() -> Vec<Display> {
    let Ok(rd) = std::fs::read_dir("/sys/class/drm") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    dirs.sort();
    for d in dirs {
        let name = d
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let Some((_, conn)) = name.split_once('-') else {
            continue;
        };
        if std::fs::read_to_string(d.join("status"))
            .map(|s| s.trim() != "connected")
            .unwrap_or(true)
        {
            continue;
        }
        let modes: Vec<core::Mode> = std::fs::read_to_string(d.join("modes"))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| {
                let (w, h) = l.trim().split_once('x')?;
                Some(core::Mode {
                    width: w.parse().ok()?,
                    height: h.trim_end_matches('i').parse().ok()?,
                    rates: Vec::new(),
                    preferred: false,
                    ids: Vec::new(),
                })
            })
            .fold(Vec::new(), |mut acc: Vec<core::Mode>, m| {
                if !acc
                    .iter()
                    .any(|x| x.width == m.width && x.height == m.height)
                {
                    acc.push(m);
                }
                acc
            });
        let (w, h) = modes.first().map_or((0, 0), |m| (m.width, m.height));
        let enabled =
            std::fs::read_to_string(d.join("enabled")).is_ok_and(|s| s.trim() == "enabled");
        out.push(Display {
            name: conn.to_string(),
            connected: true,
            enabled,
            primary: false,
            width: w,
            height: h,
            x: 0,
            y: 0,
            rotation: "normal".into(),
            refresh: 0.0,
            scale: None,
            modes,
        });
    }
    out
}

/// O estado de uma tela agora (para o desfazer do Histórico).
pub(crate) fn read_display_key(backend: &str, output: &str) -> Option<String> {
    let list = match backend {
        "xrandr" => core::parse_xrandr(&capture(&s(&["xrandr", "--query"]), 10)?),
        "kscreen" => core::parse_kscreen(&capture(&s(&["kscreen-doctor", "-j"]), 10)?).ok()?,
        _ => return None,
    };
    list.into_iter()
        .find(|d| d.name == output)
        .map(|d| d.spec())
}

pub(crate) fn write_display_key(
    backend: &str,
    output: &str,
    spec: Option<&str>,
) -> Result<(), String> {
    let w = spec
        .and_then(core::parse_spec)
        .ok_or("configuração de tela inválida")?;
    match backend {
        "xrandr" => run(&core::xrandr_command(output, &w, false)),
        "kscreen" => run(&core::kscreen_command(output, &w)),
        _ => Err("este jeito de mudar a tela não é suportado".into()),
    }
}

/// Tudo da aba Dispositivos de uma vez.
#[derive(Debug, Clone, Serialize)]
pub struct DevicesOverview {
    pub displays: Displays,
    pub power: Option<PowerProfiles>,
    /// Energia, mouse, touchpad e teclado do GNOME (com desfazer).
    pub settings: Vec<crate::desktop::DesktopSetting>,
    pub audio: Audio,
    /// None = sem o ratbagctl (Piper).
    pub mice: Option<Vec<Mouse>>,
    pub rgb: Rgb,
    /// A cor de destaque do tema global em uso (para o RGB combinar).
    pub theme_color: Option<String>,
}

impl Services {
    pub fn devices_overview(&self) -> DevicesOverview {
        DevicesOverview {
            displays: self.displays(),
            power: self.power_profiles(),
            settings: self.device_settings(),
            audio: self.audio(),
            mice: self.mice(),
            rgb: self.rgb(),
            theme_color: self
                .global_themes()
                .into_iter()
                .find(|t| t.current)
                .map(|t| t.tmux[0].clone()),
        }
    }

    pub fn displays(&self) -> Displays {
        let b = backend();
        let (displays, can_change, note) = match b {
            "xrandr" => match capture(&s(&["xrandr", "--query"]), 10) {
                Some(t) => (core::parse_xrandr(&t), true, None),
                None => (Vec::new(), false, Some("O xrandr não respondeu.".to_string())),
            },
            "kscreen" => match capture(&s(&["kscreen-doctor", "-j"]), 10).map(|t| core::parse_kscreen(&t)) {
                Some(Ok(d)) => (d, true, None),
                Some(Err(e)) => (Vec::new(), false, Some(e)),
                None => (Vec::new(), false, Some("O kscreen-doctor não respondeu.".to_string())),
            },
            "gnome-wayland" => (
                drm_displays(),
                false,
                Some("No GNOME com Wayland, só o próprio GNOME muda as telas: use Configurações › Telas (ele também pergunta se quer manter). Aqui dá para ver o que está conectado.".into()),
            ),
            _ => (drm_displays(), false, Some("Não achei um jeito de mudar as telas nesta sessão (xrandr no X11, kscreen-doctor no KDE). Aqui dá para ver o que está conectado.".into())),
        };
        Displays {
            backend: b.to_string(),
            can_change,
            note,
            displays: displays.into_iter().filter(|d| d.connected).collect(),
        }
    }

    /// Aplica e devolve o estado de antes (para voltar se não confirmar). Não registra.
    pub fn display_apply(&self, output: &str, spec: &str) -> Result<String, String> {
        if !core::valid_output(output) {
            return Err(format!("tela inválida: {output}"));
        }
        let b = backend();
        let cur = self.displays();
        let d = cur
            .displays
            .iter()
            .find(|d| d.name == output)
            .ok_or_else(|| format!("{output} não está conectada"))?;
        let w = core::parse_spec(spec).ok_or("configuração de tela inválida")?;
        if w.on
            && !d.modes.iter().any(|m| {
                m.width == w.width
                    && m.height == w.height
                    && (m.rates.is_empty() || m.rates.iter().any(|r| (r - w.rate).abs() < 0.6))
            })
        {
            return Err(format!(
                "{output} não tem o modo {}x{} a {:.0} Hz",
                w.width, w.height, w.rate
            ));
        }
        if !w.on && cur.displays.iter().filter(|x| x.enabled).count() <= 1 {
            return Err("essa é a única tela ligada: desligar deixaria tudo apagado".into());
        }
        let before = d.spec();
        write_display_key(b, output, Some(spec))?;
        Ok(before)
    }

    /// Confirma a mudança (fica no Histórico, com Desfazer).
    pub fn display_confirm(&self, output: &str, before: &str, after: &str) -> Result<(), String> {
        if !core::valid_output(output)
            || core::parse_spec(before).is_none()
            || core::parse_spec(after).is_none()
        {
            return Err("configuração de tela inválida".into());
        }
        let b = backend();
        let pretty = |sp: &str| match core::parse_spec(sp) {
            Some(w) if w.on => format!(
                "{}x{} a {:.0} Hz{}{}",
                w.width,
                w.height,
                w.rate,
                if w.rotation != "normal" {
                    format!(", {}", w.rotation)
                } else {
                    String::new()
                },
                w.scale.map_or(String::new(), |s| format!(", escala {s}"))
            ),
            _ => "desligada".into(),
        };
        History::new(&self.state_dir)
            .record_system(
                &format!("Tela {output}: {}", pretty(after)),
                vec![format!(
                    "Tela · {output}: {} → {}",
                    pretty(before),
                    pretty(after)
                )],
                vec![SystemChange {
                    key: format!("display|{b}|{output}"),
                    before: Some(before.into()),
                    after: Some(after.into()),
                }],
                &self.origin,
                None,
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Volta sem registrar (o "não confirmou em 15 s").
    pub fn display_revert(&self, output: &str, before: &str) -> Result<(), String> {
        if !core::valid_output(output) {
            return Err(format!("tela inválida: {output}"));
        }
        write_display_key(backend(), output, Some(before))
    }

    // ------------------------------------------------------------------ energia

    pub fn power_profiles(&self) -> Option<PowerProfiles> {
        if !has("powerprofilesctl") {
            return None;
        }
        capture(&s(&["powerprofilesctl", "list"]), 10)
            .map(|t| core::parse_power_profiles(&t))
            .filter(|p| !p.profiles.is_empty())
    }

    pub fn power_set(&self, profile: &str) -> Result<String, String> {
        let p = self
            .power_profiles()
            .ok_or("o power-profiles-daemon não está rodando")?;
        if !p.profiles.iter().any(|x| x == profile) {
            return Err(format!("perfil desconhecido: {profile}"));
        }
        let home = self.env.home.clone().unwrap_or_default();
        let key = "power|profile".to_string();
        let before = crate::desktop::read_key(&key, &home);
        run(&s(&["powerprofilesctl", "set", profile]))?;
        let after = crate::desktop::read_key(&key, &home);
        let name = |p: &str| {
            match p {
                "performance" => "Desempenho",
                "balanced" => "Equilibrado",
                "power-saver" => "Economia",
                o => o,
            }
            .to_string()
        };
        History::new(&self.state_dir)
            .record_system(
                &format!("Energia: {}", name(profile)),
                vec![format!(
                    "Energia · Perfil: {} → {}",
                    before.as_deref().map(name).unwrap_or_default(),
                    name(profile)
                )],
                vec![SystemChange { key, before, after }],
                &self.origin,
                None,
            )
            .map_err(|e| e.to_string())?;
        Ok(format!("Perfil de energia: {}", name(profile)))
    }

    // ------------------------------------------------------------------ áudio

    pub fn audio(&self) -> Audio {
        if !has("pactl") {
            return Audio { available: false, outputs: Vec::new(), inputs: Vec::new(), note: Some("Sem o pactl (PulseAudio ou PipeWire com pipewire-pulse) não dá para ver o áudio daqui.".into()) };
        }
        let get = |what: &str, default_cmd: &str| -> Result<Vec<AudioDev>, String> {
            let def = capture(&s(&["pactl", default_cmd]), 5).unwrap_or_default();
            let json = capture(&s(&["pactl", "-f", "json", "list", what]), 10)
                .filter(|t| t.trim_start().starts_with('['))
                .ok_or("O servidor de áudio não respondeu (PulseAudio ou PipeWire).")?;
            core::parse_pactl(&json, &def)
        };
        match (
            get("sinks", "get-default-sink"),
            get("sources", "get-default-source"),
        ) {
            (Ok(outputs), Ok(inputs)) => Audio {
                available: true,
                outputs,
                inputs,
                note: None,
            },
            (Err(e), _) | (_, Err(e)) => Audio {
                available: false,
                outputs: Vec::new(),
                inputs: Vec::new(),
                note: Some(e),
            },
        }
    }

    /// what: "output" | "input"; action: "default" | "volume" | "mute"
    pub fn audio_set(
        &self,
        what: &str,
        name: &str,
        action: &str,
        value: u32,
    ) -> Result<(), String> {
        if !core::valid_audio(name) {
            return Err("dispositivo de áudio inválido".into());
        }
        let kind = match what {
            "output" => "sink",
            "input" => "source",
            _ => return Err("use output ou input".into()),
        };
        match action {
            "default" => run(&s(&["pactl", &format!("set-default-{kind}"), name])),
            "volume" => run(&s(&[
                "pactl",
                &format!("set-{kind}-volume"),
                name,
                &format!("{}%", value.min(150)),
            ])),
            "mute" => run(&s(&[
                "pactl",
                &format!("set-{kind}-mute"),
                name,
                if value > 0 { "1" } else { "0" },
            ])),
            _ => Err(format!("ação desconhecida: {action}")),
        }
    }

    // ------------------------------------------------------------------ mouse de jogo e RGB

    /// Mouses com DPI ajustável (pelo libratbag, o mesmo do Piper).
    pub fn mice(&self) -> Option<Vec<Mouse>> {
        if !has("ratbagctl") {
            return None;
        }
        let list = capture(&s(&["ratbagctl", "list"]), 10)
            .map(|t| core::parse_ratbag_list(&t))
            .unwrap_or_default();
        Some(
            list.into_iter()
                .map(|(id, name)| Mouse {
                    dpi: capture(&s(&["ratbagctl", &id, "dpi", "get"]), 10)
                        .and_then(|t| core::parse_ratbag_dpi(&t)),
                    id,
                    name,
                })
                .collect(),
        )
    }

    pub fn mouse_dpi(&self, id: &str, dpi: u32) -> Result<String, String> {
        if !(100..=32000).contains(&dpi)
            || id.is_empty()
            || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err("DPI entre 100 e 32000".into());
        }
        run(&s(&["ratbagctl", id, "dpi", "set", &dpi.to_string()]))?;
        Ok(format!("DPI: {dpi}"))
    }

    pub fn rgb(&self) -> Rgb {
        if !has("openrgb") {
            return Rgb { installed: false, devices: Vec::new(), profiles: Vec::new(), note: Some("Instale o OpenRGB (página Apps) para controlar a iluminação de placa-mãe, memória, teclado, mouse e ventoinhas.".into()) };
        }
        let devices = capture(&s(&["openrgb", "--noautoconnect", "--list-devices"]), 30)
            .map(|t| core::parse_openrgb(&t))
            .unwrap_or_default();
        let dir = self
            .env
            .home
            .clone()
            .unwrap_or_default()
            .join(".config/OpenRGB");
        let mut profiles: Vec<String> = std::fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        e.file_name()
                            .to_string_lossy()
                            .strip_suffix(".orp")
                            .map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        profiles.sort();
        let note = devices.is_empty().then(|| "O OpenRGB não achou dispositivos. Muitos precisam das regras de udev dele e do módulo i2c (veja a página do OpenRGB).".to_string());
        Rgb {
            installed: true,
            devices,
            profiles,
            note,
        }
    }

    /// Uma cor fixa em um dispositivo (ou em todos, com `device = None`).
    pub fn rgb_color(&self, device: Option<u32>, color: &str) -> Result<String, String> {
        let hex = core::hex_color(color).ok_or("cor inválida (use #RRGGBB)")?;
        let mut argv = s(&["openrgb", "--noautoconnect"]);
        if let Some(d) = device {
            argv.extend(["--device".to_string(), d.to_string()]);
        }
        argv.extend(s(&["--mode", "static", "--color", &hex]));
        run(&argv)?;
        Ok(format!("Iluminação em #{hex}"))
    }

    pub fn rgb_profile(&self, name: &str) -> Result<String, String> {
        if name.is_empty() || name.contains('/') || name.starts_with('-') {
            return Err("perfil inválido".into());
        }
        run(&s(&["openrgb", "--noautoconnect", "--profile", name]))?;
        Ok(format!("Perfil de iluminação «{name}» carregado"))
    }
}
