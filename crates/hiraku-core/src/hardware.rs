//! Hardware: a parte pura de ler o que o `sysinfo` não cobre: GPU (`nvidia-smi`, sysfs
//! do amdgpu, `lspci`), bateria (`/sys/class/power_supply`, `pmset` no macOS) e
//! ventoinhas (`/sys/class/hwmon`). Quem lê os arquivos e roda os comandos é o
//! `hiraku-hub`; aqui só se entende o texto.

use std::path::Path;

use serde::Serialize;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Gpu {
    pub name: String,
    /// "nvidia", "amd", "intel" ou outro fabricante.
    pub vendor: String,
    /// Uso em %, quando o driver diz.
    pub usage: Option<f32>,
    pub temp: Option<f32>,
    pub mem_used: Option<u64>,
    pub mem_total: Option<u64>,
    /// Consumo em watts.
    pub power: Option<f32>,
}

/// `nvidia-smi --query-gpu=name,utilization.gpu,temperature.gpu,memory.used,memory.total,power.draw --format=csv,noheader,nounits`
pub fn parse_nvidia_smi(text: &str) -> Vec<Gpu> {
    text.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split(',').map(str::trim).collect();
            if c.len() < 5 || c[0].is_empty() {
                return None;
            }
            let num = |s: &str| s.parse::<f32>().ok();
            let mib = |s: &str| s.parse::<u64>().ok().map(|m| m * 1024 * 1024);
            Some(Gpu {
                name: c[0].to_string(),
                vendor: "nvidia".into(),
                usage: num(c[1]),
                temp: num(c[2]),
                mem_used: mib(c[3]),
                mem_total: mib(c[4]),
                power: c.get(5).and_then(|s| num(s)),
            })
        })
        .collect()
}

/// `lspci -mm`: as placas de vídeo (VGA, 3D, Display) como (fabricante, nome).
pub fn parse_lspci_gpus(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            // 00:02.0 "VGA compatible controller" "Intel Corporation" "Alder Lake-P GT2 [Iris Xe Graphics]" -r0c "Lenovo" "..."
            let q: Vec<&str> = l.split('"').collect();
            let class = q.get(1)?;
            if !(class.contains("VGA") || class.contains("3D") || class.contains("Display")) {
                return None;
            }
            let vendor_raw = q.get(3)?.to_string();
            let device = q.get(5)?.to_string();
            let v = vendor_raw.to_lowercase();
            // "Intel Corporation" tem "ati" no meio: a Intel vem antes, e a AMD por nome inteiro
            let vendor = if v.contains("nvidia") {
                "nvidia"
            } else if v.contains("intel") {
                "intel"
            } else if v.contains("advanced micro devices") || v.split(|c: char| !c.is_alphanumeric()).any(|w| w == "amd" || w == "ati") {
                "amd"
            } else {
                &vendor_raw
            };
            // "Alder Lake-P GT2 [Iris Xe Graphics]" -> "Iris Xe Graphics (Alder Lake-P GT2)"
            let name = match (device.find('['), device.rfind(']')) {
                (Some(a), Some(b)) if b > a => format!("{} ({})", &device[a + 1..b], device[..a].trim()),
                _ => device.clone(),
            };
            Some((vendor.to_string(), name))
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Battery {
    pub name: String,
    /// Carga em %.
    pub percent: f32,
    /// "carregando", "descarregando", "cheia", "na tomada".
    pub status: String,
    /// Saúde: capacidade atual / de fábrica, em %.
    pub health: Option<f32>,
    /// Minutos para acabar (descarregando) ou encher (carregando).
    pub minutes: Option<u32>,
    /// Consumo agora, em watts.
    pub power: Option<f32>,
    pub cycles: Option<u32>,
}

fn read_num(dir: &Path, name: &str) -> Option<f64> {
    std::fs::read_to_string(dir.join(name)).ok()?.trim().parse::<f64>().ok()
}

fn status_pt(s: &str) -> String {
    match s.trim().to_lowercase().as_str() {
        "charging" => "carregando",
        "discharging" => "descarregando",
        "full" => "cheia",
        "not charging" => "na tomada",
        _ => "—",
    }
    .to_string()
}

/// Uma bateria de `/sys/class/power_supply/BAT*` (energia em µWh ou carga em µAh).
pub fn read_sys_battery(dir: &Path) -> Option<Battery> {
    if std::fs::read_to_string(dir.join("type")).ok()?.trim() != "Battery" {
        return None;
    }
    let percent = read_num(dir, "capacity")? as f32;
    let status = status_pt(&std::fs::read_to_string(dir.join("status")).unwrap_or_default());
    let (now, full, design, rate) = match read_num(dir, "energy_now") {
        Some(e) => (Some(e), read_num(dir, "energy_full"), read_num(dir, "energy_full_design"), read_num(dir, "power_now")),
        None => (read_num(dir, "charge_now"), read_num(dir, "charge_full"), read_num(dir, "charge_full_design"), read_num(dir, "current_now")),
    };
    let health = match (full, design) {
        (Some(f), Some(d)) if d > 0.0 => Some((f / d * 100.0).min(100.0) as f32),
        _ => None,
    };
    let minutes = match (now, full, rate) {
        (Some(n), _, Some(r)) if r > 0.0 && status == "descarregando" => Some((n / r * 60.0) as u32),
        (Some(n), Some(f), Some(r)) if r > 0.0 && status == "carregando" && f > n => Some(((f - n) / r * 60.0) as u32),
        _ => None,
    };
    // power_now em µW (energia); com carga, watts = corrente × tensão
    let power = match read_num(dir, "power_now") {
        Some(p) => Some((p / 1e6) as f32),
        None => match (read_num(dir, "current_now"), read_num(dir, "voltage_now")) {
            (Some(i), Some(v)) => Some((i * v / 1e12) as f32),
            _ => None,
        },
    }
    .filter(|w| *w > 0.0);
    Some(Battery {
        name: dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        percent,
        status,
        health,
        minutes,
        power,
        cycles: read_num(dir, "cycle_count").map(|c| c as u32).filter(|c| *c > 0),
    })
}

/// `pmset -g batt` (macOS): "-InternalBattery-0 (id=…)<tab>87%; discharging; 4:12 remaining present: true"
pub fn parse_pmset(text: &str) -> Option<Battery> {
    let l = text.lines().find(|l| l.contains("InternalBattery"))?;
    let after = l.split_once('\t').map_or(l, |(_, b)| b);
    let mut parts = after.split(';').map(str::trim);
    let percent = parts.next()?.trim_end_matches('%').parse::<f32>().ok()?;
    let status = match parts.next().unwrap_or("") {
        "charging" => "carregando",
        "discharging" => "descarregando",
        "charged" => "cheia",
        _ => "na tomada",
    }
    .to_string();
    let minutes = parts.next().and_then(|r| {
        let t = r.split_whitespace().next()?;
        let (h, m) = t.split_once(':')?;
        Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?)
    });
    Some(Battery { name: "Bateria".into(), percent, status, minutes, ..Default::default() })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fan {
    pub label: String,
    pub rpm: u32,
}

/// Ventoinhas de um `/sys/class/hwmon/hwmonN` (`fanX_input` e `fanX_label`).
pub fn read_hwmon_fans(dir: &Path) -> Vec<Fan> {
    let chip = std::fs::read_to_string(dir.join("name")).unwrap_or_default().trim().to_string();
    let mut out = Vec::new();
    for i in 1..=12 {
        let Some(rpm) = read_num(dir, &format!("fan{i}_input")) else { continue };
        let label = std::fs::read_to_string(dir.join(format!("fan{i}_label"))).map(|s| s.trim().to_string()).unwrap_or_else(|_| format!("{chip} {i}"));
        out.push(Fan { label, rpm: rpm as u32 });
    }
    out
}

/// Uso e temperatura de uma placa AMD (`/sys/class/drm/cardN/device`).
pub fn read_amdgpu(device: &Path) -> (Option<f32>, Option<f32>, Option<u64>, Option<u64>) {
    let usage = read_num(device, "gpu_busy_percent").map(|v| v as f32);
    let mem_used = read_num(device, "mem_info_vram_used").map(|v| v as u64);
    let mem_total = read_num(device, "mem_info_vram_total").map(|v| v as u64);
    let temp = std::fs::read_dir(device.join("hwmon"))
        .ok()
        .and_then(|rd| rd.flatten().find_map(|e| read_num(&e.path(), "temp1_input")))
        .map(|m| (m / 1000.0) as f32);
    (usage, temp, mem_used, mem_total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvidia_and_lspci() {
        let g = parse_nvidia_smi("NVIDIA GeForce RTX 3060, 12, 47, 812, 12288, 18.40\n");
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].usage, g[0].temp, g[0].power), (Some(12.0), Some(47.0), Some(18.4)));
        assert_eq!(g[0].mem_total, Some(12288 * 1024 * 1024));
        assert_eq!(parse_nvidia_smi("NVIDIA X, [N/A], 40, 100, 200, [N/A]\n")[0].usage, None);
        let l = r#"00:02.0 "VGA compatible controller" "Intel Corporation" "Alder Lake-P GT2 [Iris Xe Graphics]" -r0c "Lenovo" "x"
01:00.0 "3D controller" "NVIDIA Corporation" "GA107M [GeForce RTX 3050 Mobile]" -ra1 "Lenovo" "x"
03:00.0 "VGA compatible controller" "Advanced Micro Devices, Inc. [AMD/ATI]" "Navi 23 [Radeon RX 6600]" -rc7 "" ""
00:1f.3 "Audio device" "Intel Corporation" "Alder Lake PCH-P High Definition Audio Controller" -r01 "" """#;
        let g = parse_lspci_gpus(l);
        assert_eq!(g, [("intel".into(), "Iris Xe Graphics (Alder Lake-P GT2)".into()), ("nvidia".into(), "GeForce RTX 3050 Mobile (GA107M)".into()), ("amd".into(), "Radeon RX 6600 (Navi 23)".into())]);
    }

    #[test]
    fn battery_from_sysfs() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("BAT0");
        std::fs::create_dir_all(&d).unwrap();
        for (k, v) in [("type", "Battery"), ("capacity", "62"), ("status", "Discharging"), ("energy_now", "31000000"), ("energy_full", "50000000"), ("energy_full_design", "57000000"), ("power_now", "8000000"), ("cycle_count", "312")] {
            std::fs::write(d.join(k), format!("{v}\n")).unwrap();
        }
        let b = read_sys_battery(&d).unwrap();
        assert_eq!((b.percent, b.status.as_str(), b.cycles), (62.0, "descarregando", Some(312)));
        assert_eq!(b.minutes, Some(232)); // 31 Wh / 8 W ≈ 3h52
        assert_eq!(b.power, Some(8.0));
        assert!((b.health.unwrap() - 87.7).abs() < 0.1);
        std::fs::write(d.join("type"), "Mains\n").unwrap();
        assert!(read_sys_battery(&d).is_none());
        let m = parse_pmset("Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1234)\t87%; discharging; 4:12 remaining present: true\n").unwrap();
        assert_eq!((m.percent, m.status.as_str(), m.minutes), (87.0, "descarregando", Some(252)));
    }

    #[test]
    fn fans_from_hwmon() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        std::fs::write(d.join("name"), "thinkpad\n").unwrap();
        std::fs::write(d.join("fan1_input"), "2900\n").unwrap();
        std::fs::write(d.join("fan2_input"), "0\n").unwrap();
        std::fs::write(d.join("fan2_label"), "GPU\n").unwrap();
        assert_eq!(read_hwmon_fans(d), [Fan { label: "thinkpad 1".into(), rpm: 2900 }, Fan { label: "GPU".into(), rpm: 0 }]);
    }
}
