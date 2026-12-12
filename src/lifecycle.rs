use crate::date::{format_months_duration, SimpleDate};
use crate::probe::{ChassisKind, SystemHardware};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifeStatus {
    Healthy,
    Aging,
    NearEol,
    PastEol,
}

impl LifeStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            LifeStatus::Healthy => "Prime",
            LifeStatus::Aging => "Mature",
            LifeStatus::NearEol => "Late Cycle",
            LifeStatus::PastEol => "Veteran",
        }
    }

    pub fn roast_str(&self) -> &'static str {
        match self {
            LifeStatus::Healthy => "Healthy",
            LifeStatus::Aging => "Aging",
            LifeStatus::NearEol => "Near EOL",
            LifeStatus::PastEol => "Past EOL",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ComponentLife {
    pub name: String,
    pub birth_date: SimpleDate,
    pub eol_date: SimpleDate,
    pub remaining_months: i32,
    pub remaining_pct: f64,
    pub note: String,
}

#[derive(Debug, Clone)]
pub struct LifecycleReport {
    pub platform_birth: SimpleDate,
    pub platform_age_months: i32,
    pub system_eol: SimpleDate,
    pub remaining_months: i32,
    pub overtime_months: i32,
    pub total_months: i32,
    pub remaining_pct: f64,
    pub status: LifeStatus,
    pub bottleneck: String,
    pub roast_bottleneck: String,
    pub physical_wear: Option<String>,
    pub rpg_class: String,
    pub level: i32,
    pub platform_date_source: &'static str,
    pub platform_date_confidence: &'static str,
    pub buffs: Vec<String>,
    pub debuffs: Vec<String>,
    pub roast_debuffs: Vec<String>,
    pub components: Vec<ComponentLife>,
}

pub fn evaluate_lifecycle(hw: &SystemHardware, today: SimpleDate) -> LifecycleReport {
    let mut components = Vec::new();

    // 1. CPU & Platform baseline
    let (cpu_birth, cpu_years, cpu_source) = infer_cpu_lifecycle(&hw.cpu_model, &hw.chassis, hw.bios_date, today);
    let (platform_birth, source) = match hw.bios_date {
        Some(bios) if bios < cpu_birth => (bios, "BIOS date estimate"),
        _ => (cpu_birth, cpu_source),
    };
    let cpu_eol = platform_birth.add_years(cpu_years);
    let cpu_total_m = platform_birth.months_until(cpu_eol).max(1);
    let cpu_rem_m = today.months_until(cpu_eol);
    let cpu_rem_pct = ((cpu_rem_m as f64 / cpu_total_m as f64) * 100.0).clamp(0.0, 100.0);

    components.push(ComponentLife {
        name: "CPU / Platform".to_string(),
        birth_date: platform_birth,
        eol_date: cpu_eol,
        remaining_months: cpu_rem_m,
        remaining_pct: cpu_rem_pct,
        note: format!("{} ({}y rated)", source, cpu_years),
    });

    // 2. Storage lifecycle
    if !hw.storage.is_empty() {
        let has_hdd = hw.storage.iter().any(|d| d.is_rotational);
        let storage_years = match (&hw.chassis, has_hdd) {
            (ChassisKind::Server, _) => 8,
            (_, true) => 5,
            (_, false) => 6,
        };
        let storage_eol = platform_birth.add_years(storage_years);
        let total_m = platform_birth.months_until(storage_eol).max(1);
        let rem_m = today.months_until(storage_eol);
        let rem_pct = ((rem_m as f64 / total_m as f64) * 100.0).clamp(0.0, 100.0);
        let kind_label = if has_hdd { "HDD/Mixed" } else { "NVMe/SSD" };

        components.push(ComponentLife {
            name: "Storage".to_string(),
            birth_date: platform_birth,
            eol_date: storage_eol,
            remaining_months: rem_m,
            remaining_pct: rem_pct,
            note: format!("{} ({}y rated)", kind_label, storage_years),
        });
    }

    // Charge level and cycle count alone cannot establish remaining life.
    if let Some((bat, health)) = hw.batteries.first().and_then(|b| b.health_pct.map(|h| (b, h))) {
        // Li-ion batteries are typically considered EOL around 70% design capacity or ~4 years
        let usable_pct = ((health - 70.0) / 30.0 * 100.0).clamp(0.0, 100.0);
        let est_rem_months = ((usable_pct / 100.0) * 48.0).round() as i32;
        let end = today.total_months() + est_rem_months;
        let bat_eol = SimpleDate::new(end / 12, (end % 12 + 1) as u32, 1);

        let cycle_note = bat
            .cycle_count
            .map(|c| format!(", {} cycles", c))
            .unwrap_or_default();

        components.push(ComponentLife {
            name: format!("Battery ({})", bat.name),
            birth_date: platform_birth,
            eol_date: bat_eol,
            remaining_months: est_rem_months,
            remaining_pct: usable_pct,
            note: format!("{:.0}% health{}", health, cycle_note),
        });
    }

    // Overall system lifecycle uses CPU/Platform launch date as the typical lifecycle window,
    // while keeping measurable physical wear (battery health) separate.
    let system_eol = cpu_eol;
    let remaining_months = cpu_rem_m;
    let overtime_months = (-remaining_months).max(0);
    let remaining_pct = cpu_rem_pct;
    let platform_age_months = platform_birth.months_until(today).max(0);

    let physical_wear = hw.batteries.first().and_then(|bat| {
        let health = bat.health_pct?;
        let cycles = bat
            .cycle_count
            .map(|c| format!(", {} cycles", c))
            .unwrap_or_default();
        let state = if health >= 80.0 {
            "Healthy"
        } else if health >= 60.0 {
            "Moderate wear"
        } else {
            "Heavy wear"
        };
        Some(format!(
            "Battery {} ({:.0}% design capacity{}, {})",
            bat.name, health, cycles, state
        ))
    });

    let min_comp = components.iter().min_by_key(|c| c.remaining_months);
    let bottleneck = min_comp
        .map(|c| {
            if c.remaining_months <= 0 {
                format!(
                    "{} (+{} overtime)",
                    c.name,
                    format_months_duration(c.remaining_months)
                )
            } else if c.remaining_months < cpu_rem_m {
                format!("{} ({} left)", c.name, format_months_duration(c.remaining_months))
            } else {
                format!("{} ({})", c.name, c.note)
            }
        })
        .unwrap_or_else(|| "CPU / Platform".to_string());

    let roast_bottleneck = min_comp
        .map(|c| {
            if c.remaining_months <= 0 {
                format!(
                    "{} (expired {} ago)",
                    c.name,
                    format_months_duration(c.remaining_months)
                )
            } else if c.remaining_months < cpu_rem_m {
                format!("{} ({} left)", c.name, format_months_duration(c.remaining_months))
            } else {
                format!("{} ({})", c.name, c.note)
            }
        })
        .unwrap_or_else(|| "CPU / Platform".to_string());

    let status = if remaining_months <= 0 {
        LifeStatus::PastEol
    } else if remaining_months < 6 || remaining_pct < 15.0 {
        LifeStatus::NearEol
    } else if remaining_months <= 18 || remaining_pct <= 35.0 {
        LifeStatus::Aging
    } else {
        LifeStatus::Healthy
    };

    let rpg_class = classify_rpg_rig(hw);
    let level = (platform_age_months / 12).max(1);
    let (buffs, debuffs, roast_debuffs) =
        evaluate_buffs_debuffs(hw, &components, bios_is_fresh(hw.bios_date, today), remaining_months);

    LifecycleReport {
        platform_birth,
        platform_age_months,
        system_eol,
        remaining_months,
        overtime_months,
        total_months: cpu_total_m,
        remaining_pct,
        status,
        bottleneck,
        roast_bottleneck,
        physical_wear,
        rpg_class,
        level,
        platform_date_source: source,
        platform_date_confidence: match source {
            "BIOS date estimate" | "Assumed age of two years" => "low",
            _ => "medium", // A generation launch date is only a proxy for the machine's age.
        },
        buffs,
        debuffs,
        roast_debuffs,
        components,
    }
}

fn bios_is_fresh(bios_date: Option<SimpleDate>, today: SimpleDate) -> bool {
    bios_date
        .map(|d| d.months_until(today) <= 36)
        .unwrap_or(false)
}

fn classify_rpg_rig(hw: &SystemHardware) -> String {
    let has_dgpu = hw.gpus.iter().any(|g| g.discrete);
    match hw.chassis {
        ChassisKind::Desktop if hw.cpu_cores >= 12 && has_dgpu => "Heavy Battlestation".to_string(),
        ChassisKind::Desktop if has_dgpu => "Arcade Rig".to_string(),
        ChassisKind::Desktop => "Workstation Tower".to_string(),
        ChassisKind::Laptop if has_dgpu => "Cyber Nomad".to_string(),
        ChassisKind::Laptop => "Field Runner".to_string(),
        ChassisKind::Server => "Citadel Node".to_string(),
        ChassisKind::VirtualMachine => "Phantom Construct".to_string(),
        ChassisKind::Unknown => "Unknown Unit".to_string(),
    }
}

fn evaluate_buffs_debuffs(
    hw: &SystemHardware,
    components: &[ComponentLife],
    fresh_bios: bool,
    remaining_months: i32,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut buffs = Vec::new();
    let mut debuffs = Vec::new();
    let mut roast_debuffs = Vec::new();

    if remaining_months <= 0 {
        buffs.push(format!(
            "Silicon Veteran (+{} overtime)",
            format_months_duration(remaining_months)
        ));
    }

    if hw.cpu_cores >= 12 {
        buffs.push(format!("Multi-Core Titan ({}C/{}T)", hw.cpu_cores, hw.cpu_threads));
    } else if hw.cpu_cores >= 8 {
        buffs.push(format!("Octa+ Core ({}C)", hw.cpu_cores));
    }

    if hw.mem_total_mb >= 30_000 {
        buffs.push(format!("High-RAM ({:.0} GiB)", hw.mem_total_mb as f64 / 1024.0));
    }

    if !hw.storage.is_empty() && hw.storage.iter().all(|d| !d.is_rotational) {
        buffs.push("All-Flash NVMe/SSD".to_string());
    }

    if fresh_bios {
        buffs.push("Fresh Firmware".to_string());
    }

    if let Some(bat) = hw.batteries.first() {
        if let Some(limit) = bat.charge_limit_pct {
            if limit <= 85 {
                buffs.push(format!("Battery Guard ({}% Cap)", limit));
            }
        }
        if let Some(health) = bat.health_pct.filter(|&pct| pct < 80.0) {
            let msg = format!("Battery Wear ({:.0}% Max HP)", health);
            debuffs.push(msg.clone());
            roast_debuffs.push(msg);
        }
        if let Some(cycles) = bat.cycle_count {
            if cycles >= 400 {
                let msg = format!("High Cycle Count ({})", cycles);
                debuffs.push(msg.clone());
                roast_debuffs.push(msg);
            }
        }
    }

    let mem_used_pct = if hw.mem_total_mb > 0 {
        ((hw.mem_total_mb.saturating_sub(hw.mem_available_mb)) as f64 / hw.mem_total_mb as f64) * 100.0
    } else {
        0.0
    };
    if mem_used_pct >= 85.0 {
        let msg = format!("Memory Pressure ({:.0}% used)", mem_used_pct);
        debuffs.push(msg.clone());
        roast_debuffs.push(msg);
    }

    for c in components {
        if c.remaining_months <= 0 {
            roast_debuffs.push(format!("{} Past Rated EOL", c.name));
        }
    }

    if remaining_months <= 12 && remaining_months > 0 {
        roast_debuffs.push("Low Platform HP (<1y)".to_string());
    }

    (buffs, debuffs, roast_debuffs)
}

fn default_lifespan_years(chassis: &ChassisKind) -> i32 {
    match chassis {
        ChassisKind::Server => 9,
        ChassisKind::Desktop => 9,
        ChassisKind::Laptop => 6,
        ChassisKind::VirtualMachine => 5,
        ChassisKind::Unknown => 9,
    }
}

/// Matches known CPU families/generations to (launch_date, rated_years, label).
fn infer_cpu_lifecycle(
    model: &str,
    chassis: &ChassisKind,
    bios_date: Option<SimpleDate>,
    today: SimpleDate,
) -> (SimpleDate, i32, &'static str) {
    let m = model.to_lowercase();
    let base_years = default_lifespan_years(chassis);

    // AMD Ryzen
    if m.contains("ryzen") {
        if let Some(series) = extract_ryzen_series(&m) {
            let (y, mo) = match series {
                9 => (2024, 8),
                8 => (2024, 1),
                7 => (2022, 9),
                6 => (2022, 1),
                5 => (2020, 11),
                4 => (2020, 3),
                3 => (2019, 7),
                2 => (2018, 4),
                1 => (2017, 3),
                _ => (2021, 1),
            };
            let years = if m.contains("threadripper") {
                base_years.max(8)
            } else {
                base_years
            };
            return (SimpleDate::new(y, mo, 1), years, "AMD Ryzen database");
        }
    }

    // AMD EPYC
    if m.contains("epyc") {
        let (y, mo) = if m.contains("9") && (m.contains("4") || m.contains("5")) {
            (2023, 6)
        } else if m.contains("7") && m.contains("3") {
            (2021, 3)
        } else if m.contains("7") && m.contains("2") {
            (2019, 8)
        } else {
            (2018, 6)
        };
        return (SimpleDate::new(y, mo, 1), 9, "AMD EPYC database");
    }

    // Intel Core Ultra (Series 1 / 2)
    if m.contains("core") && m.contains("ultra") {
        let (y, mo) = if m.contains(" 2") || m.contains("-2") {
            (2024, 10)
        } else {
            (2023, 12)
        };
        return (SimpleDate::new(y, mo, 1), base_years, "Intel Core Ultra database");
    }

    // Intel Core i3/i5/i7/i9
    if m.contains("intel") && (m.contains("i3-") || m.contains("i5-") || m.contains("i7-") || m.contains("i9-")) {
        // Whiskey Lake / late 8th-gen mobile (Q3 2018)
        if m.contains("8565u")
            || m.contains("8265u")
            || m.contains("8145u")
            || m.contains("8365u")
            || m.contains("8665u")
        {
            return (SimpleDate::new(2018, 8, 1), base_years, "Intel Core database");
        }
        if let Some(gen) = extract_intel_core_gen(&m) {
            let (y, mo) = match gen {
                14 => (2023, 10),
                13 => (2022, 10),
                12 => (2021, 11),
                11 => (2021, 3),
                10 => (2020, 5),
                9 => (2018, 10),
                8 => (2017, 10),
                7 => (2017, 1),
                6 => (2015, 8),
                5 => (2015, 1),
                4 => (2013, 6),
                3 => (2012, 4),
                2 => (2011, 1),
                _ => (2020, 1),
            };
            return (SimpleDate::new(y, mo, 1), base_years, "Intel Core database");
        }
    }

    // Apple Silicon
    if m.contains("apple m") {
        let (y, mo) = if m.contains("m5") {
            (2025, 10)
        } else if m.contains("m4 pro") || m.contains("m4 max") {
            // First available November 8, after the October 30 announcement.
            (2024, 11)
        } else if m.contains("m4") {
            (2024, 5)
        } else if m.contains("m3") {
            (2023, 10)
        } else if m.contains("m2") {
            (2022, 6)
        } else {
            (2020, 11)
        };
        return (SimpleDate::new(y, mo, 1), base_years, "Apple Silicon database");
    }

    // Fallback to BIOS date or 2 years ago
    if let Some(bios) = bios_date {
        return (bios, base_years, "BIOS date estimate");
    }

    (
        SimpleDate::new(today.year - 2, today.month, 1),
        base_years,
        "Assumed age of two years",
    )
}

fn extract_ryzen_series(lower_model: &str) -> Option<u32> {
    for token in lower_model.split(|c: char| !c.is_ascii_alphanumeric()) {
        // Match tokens like 5950x, 7800x3d, 3600, 9950x, 5600g
        if token.len() >= 4 {
            let bytes = token.as_bytes();
            if bytes[0].is_ascii_digit()
                && bytes[1].is_ascii_digit()
                && bytes[2].is_ascii_digit()
                && bytes[3].is_ascii_digit()
            {
                let first = (bytes[0] - b'0') as u32;
                if (1..=9).contains(&first) {
                    return Some(first);
                }
            }
        }
    }
    None
}

fn extract_intel_core_gen(lower_model: &str) -> Option<u32> {
    for prefix in ["i9-", "i7-", "i5-", "i3-"] {
        if let Some(idx) = lower_model.find(prefix) {
            let rest = &lower_model[idx + prefix.len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.len() >= 5 {
                if let Ok(gen) = digits[..2].parse::<u32>() {
                    if (10..=15).contains(&gen) {
                        return Some(gen);
                    }
                }
            } else if digits.len() == 4 {
                if let Ok(gen) = digits[..1].parse::<u32>() {
                    if (2..=9).contains(&gen) {
                        return Some(gen);
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_m4_pro_and_max_from_base_m4() {
        let today = SimpleDate::new(2026, 12, 12);
        for (chip, month) in [("Apple M4", 5), ("Apple M4 Pro", 11), ("Apple M4 Max", 11)] {
            let (birth, _, _) = infer_cpu_lifecycle(chip, &ChassisKind::Laptop, None, today);
            assert_eq!(birth, SimpleDate::new(2024, month, 1), "{chip}");
        }
    }

    #[test]
    fn matches_whiskey_lake_8565u_as_2018() {
        let d = SimpleDate::new(2026, 12, 9);
        let (birth, _, _) = infer_cpu_lifecycle(
            "Intel(R) Core(TM) i7-8565U CPU @ 1.80GHz",
            &ChassisKind::Laptop,
            None,
            d,
        );
        assert_eq!(birth, SimpleDate::new(2018, 8, 1));
    }

    #[test]
    fn matches_ryzen_5950x() {
        let d = SimpleDate::new(2026, 12, 9);
        let (birth, years, _) = infer_cpu_lifecycle(
            "AMD Ryzen 9 5950X 16-Core Processor",
            &ChassisKind::Desktop,
            Some(SimpleDate::new(2024, 3, 27)),
            d,
        );
        assert_eq!(birth, SimpleDate::new(2020, 11, 1));
        assert_eq!(years, 9);
    }

    #[test]
    fn veteran_desktop_gets_buff_and_no_eol_debuff() {
        let hw = SystemHardware {
            username: "bhanu".to_string(),
            hostname: "kratos".to_string(),
            os_name: "Ubuntu 24.04".to_string(),
            kernel: "6.8".to_string(),
            arch: "x86_64".to_string(),
            uptime_secs: 3600,
            vendor: "Dell".to_string(),
            product_name: "XPS 8900".to_string(),
            bios_version: "2.0".to_string(),
            bios_date: None,
            chassis: ChassisKind::Desktop,
            cpu_model: "Intel(R) Core(TM) i7-6700K CPU @ 4.00GHz".to_string(),
            cpu_cores: 4,
            cpu_threads: 8,
            mem_total_mb: 32000,
            mem_available_mb: 24000,
            gpus: vec![],
            storage: vec![],
            batteries: vec![],
            power_profile: None,
        };
        let report = evaluate_lifecycle(&hw, SimpleDate::new(2026, 12, 11));
        assert_eq!(report.status, LifeStatus::PastEol);
        assert_eq!(report.status.as_str(), "Veteran");
        assert_eq!(report.status.roast_str(), "Past EOL");
        assert!(report.overtime_months > 0);
        assert!(report.buffs.iter().any(|b| b.starts_with("Silicon Veteran (+")));
        assert!(report.debuffs.is_empty());
        assert!(report.roast_debuffs.iter().any(|d| d.contains("Past Rated EOL")));
    }

    #[test]
    fn matches_intel_13th_gen() {
        let d = SimpleDate::new(2026, 12, 9);
        let (birth, _, _) = infer_cpu_lifecycle(
            "13th Gen Intel(R) Core(TM) i7-13700K",
            &ChassisKind::Desktop,
            None,
            d,
        );
        assert_eq!(birth, SimpleDate::new(2022, 10, 1));
    }
}
