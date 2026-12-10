//! Monitoramento de hardware: CPU, memória, discos, temperaturas, ventoinhas, GPU,
//! bateria, rede e os processos que mais consomem. O `HwMonitor` guarda o estado entre
//! uma leitura e outra (uso de CPU e velocidade da rede são medidos no intervalo), então
//! a tela pede uma leitura a cada poucos segundos e ele mede o que mudou.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

use hiraku_core::hardware::{self as core, Battery, Fan, Gpu};
use serde::Serialize;
use sysinfo::{Components, Disks, Networks, Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System, Uid, UpdateKind};

use crate::apps::capture;

#[derive(Debug, Clone, Serialize)]
pub struct CpuInfo {
    pub brand: String,
    pub logical: usize,
    pub physical: Option<usize>,
    /// MHz (média dos núcleos).
    pub freq: u64,
    /// Uso total em %.
    pub usage: f32,
    pub per_core: Vec<f32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemInfo {
    pub total: u64,
    pub used: u64,
    pub available: u64,
    pub swap_total: u64,
    pub swap_used: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiskInfo {
    pub mount: String,
    pub name: String,
    pub fs: String,
    pub total: u64,
    pub free: u64,
    pub removable: bool,
    /// "SSD", "HD" ou "".
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Temp {
    pub label: String,
    pub value: f32,
    pub critical: Option<f32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetInfo {
    pub iface: String,
    /// Bytes por segundo, desde a leitura anterior.
    pub rx_rate: u64,
    pub tx_rate: u64,
    pub rx_total: u64,
    pub tx_total: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    /// % do processador inteiro (não de um núcleo).
    pub cpu: f32,
    /// Bytes de memória.
    pub mem: u64,
    /// É do seu usuário (dá para encerrar daqui).
    pub mine: bool,
}

/// Uma coisa que merece atenção, em uma frase.
#[derive(Debug, Clone, Serialize)]
pub struct Alert {
    /// "warn" ou "err"
    pub level: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HwSnapshot {
    pub host: String,
    pub os: String,
    pub kernel: String,
    /// Segundos ligado.
    pub uptime: u64,
    pub load: Option<[f64; 3]>,
    pub cpu: CpuInfo,
    pub mem: MemInfo,
    pub disks: Vec<DiskInfo>,
    pub temps: Vec<Temp>,
    pub fans: Vec<Fan>,
    pub gpus: Vec<Gpu>,
    pub battery: Option<Battery>,
    pub net: Vec<NetInfo>,
    pub procs: Vec<ProcInfo>,
    pub alerts: Vec<Alert>,
}

pub struct HwMonitor {
    sys: System,
    nets: Option<Networks>,
    comps: Option<Components>,
    disks: Option<Disks>,
    last: Instant,
    me: Option<Uid>,
    /// (fabricante, nome) das placas de vídeo: não muda, lê uma vez.
    gpu_names: Option<Vec<(String, String)>>,
    nvidia: Option<bool>,
}

/// Sistemas de arquivos que não são disco de verdade.
const PSEUDO_FS: &[&str] = &["squashfs", "overlay", "tmpfs", "devtmpfs", "efivarfs", "ramfs", "autofs", "fuse.snapfuse", "nsfs", "proc", "sysfs"];

impl HwMonitor {
    pub fn new() -> Result<Self, String> {
        let mut sys = System::new().map_err(|e| format!("não consegui ler o sistema: {e:?}"))?;
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        refresh_procs(&mut sys, ProcessesToUpdate::All);
        let me = sysinfo::get_current_pid().ok().and_then(|p| sys.process(p)).and_then(|p| p.user_id().cloned());
        Ok(HwMonitor {
            sys,
            nets: Networks::new_with_refreshed_list().ok(),
            comps: Components::new_with_refreshed_list().ok(),
            disks: Disks::new_with_refreshed_list().ok(),
            last: Instant::now(),
            me,
            gpu_names: None,
            nvidia: None,
        })
    }

    /// Uma leitura. O uso de CPU e a rede são medidos desde a leitura anterior (a
    /// primeira, logo depois de `new`, espera o mínimo que o sistema precisa).
    pub fn sample(&mut self) -> HwSnapshot {
        let elapsed = self.last.elapsed();
        if elapsed < sysinfo::MINIMUM_CPU_UPDATE_INTERVAL {
            std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL - elapsed);
        }
        let secs = self.last.elapsed().as_secs_f64().max(0.001);
        self.last = Instant::now();
        self.sys.refresh_cpu_usage();
        self.sys.refresh_cpu_frequency();
        self.sys.refresh_memory();
        refresh_procs(&mut self.sys, ProcessesToUpdate::All);

        let cpus = self.sys.cpus();
        let logical = cpus.len().max(1);
        let cpu = CpuInfo {
            brand: cpus.first().map(|c| c.brand().trim().to_string()).unwrap_or_default(),
            logical,
            physical: System::physical_core_count().ok(),
            freq: if cpus.is_empty() { 0 } else { cpus.iter().map(|c| c.frequency()).sum::<u64>() / cpus.len() as u64 },
            usage: self.sys.global_cpu_usage(),
            per_core: cpus.iter().map(|c| c.usage()).collect(),
        };
        let mem = MemInfo {
            total: self.sys.total_memory(),
            used: self.sys.used_memory(),
            available: self.sys.available_memory(),
            swap_total: self.sys.total_swap(),
            swap_used: self.sys.used_swap(),
        };

        let mut disks = Vec::new();
        if let Some(d) = &mut self.disks {
            d.refresh(true);
            let mut seen = BTreeSet::new();
            for x in d.iter() {
                let fs = x.file_system().to_string_lossy().to_string();
                let mount = x.mount_point().to_string_lossy().to_string();
                let name = x.name().to_string_lossy().to_string();
                // fuse.* são montagens de rede/nuvem (rclone, sshfs...), menos o fuseblk (NTFS/exFAT)
                if x.total_space() == 0 || PSEUDO_FS.contains(&fs.as_str()) || (fs.starts_with("fuse.") && fs != "fuseblk") || mount.starts_with("/snap") || mount.starts_with("/var/lib/docker") || mount.starts_with("/run") {
                    continue;
                }
                // a mesma partição montada em vários lugares (btrfs com subvolumes): uma vez
                if !seen.insert((name.clone(), x.total_space())) {
                    continue;
                }
                let kind = match x.kind() {
                    sysinfo::DiskKind::SSD => "SSD",
                    sysinfo::DiskKind::HDD => "HD",
                    _ => "",
                };
                disks.push(DiskInfo { mount, name, fs, total: x.total_space(), free: x.available_space(), removable: x.is_removable(), kind: kind.into() });
            }
        }

        let mut temps = Vec::new();
        if let Some(c) = &mut self.comps {
            c.refresh(true);
            for x in c.iter() {
                if let Some(v) = x.temperature().filter(|v| *v > 0.0 && *v < 150.0) {
                    temps.push(Temp { label: x.label().to_string(), value: v, critical: x.critical().filter(|c| *c > 0.0 && *c < 150.0) });
                }
            }
            temps.sort_by(|a, b| b.value.total_cmp(&a.value));
            temps.truncate(14);
        }

        let mut net = Vec::new();
        if let Some(n) = &mut self.nets {
            n.refresh(true);
            for (iface, d) in n.iter() {
                let iface = iface.to_string_lossy().to_string();
                if iface == "lo" || iface.starts_with("veth") || iface.starts_with("docker") || iface.starts_with("br-") || (d.total_received() == 0 && d.total_transmitted() == 0) {
                    continue;
                }
                net.push(NetInfo {
                    iface,
                    rx_rate: (d.received() as f64 / secs) as u64,
                    tx_rate: (d.transmitted() as f64 / secs) as u64,
                    rx_total: d.total_received(),
                    tx_total: d.total_transmitted(),
                });
            }
            net.sort_by_key(|n| std::cmp::Reverse(n.rx_total + n.tx_total));
        }

        // os que mais gastam processador e os que mais ocupam memória
        let all: Vec<ProcInfo> = self
            .sys
            .processes()
            .values()
            .filter(|p| p.thread_kind().is_none())
            .map(|p| ProcInfo {
                pid: p.pid().as_u32(),
                name: p.name().to_string_lossy().to_string(),
                cpu: p.cpu_usage() / logical as f32,
                mem: p.memory(),
                mine: self.me.is_some() && p.user_id() == self.me.as_ref(),
            })
            .collect();
        let mut by_cpu = all.clone();
        by_cpu.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
        let mut by_mem = all;
        by_mem.sort_by_key(|p| std::cmp::Reverse(p.mem));
        let mut procs: Vec<ProcInfo> = Vec::new();
        for p in by_cpu.into_iter().take(8).chain(by_mem.into_iter().take(8)) {
            if !procs.iter().any(|x| x.pid == p.pid) {
                procs.push(p);
            }
        }
        procs.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.mem.cmp(&a.mem)));

        let gpus = self.gpus();
        let battery = battery();
        let fans = fans();
        let alerts = alerts(&cpu, &mem, &disks, &temps, battery.as_ref());
        let load = System::load_average().ok().map(|l| [l.one, l.five, l.fifteen]).filter(|l| l.iter().any(|v| *v > 0.0));
        HwSnapshot {
            host: System::host_name().unwrap_or_default(),
            os: System::long_os_version().unwrap_or_default(),
            kernel: System::kernel_version().unwrap_or_default(),
            uptime: System::uptime().unwrap_or(0),
            load,
            cpu,
            mem,
            disks,
            temps,
            fans,
            gpus,
            battery,
            net,
            procs,
            alerts,
        }
    }

    fn gpus(&mut self) -> Vec<Gpu> {
        if self.nvidia.is_none() {
            self.nvidia = Some(hiraku_core::env::command_exists("nvidia-smi"));
        }
        let mut out = Vec::new();
        if self.nvidia == Some(true) {
            let q = ["nvidia-smi", "--query-gpu=name,utilization.gpu,temperature.gpu,memory.used,memory.total,power.draw", "--format=csv,noheader,nounits"];
            if let Some(t) = capture(&q.iter().map(|s| s.to_string()).collect::<Vec<_>>(), 5) {
                out.extend(core::parse_nvidia_smi(&t));
            }
        }
        if self.gpu_names.is_none() {
            self.gpu_names = Some(capture(&["lspci".to_string(), "-mm".to_string()], 5).map(|t| core::parse_lspci_gpus(&t)).unwrap_or_default());
        }
        // AMD: uso e temperatura pelo sysfs
        let mut amd = Vec::new();
        if let Ok(rd) = std::fs::read_dir("/sys/class/drm") {
            let mut cards: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("card") && !n.to_string_lossy().contains('-'))).collect();
            cards.sort();
            for c in cards {
                let dev = c.join("device");
                if std::fs::read_to_string(dev.join("vendor")).is_ok_and(|v| v.trim() == "0x1002") {
                    amd.push(core::read_amdgpu(&dev));
                }
            }
        }
        let mut amd = amd.into_iter();
        for (vendor, name) in self.gpu_names.clone().unwrap_or_default() {
            if vendor == "nvidia" && !out.is_empty() {
                continue; // já veio do nvidia-smi, com mais detalhes
            }
            let mut g = Gpu { name, vendor: vendor.clone(), ..Default::default() };
            if vendor == "amd" {
                if let Some((u, t, mu, mt)) = amd.next() {
                    (g.usage, g.temp, g.mem_used, g.mem_total) = (u, t, mu, mt);
                }
            }
            out.push(g);
        }
        out
    }

    /// Encerra (SIGTERM) um processo do seu usuário. Os de outros usuários, não.
    pub fn kill(&mut self, pid: u32) -> Result<String, String> {
        refresh_procs(&mut self.sys, ProcessesToUpdate::Some(&[Pid::from_u32(pid)]));
        let p = self.sys.process(Pid::from_u32(pid)).ok_or("esse processo já terminou")?;
        if self.me.is_none() || p.user_id() != self.me.as_ref() {
            return Err("esse processo é de outro usuário (ou do sistema): não dá para encerrar daqui".into());
        }
        if Some(Pid::from_u32(pid)) == sysinfo::get_current_pid().ok() {
            return Err("esse é o próprio Hiraku".into());
        }
        let name = p.name().to_string_lossy().to_string();
        match p.kill_with(Signal::Term) {
            Some(true) => Ok(format!("{name} recebeu o pedido para fechar")),
            Some(false) => Err(format!("não consegui encerrar {name}")),
            None => Err("encerrar não é suportado neste sistema".into()),
        }
    }
}

/// Processos com CPU, memória e o dono (o padrão do sysinfo não lê o dono).
fn refresh_procs(sys: &mut System, which: ProcessesToUpdate<'_>) {
    sys.refresh_processes_specifics(which, true, ProcessRefreshKind::nothing().with_cpu().with_memory().with_user(UpdateKind::OnlyIfNotSet));
}

fn battery() -> Option<Battery> {
    if cfg!(target_os = "macos") {
        return capture(&["pmset".to_string(), "-g".to_string(), "batt".to_string()], 5).and_then(|t| core::parse_pmset(&t));
    }
    let rd = std::fs::read_dir("/sys/class/power_supply").ok()?;
    let mut dirs: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.iter().find_map(|d| core::read_sys_battery(d))
}

fn fans() -> Vec<Fan> {
    let Ok(rd) = std::fs::read_dir("/sys/class/hwmon") else { return Vec::new() };
    let mut dirs: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.iter().flat_map(|d| core::read_hwmon_fans(Path::new(d))).collect()
}

/// O que merece atenção agora, em frases.
fn alerts(cpu: &CpuInfo, mem: &MemInfo, disks: &[DiskInfo], temps: &[Temp], battery: Option<&Battery>) -> Vec<Alert> {
    let mut a = Vec::new();
    let mut push = |level: &str, text: String| a.push(Alert { level: level.into(), text });
    // partições pequenas (boot, EFI) enchem por natureza: só as de 2 GB para cima
    for d in disks.iter().filter(|d| !d.removable && d.total >= 2_000_000_000) {
        let used = 100.0 - d.free as f64 / d.total as f64 * 100.0;
        if used >= 95.0 {
            push("err", format!("Disco {} quase cheio ({used:.0}%): programas podem falhar ao salvar", d.mount));
        } else if used >= 88.0 {
            push("warn", format!("Disco {} com {used:.0}% usado", d.mount));
        }
    }
    if mem.total > 0 && mem.available * 100 / mem.total < 8 {
        push("warn", "Memória quase toda em uso: o sistema pode ficar lento".into());
    }
    if mem.swap_total > 0 && mem.swap_used * 100 / mem.swap_total > 60 {
        push("warn", "Usando bastante a memória de troca (swap): falta RAM para o que está aberto".into());
    }
    if let Some(t) = temps.first() {
        let crit = t.critical.unwrap_or(100.0);
        if t.value >= crit - 5.0 || t.value >= 95.0 {
            push("err", format!("{} a {:.0} °C: perto do limite", t.label, t.value));
        } else if t.value >= 85.0 {
            push("warn", format!("{} quente: {:.0} °C", t.label, t.value));
        }
    }
    if cpu.usage >= 90.0 {
        push("warn", format!("Processador em {:.0}%: veja abaixo quem está usando", cpu.usage));
    }
    if let Some(b) = battery {
        if b.health.is_some_and(|h| h < 70.0) {
            push("warn", format!("Bateria com {:.0}% da capacidade original: já está gasta", b.health.unwrap_or(0.0)));
        }
        if b.status == "descarregando" && b.percent <= 15.0 {
            push("err", format!("Bateria em {:.0}%: ligue na tomada", b.percent));
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_this_machine() {
        let mut m = HwMonitor::new().unwrap();
        let s = m.sample();
        assert!(s.cpu.logical >= 1);
        assert!(s.mem.total > 0, "sem memória?");
        assert!((0.0..=100.0).contains(&s.cpu.usage) || s.cpu.usage.is_nan());
        assert!(!s.procs.is_empty(), "nenhum processo listado");
        assert!(s.procs.iter().all(|p| p.cpu >= 0.0));
        // segunda leitura: as taxas de rede saem do intervalo
        let s2 = m.sample();
        assert!(s2.net.iter().all(|n| n.rx_rate < 100_000_000_000));
    }

    #[test]
    fn alerts_in_plain_words() {
        let cpu = CpuInfo { brand: String::new(), logical: 4, physical: None, freq: 0, usage: 97.0, per_core: vec![] };
        let mem = MemInfo { total: 100, used: 95, available: 5, swap_total: 10, swap_used: 8 };
        let disks = vec![
            DiskInfo { mount: "/".into(), name: "sda1".into(), fs: "ext4".into(), total: 100_000_000_000, free: 3_000_000_000, removable: false, kind: "SSD".into() },
            // partição de boot pequena e cheia: normal, sem alerta
            DiskInfo { mount: "/boot/efi".into(), name: "sda2".into(), fs: "vfat".into(), total: 500_000_000, free: 10_000_000, removable: false, kind: "SSD".into() },
        ];
        let temps = vec![Temp { label: "CPU".into(), value: 98.0, critical: Some(100.0) }];
        let bat = Battery { percent: 10.0, status: "descarregando".into(), health: Some(60.0), ..Default::default() };
        let a = alerts(&cpu, &mem, &disks, &temps, Some(&bat));
        let txt: Vec<&str> = a.iter().map(|x| x.text.as_str()).collect();
        assert!(txt.iter().any(|t| t.starts_with("Disco / quase cheio")), "{txt:?}");
        assert!(txt.iter().any(|t| t.contains("perto do limite")));
        assert!(txt.iter().any(|t| t.contains("ligue na tomada")));
        assert!(txt.iter().any(|t| t.contains("swap")));
        assert_eq!(a.iter().filter(|x| x.level == "err").count(), 3);
        assert!(!txt.iter().any(|t| t.contains("/boot/efi")));
    }
}
