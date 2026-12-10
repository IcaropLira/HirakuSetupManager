//! Dispositivos: a parte pura de ler e montar comandos para telas (`xrandr`,
//! `kscreen-doctor`), perfis de energia (`powerprofilesctl`), áudio (`pactl`), mouses
//! de jogo (`ratbagctl`, o motor do Piper) e RGB (`openrgb`). Não implementa protocolo de
//! hardware nenhum: conversa com as ferramentas especializadas.

use serde::{Deserialize, Serialize};

// ------------------------------------------------------------------ telas

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    /// Taxas de atualização disponíveis nesse tamanho (Hz).
    pub rates: Vec<f32>,
    pub preferred: bool,
    /// Id do modo no kscreen (no xrandr fica vazio).
    #[serde(default)]
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Display {
    pub name: String,
    pub connected: bool,
    pub enabled: bool,
    pub primary: bool,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    /// normal, left, inverted, right
    pub rotation: String,
    pub refresh: f32,
    /// Escala (só onde a ferramenta dá: kscreen).
    pub scale: Option<f32>,
    pub modes: Vec<Mode>,
}

impl Display {
    /// O estado que dá para gravar e voltar: "1920x1080@60.00|normal|0,0|1.25|on".
    pub fn spec(&self) -> String {
        if !self.enabled {
            return "off".into();
        }
        format!(
            "{}x{}@{:.2}|{}|{},{}|{}|on",
            self.width,
            self.height,
            self.refresh,
            self.rotation,
            self.x,
            self.y,
            self.scale.map_or(String::new(), |s| format!("{s}"))
        )
    }
}

/// Uma configuração pedida para uma tela (mesmo formato do `spec`).
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub on: bool,
    pub width: u32,
    pub height: u32,
    pub rate: f32,
    pub rotation: String,
    pub x: i32,
    pub y: i32,
    pub scale: Option<f32>,
}

pub fn parse_spec(spec: &str) -> Option<Want> {
    if spec == "off" {
        return Some(Want {
            on: false,
            width: 0,
            height: 0,
            rate: 0.0,
            rotation: "normal".into(),
            x: 0,
            y: 0,
            scale: None,
        });
    }
    let p: Vec<&str> = spec.split('|').collect();
    let (size, rate) = p.first()?.split_once('@')?;
    let (w, h) = size.split_once('x')?;
    let (x, y) = p.get(2)?.split_once(',')?;
    let rotation = p.get(1)?.to_string();
    if !["normal", "left", "inverted", "right"].contains(&rotation.as_str()) {
        return None;
    }
    Some(Want {
        on: true,
        width: w.parse().ok()?,
        height: h.parse().ok()?,
        rate: rate.parse().ok()?,
        rotation,
        x: x.parse().ok()?,
        y: y.parse().ok()?,
        scale: p
            .get(3)
            .filter(|s| !s.is_empty())
            .and_then(|s| s.parse().ok())
            .filter(|s: &f32| (0.5..=4.0).contains(s)),
    })
}

/// Nome de saída de vídeo aceitável ("HDMI-1", "eDP-1", "DP-2-1").
pub fn valid_output(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 40
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// `xrandr --query`
pub fn parse_xrandr(text: &str) -> Vec<Display> {
    let mut out: Vec<Display> = Vec::new();
    for l in text.lines() {
        if l.starts_with("Screen ") {
            continue;
        }
        if !l.starts_with(' ') {
            let w: Vec<&str> = l.split_whitespace().collect();
            if w.len() < 2 {
                continue;
            }
            let connected = w[1] == "connected";
            let primary = w.get(2) == Some(&"primary");
            let geo_i = if primary { 3 } else { 2 };
            // "1920x1080+0+0" (ligada) ou "(normal left ...)" (desligada)
            let (mut width, mut height, mut x, mut y, mut enabled) = (0, 0, 0, 0, false);
            let mut rotation = "normal".to_string();
            if let Some(g) = w.get(geo_i).filter(|g| g.contains('x') && g.contains('+')) {
                let mut it = g.split(['x', '+']);
                width = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                height = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                x = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                y = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                enabled = true;
                if let Some(r) = w
                    .get(geo_i + 1)
                    .filter(|r| ["left", "right", "inverted"].contains(r))
                {
                    rotation = r.to_string();
                }
            }
            out.push(Display {
                name: w[0].into(),
                connected,
                enabled,
                primary,
                width,
                height,
                x,
                y,
                rotation,
                refresh: 0.0,
                scale: None,
                modes: Vec::new(),
            });
        } else if let Some(d) = out.last_mut() {
            // "   1920x1080     60.00*+  50.00    59.94"
            let mut w = l.split_whitespace();
            let Some(size) = w.next() else { continue };
            let Some((mw, mh)) = size.split_once('x') else {
                continue;
            };
            let (Ok(mw), Ok(mh)) = (mw.parse::<u32>(), mh.trim_end_matches('i').parse::<u32>())
            else {
                continue;
            };
            let mut mode = Mode {
                width: mw,
                height: mh,
                rates: Vec::new(),
                preferred: false,
                ids: Vec::new(),
            };
            for r in w {
                let current = r.contains('*');
                mode.preferred |= r.contains('+');
                if let Ok(v) = r.trim_end_matches(['*', '+']).parse::<f32>() {
                    mode.rates.push(v);
                    if current {
                        d.refresh = v;
                    }
                }
            }
            if !d.modes.iter().any(|m| m.width == mw && m.height == mh) {
                d.modes.push(mode);
            }
        }
    }
    out
}

/// `xrandr` para deixar uma tela como pedido.
pub fn xrandr_command(output: &str, w: &Want, primary: bool) -> Vec<String> {
    let mut v: Vec<String> = vec!["xrandr".into(), "--output".into(), output.into()];
    if !w.on {
        v.push("--off".into());
        return v;
    }
    v.extend([
        "--mode".into(),
        format!("{}x{}", w.width, w.height),
        "--rate".into(),
        format!("{:.2}", w.rate),
        "--rotate".into(),
        w.rotation.clone(),
        "--pos".into(),
        format!("{}x{}", w.x, w.y),
    ]);
    if primary {
        v.push("--primary".into());
    }
    v
}

#[derive(Deserialize)]
struct KsRoot {
    outputs: Vec<KsOut>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KsOut {
    name: String,
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    connected: bool,
    #[serde(default)]
    priority: u32,
    #[serde(default)]
    current_mode_id: String,
    #[serde(default)]
    preferred_modes: Vec<String>,
    #[serde(default)]
    modes: Vec<KsMode>,
    pos: Option<KsPos>,
    #[serde(default)]
    rotation: u32,
    scale: Option<f32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KsMode {
    id: String,
    refresh_rate: f32,
    size: KsSize,
}
#[derive(Deserialize)]
struct KsSize {
    width: u32,
    height: u32,
}
#[derive(Deserialize)]
struct KsPos {
    x: i32,
    y: i32,
}

/// `kscreen-doctor -j` (KDE, X11 ou Wayland)
pub fn parse_kscreen(json: &str) -> Result<Vec<Display>, String> {
    let root: KsRoot = serde_json::from_str(json)
        .map_err(|e| format!("saída do kscreen-doctor inesperada: {e}"))?;
    Ok(root
        .outputs
        .into_iter()
        .map(|o| {
            let cur = o.modes.iter().find(|m| m.id == o.current_mode_id);
            let mut modes: Vec<Mode> = Vec::new();
            for m in &o.modes {
                let pref = o.preferred_modes.contains(&m.id);
                match modes
                    .iter_mut()
                    .find(|x| x.width == m.size.width && x.height == m.size.height)
                {
                    Some(x) => {
                        x.rates.push(m.refresh_rate);
                        x.ids.push(m.id.clone());
                        x.preferred |= pref;
                    }
                    None => modes.push(Mode {
                        width: m.size.width,
                        height: m.size.height,
                        rates: vec![m.refresh_rate],
                        preferred: pref,
                        ids: vec![m.id.clone()],
                    }),
                }
            }
            modes.sort_by_key(|m| std::cmp::Reverse(m.width * m.height));
            Display {
                name: o.name,
                connected: o.connected,
                enabled: o.enabled,
                primary: o.priority == 1,
                width: cur.map_or(0, |m| m.size.width),
                height: cur.map_or(0, |m| m.size.height),
                x: o.pos.as_ref().map_or(0, |p| p.x),
                y: o.pos.as_ref().map_or(0, |p| p.y),
                rotation: match o.rotation {
                    2 => "left",
                    4 => "inverted",
                    8 => "right",
                    _ => "normal",
                }
                .into(),
                refresh: cur.map_or(0.0, |m| m.refresh_rate),
                scale: o.scale,
                modes,
            }
        })
        .collect())
}

/// `kscreen-doctor` para deixar uma tela como pedido.
pub fn kscreen_command(output: &str, w: &Want) -> Vec<String> {
    let mut v = vec!["kscreen-doctor".to_string()];
    if !w.on {
        v.push(format!("output.{output}.disable"));
        return v;
    }
    v.push(format!("output.{output}.enable"));
    v.push(format!(
        "output.{output}.mode.{}x{}@{}",
        w.width,
        w.height,
        w.rate.round() as u32
    ));
    v.push(format!("output.{output}.rotation.{}", w.rotation));
    v.push(format!("output.{output}.position.{},{}", w.x, w.y));
    if let Some(s) = w.scale {
        v.push(format!("output.{output}.scale.{s}"));
    }
    v
}

// ------------------------------------------------------------------ energia

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PowerProfiles {
    pub profiles: Vec<String>,
    pub current: Option<String>,
    /// Motivo de um perfil estar limitado (ex.: notebook quente, "lap-detected").
    pub degraded: Option<String>,
}

/// `powerprofilesctl list`
pub fn parse_power_profiles(text: &str) -> PowerProfiles {
    let mut p = PowerProfiles {
        profiles: Vec::new(),
        current: None,
        degraded: None,
    };
    for l in text.lines() {
        let t = l.trim();
        if let Some(name) = t
            .trim_start_matches("* ")
            .strip_suffix(':')
            .filter(|n| !n.contains(' ') && !n.is_empty() && !l.starts_with("    "))
        {
            p.profiles.push(name.to_string());
            if t.starts_with("* ") {
                p.current = Some(name.to_string());
            }
        } else if let Some(v) = t
            .strip_prefix("Degraded:")
            .map(str::trim)
            .filter(|v| *v != "no")
        {
            p.degraded = Some(v.to_string());
        }
    }
    p
}

// ------------------------------------------------------------------ áudio

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AudioDev {
    pub name: String,
    pub description: String,
    /// Volume em % (o do primeiro canal).
    pub volume: u32,
    pub mute: bool,
    pub default: bool,
}

#[derive(Deserialize)]
struct PaDev {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    mute: bool,
    #[serde(default)]
    volume: serde_json::Value,
    #[serde(default)]
    monitor_of_sink: Option<String>,
}

/// `pactl -f json list sinks` / `list sources` (sem os "monitor" das saídas).
pub fn parse_pactl(json: &str, default: &str) -> Result<Vec<AudioDev>, String> {
    let list: Vec<PaDev> =
        serde_json::from_str(json).map_err(|e| format!("saída do pactl inesperada: {e}"))?;
    Ok(list
        .into_iter()
        .filter(|d| {
            d.monitor_of_sink.as_deref().is_none_or(|m| m == "n/a") && !d.name.ends_with(".monitor")
        })
        .map(|d| {
            let volume = d
                .volume
                .as_object()
                .and_then(|o| o.values().next())
                .and_then(|c| c.get("value_percent"))
                .and_then(|v| v.as_str())
                .and_then(|v| v.trim_end_matches('%').trim().parse().ok())
                .unwrap_or(0);
            AudioDev {
                default: d.name == default.trim(),
                name: d.name,
                description: d.description,
                volume,
                mute: d.mute,
            }
        })
        .collect())
}

/// Nome de dispositivo de áudio aceitável ("alsa_output.pci-0000_00_1f.3.analog-stereo").
pub fn valid_audio(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 200
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '@'))
}

// ------------------------------------------------------------------ mouse (ratbag) e RGB

/// `ratbagctl list`: (id, nome) — "hollering-marmot:       Logitech G403 Prodigy"
pub fn parse_ratbag_list(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let (id, name) = l.split_once(':')?;
            let id = id.trim();
            (!id.is_empty() && !id.contains(' ')).then(|| (id.to_string(), name.trim().to_string()))
        })
        .collect()
}

/// `ratbagctl <dev> dpi get`: "1600dpi" (ou "1600@1000.000 dpi")
pub fn parse_ratbag_dpi(text: &str) -> Option<u32> {
    text.split(|c: char| !c.is_ascii_digit())
        .find(|s| !s.is_empty())?
        .parse()
        .ok()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RgbDevice {
    pub id: u32,
    pub name: String,
    pub kind: String,
    pub modes: Vec<String>,
    pub mode: Option<String>,
}

/// `openrgb --list-devices`
pub fn parse_openrgb(text: &str) -> Vec<RgbDevice> {
    let mut out: Vec<RgbDevice> = Vec::new();
    for l in text.lines() {
        if let Some((id, name)) = l
            .split_once(": ")
            .filter(|(id, _)| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
        {
            out.push(RgbDevice {
                id: id.parse().unwrap_or(0),
                name: name.trim().into(),
                kind: String::new(),
                modes: Vec::new(),
                mode: None,
            });
        } else if let Some(d) = out.last_mut() {
            let t = l.trim();
            if let Some(v) = t.strip_prefix("Type:") {
                d.kind = v.trim().into();
            } else if let Some(v) = t.strip_prefix("Modes:") {
                for m in v.split_whitespace() {
                    let clean = m.trim_matches(['[', ']']).to_string();
                    if m.starts_with('[') {
                        d.mode = Some(clean.clone());
                    }
                    d.modes.push(clean);
                }
            }
        }
    }
    out
}

/// "#c2577f" / "c2577f" -> "C2577F" (o que o openrgb aceita).
pub fn hex_color(c: &str) -> Option<String> {
    let h = c.trim().trim_start_matches('#');
    (h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit())).then(|| h.to_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    const XRANDR: &str = "Screen 0: minimum 8 x 8, current 3286 x 1366, maximum 32767 x 32767
HDMI-1 connected primary 1920x1080+0+0 (normal left inverted right x axis y axis) 527mm x 296mm
   1920x1080     60.00*+  50.00    59.94
   1280x720      60.00    50.00
eDP-1 connected 768x1366+1920+0 left (normal left inverted right x axis y axis) 309mm x 174mm
   1366x768      60.06*+
DP-1 disconnected (normal left inverted right x axis y axis)
HDMI-2 connected (normal left inverted right x axis y axis)
   1920x1080     60.00 +
";

    #[test]
    fn xrandr_read_and_write() {
        let d = parse_xrandr(XRANDR);
        assert_eq!(d.len(), 4);
        assert!(d[0].primary && d[0].enabled && d[0].refresh == 60.0);
        assert_eq!(d[0].modes.len(), 2);
        assert!(d[0].modes[0].preferred && d[0].modes[0].rates == [60.0, 50.0, 59.94]);
        assert_eq!((d[1].rotation.as_str(), d[1].x), ("left", 1920));
        assert!(!d[2].connected && !d[3].enabled && d[3].connected);
        assert_eq!(d[0].spec(), "1920x1080@60.00|normal|0,0||on");
        let w = parse_spec("1280x720@50.00|inverted|0,0||on").unwrap();
        assert_eq!(xrandr_command("HDMI-1", &w, true).join(" "), "xrandr --output HDMI-1 --mode 1280x720 --rate 50.00 --rotate inverted --pos 0x0 --primary");
        assert_eq!(
            xrandr_command("HDMI-2", &parse_spec("off").unwrap(), false).join(" "),
            "xrandr --output HDMI-2 --off"
        );
        assert!(parse_spec("1x1@60|sideways|0,0||on").is_none());
        assert!(valid_output("DP-2-1") && !valid_output("--off") && !valid_output("a b"));
    }

    #[test]
    fn kscreen_read_and_write() {
        let j = r#"{"outputs":[{"name":"eDP-1","enabled":true,"connected":true,"priority":1,"currentModeId":"2",
          "preferredModes":["1"],"modes":[{"id":"1","name":"2560x1600@165","refreshRate":165.0,"size":{"width":2560,"height":1600}},
          {"id":"2","name":"2560x1600@60","refreshRate":60.0,"size":{"width":2560,"height":1600}},
          {"id":"3","name":"1920x1200@60","refreshRate":60.0,"size":{"width":1920,"height":1200}}],
          "pos":{"x":0,"y":0},"rotation":1,"scale":1.5},
          {"name":"HDMI-A-1","enabled":false,"connected":true,"priority":0,"currentModeId":"","modes":[],"rotation":8}]}"#;
        let d = parse_kscreen(j).unwrap();
        assert_eq!(
            (d[0].width, d[0].refresh, d[0].scale),
            (2560, 60.0, Some(1.5))
        );
        assert_eq!(d[0].modes[0].rates, [165.0, 60.0]);
        assert!(d[0].modes[0].preferred && d[0].primary);
        assert_eq!(d[0].spec(), "2560x1600@60.00|normal|0,0|1.5|on");
        assert_eq!(d[1].spec(), "off");
        let w = parse_spec("2560x1600@165.00|normal|0,0|1.25|on").unwrap();
        assert_eq!(kscreen_command("eDP-1", &w).join(" "), "kscreen-doctor output.eDP-1.enable output.eDP-1.mode.2560x1600@165 output.eDP-1.rotation.normal output.eDP-1.position.0,0 output.eDP-1.scale.1.25");
    }

    #[test]
    fn power_audio_ratbag_rgb() {
        let pp = parse_power_profiles("  performance:\n    CpuDriver:\tamd_pstate\n    Degraded:   lap-detected\n\n* balanced:\n    CpuDriver:\tamd_pstate\n    PlatformDriver:\tplatform_profile\n\n  power-saver:\n    CpuDriver:\tamd_pstate\n");
        assert_eq!(pp.profiles, ["performance", "balanced", "power-saver"]);
        assert_eq!(
            (pp.current.as_deref(), pp.degraded.as_deref()),
            (Some("balanced"), Some("lap-detected"))
        );

        let sinks = r#"[{"index":55,"name":"alsa_output.pci-0000_00_1f.3.analog-stereo","description":"Áudio interno","mute":false,
          "volume":{"front-left":{"value":42598,"value_percent":"65%","db":"-11.23 dB"},"front-right":{"value":42598,"value_percent":"65%","db":"-11.23 dB"}}},
          {"index":56,"name":"bluez_output.00_1B_66.1","description":"Fone","mute":true,"volume":{"mono":{"value_percent":"100%"}}}]"#;
        let s = parse_pactl(sinks, "bluez_output.00_1B_66.1\n").unwrap();
        assert_eq!(
            (s[0].volume, s[0].default, s[1].default, s[1].mute),
            (65, false, true, true)
        );
        let srcs = r#"[{"name":"alsa_output.x.monitor","description":"Monitor","monitor_of_sink":"alsa_output.x","volume":{}},
          {"name":"alsa_input.x","description":"Microfone","monitor_of_sink":"n/a","volume":{"front-left":{"value_percent":"80%"}}}]"#;
        let m = parse_pactl(srcs, "alsa_input.x").unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!((m[0].description.as_str(), m[0].volume), ("Microfone", 80));
        assert!(
            valid_audio("alsa_output.pci-0000_00_1f.3.analog-stereo")
                && !valid_audio("-x")
                && !valid_audio("a;b")
        );

        assert_eq!(
            parse_ratbag_list("hollering-marmot:       Logitech G403 Prodigy\n"),
            [(
                "hollering-marmot".to_string(),
                "Logitech G403 Prodigy".to_string()
            )]
        );
        assert_eq!(parse_ratbag_dpi("1600dpi\n"), Some(1600));
        assert_eq!(parse_ratbag_dpi("800@1000.000 dpi"), Some(800));

        let rgb = parse_openrgb("0: Corsair Vengeance Pro RGB\n  Type:           DRAM\n  Modes: [Direct] Static Breathing\n  Zones: 'DRAM'\n1: ASUS ROG Strix B550\n  Type: Motherboard\n  Modes: Direct [Static] Rainbow\n");
        assert_eq!(rgb.len(), 2);
        assert_eq!(
            (rgb[0].kind.as_str(), rgb[0].mode.as_deref()),
            ("DRAM", Some("Direct"))
        );
        assert_eq!(rgb[1].modes, ["Direct", "Static", "Rainbow"]);
        assert_eq!(hex_color("#c2577f").as_deref(), Some("C2577F"));
        assert!(hex_color("red").is_none() && hex_color("#12345").is_none());
    }
}
