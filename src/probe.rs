use std::fs;
use std::path::Path;
use std::process::Command;

use crate::date::SimpleDate;
use crate::gpu::{
    classify_discrete, clean_gpu_name, merge_gpu_sources, parse_drm_card, parse_lspci_gpus,
    parse_nvidia_smi_cards, sort_gpus, vendor_from_name, GpuInfo, GpuVendor,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChassisKind {
    Desktop,
    Laptop,
    Server,
    VirtualMachine,
    Unknown,
}

impl ChassisKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ChassisKind::Desktop => "Desktop",
            ChassisKind::Laptop => "Laptop",
            ChassisKind::Server => "Server",
            ChassisKind::VirtualMachine => "Virtual Machine",
            ChassisKind::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StorageDevice {
    pub model: String,
    pub size_gb: u64,
    pub is_rotational: bool,
}

#[derive(Debug, Clone)]
pub struct BatteryInfo {
    pub name: String,
    pub health_pct: f64,
    pub cycle_count: Option<u32>,
    pub status: String,
    pub capacity_pct: Option<u32>,
    pub power_watts: Option<f64>,
    pub charge_limit_pct: Option<u32>,
    pub time_remaining_mins: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct SystemHardware {
    pub username: String,
    pub hostname: String,
    pub os_name: String,
    pub kernel: String,
    pub arch: String,
    pub uptime_secs: u64,
    pub vendor: String,
    pub product_name: String,
    pub bios_version: String,
    pub bios_date: Option<SimpleDate>,
    pub chassis: ChassisKind,
    pub cpu_model: String,
    pub cpu_cores: usize,
    pub cpu_threads: usize,
    pub mem_total_mb: u64,
    pub mem_available_mb: u64,
    pub gpus: Vec<GpuInfo>,
    pub storage: Vec<StorageDevice>,
    pub batteries: Vec<BatteryInfo>,
    pub power_profile: Option<String>,
}

fn read_trimmed(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn probe_system() -> SystemHardware {
    let username = std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "user".to_string());

    #[cfg(target_os = "macos")]
    {
        return probe_macos(username);
    }

    #[cfg(not(target_os = "macos"))]
    {
        let hostname = read_trimmed("/etc/hostname")
            .or_else(|| read_trimmed("/proc/sys/kernel/hostname"))
            .unwrap_or_else(|| "localhost".to_string());

        let os_name = probe_os_name();
        let kernel = probe_kernel();
        let arch = std::env::consts::ARCH.to_string();
        let uptime_secs = probe_uptime();

        let vendor = read_trimmed("/sys/class/dmi/id/sys_vendor").unwrap_or_default();
        let product_name = read_trimmed("/sys/class/dmi/id/product_name").unwrap_or_default();
        let bios_version = read_trimmed("/sys/class/dmi/id/bios_version").unwrap_or_default();
        let bios_date = read_trimmed("/sys/class/dmi/id/bios_date")
            .and_then(|s| SimpleDate::parse(&s));

        let (cpu_model, cpu_cores, cpu_threads) = probe_cpu();
        let (mem_total_mb, mem_available_mb) = probe_memory();
        let batteries = probe_batteries();
        let chassis = detect_chassis(&vendor, &product_name, !batteries.is_empty());
        let gpus = probe_gpus();
        let storage = probe_storage();
        let power_profile = probe_power_profile();

        SystemHardware {
            username,
            hostname,
            os_name,
            kernel,
            arch,
            uptime_secs,
            vendor,
            product_name,
            bios_version,
            bios_date,
            chassis,
            cpu_model,
            cpu_cores,
            cpu_threads,
            mem_total_mb,
            mem_available_mb,
            gpus,
            storage,
            batteries,
            power_profile,
        }
    }
}

fn probe_os_name() -> String {
    if let Ok(content) = fs::read_to_string("/etc/os-release") {
        for line in content.lines() {
            if let Some(val) = line.strip_prefix("PRETTY_NAME=") {
                return val.trim_matches('"').to_string();
            }
        }
    }
    std::env::consts::OS.to_string()
}

fn probe_kernel() -> String {
    if let Some(v) = read_trimmed("/proc/sys/kernel/osrelease") {
        return v;
    }
    "unknown".to_string()
}

fn probe_uptime() -> u64 {
    read_trimmed("/proc/uptime")
        .and_then(|s| s.split_whitespace().next().map(str::to_string))
        .and_then(|s| s.parse::<f64>().ok())
        .map(|f| f as u64)
        .unwrap_or(0)
}

fn probe_cpu() -> (String, usize, usize) {
    let content = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let mut model = String::new();
    let mut threads = 0usize;
    let mut physical_cores = 0usize;

    for line in content.lines() {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            match key {
                "processor" => threads += 1,
                "model name" | "Model" if model.is_empty() => model = val.to_string(),
                "cpu cores" if physical_cores == 0 => {
                    physical_cores = val.parse().unwrap_or(0);
                }
                _ => {}
            }
        }
    }

    if model.is_empty() {
        model = format!("{} CPU", std::env::consts::ARCH);
    }
    if threads == 0 {
        threads = 1;
    }
    if physical_cores == 0 {
        physical_cores = threads;
    }
    (model, physical_cores, threads)
}

fn probe_memory() -> (u64, u64) {
    let content = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;

    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }

    (total_kb / 1024, avail_kb / 1024)
}

fn detect_chassis(vendor: &str, product: &str, has_battery: bool) -> ChassisKind {
    let combined = format!("{} {}", vendor, product).to_lowercase();
    if combined.contains("qemu")
        || combined.contains("kvm")
        || combined.contains("vmware")
        || combined.contains("virtualbox")
        || combined.contains("bochs")
        || combined.contains("xen")
        || combined.contains("hyper-v")
    {
        return ChassisKind::VirtualMachine;
    }

    if let Some(ct) = read_trimmed("/sys/class/dmi/id/chassis_type")
        .and_then(|s| s.parse::<u32>().ok())
    {
        // SMBIOS chassis types: 8,9,10,11,14,30,31,32 = portable/laptop/notebook/tablet
        // 3,4,5,6,7,13,15,16 = desktop/tower/all-in-one
        // 17,23,25,28,29 = server/rack/blade
        return match ct {
            8 | 9 | 10 | 11 | 14 | 30 | 31 | 32 => ChassisKind::Laptop,
            3 | 4 | 5 | 6 | 7 | 13 | 15 | 16 => ChassisKind::Desktop,
            17 | 23 | 25 | 28 | 29 => ChassisKind::Server,
            _ if has_battery => ChassisKind::Laptop,
            _ => ChassisKind::Desktop,
        };
    }

    if has_battery {
        ChassisKind::Laptop
    } else if !combined.trim().is_empty() {
        ChassisKind::Desktop
    } else {
        ChassisKind::Unknown
    }
}

fn probe_gpus() -> Vec<GpuInfo> {
    // 1. lspci -D (fallback to plain lspci)
    let lspci_text = Command::new("lspci")
        .arg("-D")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .or_else(|| {
            Command::new("lspci")
                .output()
                .ok()
                .filter(|o| o.status.success())
        })
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let lspci_cards = parse_lspci_gpus(&lspci_text);

    // 2. nvidia-smi per-card query
    let smi_text = Command::new("nvidia-smi")
        .args([
            "--query-gpu=index,name,memory.total,pci.bus_id",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let nvidia_cards = parse_nvidia_smi_cards(&smi_text);

    // 3. Per-card /sys/class/drm/card* scan (AMD & best-effort Intel Arc)
    let mut drm_cards = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        let mut names: Vec<_> = entries.flatten().collect();
        names.sort_by_key(|e| e.file_name());
        for entry in names {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("card") || name.contains('-') {
                continue;
            }
            let base = entry.path();
            let vendor_hex = fs::read_to_string(base.join("device/vendor")).unwrap_or_default();
            let vram_bytes = read_u64(&base.join("device/mem_info_vram_total"))
                .or_else(|| read_u64(&base.join("lmem_total_bytes")));
            let uevent = fs::read_to_string(base.join("device/uevent")).unwrap_or_default();
            if let Some(card) = parse_drm_card(&name, &vendor_hex, vram_bytes, &uevent) {
                drm_cards.push(card);
            }
        }
    }

    merge_gpu_sources(lspci_cards, nvidia_cards, drm_cards)
}

fn probe_storage() -> Vec<StorageDevice> {
    let mut devices = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/block") else {
        return devices;
    };

    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|name| {
            !name.starts_with("loop")
                && !name.starts_with("dm-")
                && !name.starts_with("zram")
                && !name.starts_with("ram")
                && !name.starts_with("sr")
                // Skip NVMe multipath controller sub-nodes like nvme1c1n1
                && !(name.starts_with("nvme") && name.contains('c'))
        })
        .collect();
    names.sort();

    for name in names {
        let base = Path::new("/sys/block").join(&name);
        let sectors: u64 = fs::read_to_string(base.join("size"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        if sectors == 0 {
            continue;
        }
        let size_gb = (sectors * 512) / 1_000_000_000;
        let is_nvme = name.starts_with("nvme");
        let is_rotational = fs::read_to_string(base.join("queue/rotational"))
            .ok()
            .and_then(|s| s.trim().parse::<u8>().ok())
            .map(|v| v == 1)
            .unwrap_or(false);

        let model = fs::read_to_string(base.join("device/model"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if is_nvme {
                    "NVMe SSD".to_string()
                } else if is_rotational {
                    "SATA HDD".to_string()
                } else {
                    "SSD".to_string()
                }
            });

        devices.push(StorageDevice {
            model,
            size_gb,
            is_rotational,
        });
    }

    devices
}

fn probe_batteries() -> Vec<BatteryInfo> {
    let mut list = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return list;
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("BAT") {
            continue;
        }
        let p = entry.path();
        let full = read_u64(&p.join("energy_full"))
            .or_else(|| read_u64(&p.join("charge_full")));
        let design = read_u64(&p.join("energy_full_design"))
            .or_else(|| read_u64(&p.join("charge_full_design")));

        let health_pct = match (full, design) {
            (Some(f), Some(d)) if d > 0 => ((f as f64 / d as f64) * 100.0).min(100.0),
            _ => 100.0,
        };

        // Many laptop ECs report 0 when cycle_count is unsupported; hide 0 on worn batteries
        let cycle_count = read_u64(&p.join("cycle_count"))
            .map(|v| v as u32)
            .filter(|&c| c > 0 || health_pct >= 95.0);
        let capacity_pct = read_u64(&p.join("capacity")).map(|v| v as u32);
        let charge_limit_pct = read_u64(&p.join("charge_control_end_threshold")).map(|v| v as u32);
        let status = fs::read_to_string(p.join("status"))
            .ok()
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| "Unknown".to_string());

        // Live wattage draw (power_now is in microwatts; fallback to current_now * voltage_now)
        let power_uw = read_u64(&p.join("power_now")).or_else(|| {
            let i_ua = read_u64(&p.join("current_now"))?;
            let v_uv = read_u64(&p.join("voltage_now"))?;
            Some((i_ua * v_uv) / 1_000_000)
        });
        let power_watts = power_uw.filter(|&w| w > 0).map(|w| w as f64 / 1_000_000.0);

        // Estimated time remaining on battery (if discharging and power_uw > 0)
        let energy_now = read_u64(&p.join("energy_now")).or_else(|| {
            let q = read_u64(&p.join("charge_now"))?;
            let v = read_u64(&p.join("voltage_now"))?;
            Some((q * v) / 1_000_000)
        });
        let time_remaining_mins = match (status.as_str(), energy_now, power_uw) {
            ("Discharging", Some(e), Some(pw)) if pw > 0 => Some(((e * 60) / pw) as u32),
            _ => None,
        };

        list.push(BatteryInfo {
            name,
            health_pct,
            cycle_count,
            status,
            capacity_pct,
            power_watts,
            charge_limit_pct,
            time_remaining_mins,
        });
    }

    list
}

fn probe_power_profile() -> Option<String> {
    if let Some(p) = read_trimmed("/sys/firmware/acpi/platform_profile") {
        return Some(p);
    }
    if let Ok(out) = Command::new("powerprofilesctl").arg("get").output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

fn read_u64(path: &Path) -> Option<u64> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse().ok())
}

#[cfg(target_os = "macos")]
fn run_cmd(bin: &str, args: &[&str]) -> Option<String> {
    Command::new(bin)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(target_os = "macos")]
fn probe_macos(username: String) -> SystemHardware {
    use std::time::{SystemTime, UNIX_EPOCH};

    let hostname = run_cmd("scutil", &["--get", "ComputerName"])
        .or_else(|| run_cmd("hostname", &["-s"]))
        .unwrap_or_else(|| "mac".to_string());

    let os_prod = run_cmd("sw_vers", &["-productName"]).unwrap_or_else(|| "macOS".to_string());
    let os_ver = run_cmd("sw_vers", &["-productVersion"]).unwrap_or_default();
    let os_name = if os_ver.is_empty() {
        os_prod
    } else {
        format!("{} {}", os_prod, os_ver)
    };
    let kernel = run_cmd("uname", &["-r"]).unwrap_or_else(|| "Darwin".to_string());
    let arch = std::env::consts::ARCH.to_string();

    let hw_model = run_cmd("sysctl", &["-n", "hw.model"]).unwrap_or_default();
    let cpu_model = run_cmd("sysctl", &["-n", "machdep.cpu.brand_string"])
        .unwrap_or_else(|| format!("Apple Silicon ({})", arch));
    let cpu_cores = run_cmd("sysctl", &["-n", "hw.physicalcpu"])
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let cpu_threads = run_cmd("sysctl", &["-n", "hw.logicalcpu"])
        .and_then(|s| s.parse().ok())
        .unwrap_or(cpu_cores);

    let mem_total_mb = run_cmd("sysctl", &["-n", "hw.memsize"])
        .and_then(|s| s.parse::<u64>().ok())
        .map(|b| b / (1024 * 1024))
        .unwrap_or(0);
    let mem_available_mb = run_cmd("vm_stat", &[])
        .and_then(|txt| parse_macos_vm_stat_avail_mb(&txt))
        .unwrap_or(mem_total_mb / 2);

    let uptime_secs = run_cmd("sysctl", &["-n", "kern.boottime"])
        .and_then(|txt| parse_macos_boottime(&txt))
        .and_then(|boot| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()
                .map(|d| d.as_secs().saturating_sub(boot))
        })
        .unwrap_or(0);

    let batteries = run_cmd("ioreg", &["-rn", "AppleSmartBattery"])
        .and_then(|txt| parse_macos_ioreg_battery(&txt))
        .into_iter()
        .collect::<Vec<_>>();

    let chassis = classify_macos_chassis(&hw_model, !batteries.is_empty());

    let is_apple_silicon = cpu_model.to_lowercase().contains("apple m");
    let gpus = run_cmd("system_profiler", &["SPDisplaysDataType"])
        .map(|txt| parse_macos_gpus(&txt, mem_total_mb, is_apple_silicon))
        .unwrap_or_default();

    let storage = run_cmd("diskutil", &["info", "disk0"])
        .and_then(|txt| parse_macos_diskutil(&txt))
        .into_iter()
        .collect::<Vec<_>>();

    let power_profile = run_cmd("pmset", &["-g"]).and_then(|txt| {
        for line in txt.lines() {
            if line.contains("lowpowermode") && line.trim_end().ends_with('1') {
                return Some("low-power".to_string());
            }
        }
        Some("automatic".to_string())
    });

    SystemHardware {
        username,
        hostname,
        os_name,
        kernel,
        arch,
        uptime_secs,
        vendor: "Apple".to_string(),
        product_name: if hw_model.is_empty() {
            "Mac".to_string()
        } else {
            hw_model
        },
        bios_version: String::new(),
        bios_date: None,
        chassis,
        cpu_model,
        cpu_cores,
        cpu_threads,
        mem_total_mb,
        mem_available_mb,
        gpus,
        storage,
        batteries,
        power_profile,
    }
}

#[allow(dead_code)]
fn classify_macos_chassis(hw_model: &str, has_battery: bool) -> ChassisKind {
    let m = hw_model.to_lowercase();
    if m.contains("macbook") || has_battery {
        ChassisKind::Laptop
    } else if m.contains("mac") {
        ChassisKind::Desktop
    } else {
        ChassisKind::Unknown
    }
}

#[allow(dead_code)]
fn parse_macos_boottime(txt: &str) -> Option<u64> {
    // Format: "{ sec = 1733700000, usec = 0 } ..."
    let idx = txt.find("sec = ")?;
    let rest = &txt[idx + 6..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

#[allow(dead_code)]
fn parse_macos_vm_stat_avail_mb(txt: &str) -> Option<u64> {
    let mut page_size = 16384u64;
    if let Some(first) = txt.lines().next() {
        if let Some(idx) = first.find("page size of ") {
            let rest = &first[idx + 13..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(ps) = digits.parse::<u64>() {
                page_size = ps;
            }
        }
    }

    let mut free = 0u64;
    let mut inactive = 0u64;
    for line in txt.lines() {
        if let Some((k, v)) = line.split_once(':') {
            let pages: u64 = v.trim().trim_end_matches('.').parse().unwrap_or(0);
            match k.trim() {
                "Pages free" => free = pages,
                "Pages inactive" => inactive = pages,
                _ => {}
            }
        }
    }
    Some(((free + inactive) * page_size) / (1024 * 1024))
}

#[allow(dead_code)]
fn parse_macos_ioreg_battery(txt: &str) -> Option<BatteryInfo> {
    let mut max_cap: Option<u64> = None;
    let mut design_cap: Option<u64> = None;
    let mut cur_cap: Option<u64> = None;
    let mut cycle_count: Option<u32> = None;
    let mut is_charging = false;
    let mut ext_connected = false;
    let mut time_rem: Option<u32> = None;

    for line in txt.lines() {
        let l = line.trim();
        if let Some((k, v)) = l.split_once('=') {
            let key = k.trim().trim_matches('"');
            let val = v.trim();
            match key {
                "AppleRawMaxCapacity" => {
                    max_cap = val.parse().ok();
                }
                "MaxCapacity" if max_cap.is_none() => {
                    max_cap = val.parse().ok();
                }
                "DesignCapacity" => design_cap = val.parse().ok(),
                "CurrentCapacity" => cur_cap = val.parse().ok(),
                "CycleCount" => cycle_count = val.parse().ok(),
                "IsCharging" => is_charging = val == "Yes",
                "ExternalConnected" => ext_connected = val == "Yes",
                "TimeRemaining" => {
                    if let Ok(m) = val.parse::<u32>() {
                        if m < 6000 {
                            time_rem = Some(m);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let health_pct = match (max_cap, design_cap) {
        (Some(m), Some(d)) if d > 0 => ((m as f64 / d as f64) * 100.0).min(100.0),
        _ => return None,
    };

    let status = if is_charging {
        "Charging"
    } else if ext_connected {
        "AC"
    } else {
        "Discharging"
    }
    .to_string();

    Some(BatteryInfo {
        name: "BAT0".to_string(),
        health_pct,
        cycle_count,
        status,
        capacity_pct: cur_cap.map(|c| c as u32),
        power_watts: None,
        charge_limit_pct: None,
        time_remaining_mins: time_rem,
    })
}

#[allow(dead_code)]
fn parse_macos_vram_mb(val: &str) -> Option<u64> {
    let parts: Vec<&str> = val.split_whitespace().collect();
    if parts.is_empty() {
        return None;
    }
    let num: u64 = parts[0].parse().ok()?;
    let unit = parts.get(1).map(|u| u.to_lowercase()).unwrap_or_default();
    if unit.starts_with("gb") || unit.starts_with("gib") {
        Some(num * 1024)
    } else if unit.starts_with("mb") || unit.starts_with("mib") {
        Some(num)
    } else {
        None
    }
}

#[allow(dead_code)]
fn parse_macos_gpus(txt: &str, mem_total_mb: u64, is_apple_silicon: bool) -> Vec<GpuInfo> {
    let mut gpus: Vec<GpuInfo> = Vec::new();
    for line in txt.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Chipset Model:") {
            let name = clean_gpu_name(rest);
            if !name.is_empty() {
                let vendor = vendor_from_name(&name);
                let unified = is_apple_silicon && vendor == GpuVendor::Apple;
                let vram_mb = if unified {
                    // Apple Silicon shares unified memory (~70% usable by GPU/Metal)
                    Some((mem_total_mb * 70) / 100)
                } else {
                    None
                };
                let discrete = if unified {
                    false
                } else {
                    classify_discrete(vendor, &name, vram_mb)
                };
                gpus.push(GpuInfo {
                    name,
                    vendor,
                    discrete,
                    vram_mb,
                    unified_memory: unified,
                    bus_id: None,
                });
            }
        } else if trimmed.starts_with("VRAM (") {
            if let Some((_, val)) = trimmed.split_once(':') {
                if let Some(vram_mb) = parse_macos_vram_mb(val.trim()) {
                    if let Some(last) = gpus.last_mut() {
                        if !last.unified_memory {
                            last.vram_mb = Some(vram_mb);
                            last.discrete = classify_discrete(last.vendor, &last.name, last.vram_mb);
                        }
                    }
                }
            }
        }
    }
    sort_gpus(&mut gpus);
    gpus
}

#[allow(dead_code)]
fn parse_macos_diskutil(txt: &str) -> Option<StorageDevice> {
    let mut model = String::new();
    let mut size_gb = 0u64;
    let mut is_rotational = false;

    for line in txt.lines() {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            match key {
                "Device / Media Name" => model = val.to_string(),
                "Disk Size" => {
                    // e.g. "1.0 TB (1000240963584 Bytes)"
                    if let Some(lp) = val.find('(') {
                        let bytes_str: String =
                            val[lp + 1..].chars().take_while(|c| c.is_ascii_digit()).collect();
                        if let Ok(b) = bytes_str.parse::<u64>() {
                            size_gb = b / 1_000_000_000;
                        }
                    }
                }
                "Solid State" => is_rotational = val.eq_ignore_ascii_case("no"),
                _ => {}
            }
        }
    }

    if size_gb == 0 {
        return None;
    }
    Some(StorageDevice {
        model: if model.is_empty() {
            "Apple SSD".to_string()
        } else {
            model
        },
        size_gb,
        is_rotational,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_macos_vm_stat_and_boottime() {
        let vm = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free: 12000.\nPages inactive: 20000.\n";
        assert_eq!(parse_macos_vm_stat_avail_mb(vm), Some(500));
        assert_eq!(parse_macos_boottime("{ sec = 1733700000, usec = 0 }"), Some(1733700000));
    }

    #[test]
    fn parses_macos_ioreg_battery_sample() {
        let sample = r#"
        "CycleCount" = 142
        "DesignCapacity" = 5100
        "MaxCapacity" = 4590
        "CurrentCapacity" = 88
        "IsCharging" = No
        "ExternalConnected" = No
        "TimeRemaining" = 245
        "#;
        let bat = parse_macos_ioreg_battery(sample).expect("battery parsed");
        assert!((bat.health_pct - 90.0).abs() < 0.1);
        assert_eq!(bat.cycle_count, Some(142));
        assert_eq!(bat.status, "Discharging");
        assert_eq!(bat.time_remaining_mins, Some(245));
    }

    #[test]
    fn parses_macos_gpus_without_dedupe_and_with_vram() {
        let sample = "\
Graphics/Displays:
    AMD Radeon Pro W6800X:
      Chipset Model: AMD Radeon Pro W6800X
      VRAM (Total): 8 GB
    AMD Radeon Pro W6800X:
      Chipset Model: AMD Radeon Pro W6800X
      VRAM (Total): 8 GB
";
        let gpus = parse_macos_gpus(sample, 65536, false);
        assert_eq!(gpus.len(), 2);
        assert_eq!(gpus[0].name, "AMD Radeon Pro W6800X");
        assert_eq!(gpus[0].vram_mb, Some(8192));
        assert!(gpus[0].discrete);
        assert!(!gpus[0].unified_memory);

        let apple_sample = "      Chipset Model: Apple M4 Pro\n";
        let apple_gpus = parse_macos_gpus(apple_sample, 24576, true);
        assert_eq!(apple_gpus.len(), 1);
        assert!(apple_gpus[0].unified_memory);
        assert!(!apple_gpus[0].discrete);
        assert_eq!(apple_gpus[0].vendor, GpuVendor::Apple);
        assert_eq!(apple_gpus[0].vram_mb, Some((24576 * 70) / 100));
    }
}
