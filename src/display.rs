use crate::capabilities::{CapabilitiesReport, ModelFit};
use crate::date::format_months_duration;
use crate::gpu::format_gpu_lines;
use crate::lifecycle::{LifeStatus, LifecycleReport};
use crate::probe::SystemHardware;

pub struct Palette {
    pub accent: &'static str,
    pub bold: &'static str,
    pub dim: &'static str,
    pub status: &'static str,
    pub green: &'static str,
    pub yellow: &'static str,
    pub red: &'static str,
    pub magenta: &'static str,
    pub reset: &'static str,
}

impl Palette {
    pub fn new(no_color: bool, status: LifeStatus, roast: bool) -> Self {
        if no_color {
            return Self {
                accent: "",
                bold: "",
                dim: "",
                status: "",
                green: "",
                yellow: "",
                red: "",
                magenta: "",
                reset: "",
            };
        }
        let status_color = if roast {
            match status {
                LifeStatus::Healthy => "\x1b[1;32m",
                LifeStatus::Aging => "\x1b[1;33m",
                LifeStatus::NearEol | LifeStatus::PastEol => "\x1b[1;31m",
            }
        } else {
            match status {
                LifeStatus::Healthy => "\x1b[1;32m",
                LifeStatus::Aging => "\x1b[1;36m",
                LifeStatus::NearEol => "\x1b[1;33m",
                LifeStatus::PastEol => "\x1b[1;33m", // warm gold for Silicon Veteran
            }
        };
        Self {
            accent: "\x1b[1;36m",
            bold: "\x1b[1m",
            dim: "\x1b[2m",
            status: status_color,
            green: "\x1b[1;32m",
            yellow: "\x1b[1;33m",
            red: "\x1b[1;31m",
            magenta: "\x1b[1;35m",
            reset: "\x1b[0m",
        }
    }
}

const GAMING_LOGO: [&str; 16] = [
    r"      ╔═══════════════╗      ",
    r"    ╔═╝  ▄▄▄▄▄▄▄▄▄▄▄  ╚═╗    ",
    r"   ╔╝   █  ▄▄   ▄▄  █   ╚╗   ",
    r"   ║    █  ▀▀   ▀▀  █    ║   ",
    r"   ║  ╔═╩═══════════╩═╗  ║   ",
    r"   ║  ║  ♥  LIFE  ♥   ║  ║   ",
    r"   ║  ║  ▄█▄ ▄█▄ ▄█▄  ║  ║   ",
    r"   ║  ║   ▀   ▀   ▀   ║  ║   ",
    r"   ║  ╚═╦═══════════╦═╝  ║   ",
    r"   ║   ╔╩═══════════╩╗   ║   ",
    r"   ╚╗  ║  ◄►  ▲▼  ●  ║  ╔╝   ",
    r"    ╚═╗╚═════════════╝╔═╝    ",
    r"      ╚═══════════════╝      ",
    r"       [ HARDWARE HUD ]      ",
    r"                             ",
    r"                             ",
];

const CLASSIC_LOGO: [&str; 15] = [
    r"       .-------------.       ",
    r"      /  .--.   .--.  \      ",
    r"     |  |    \_/    |  |     ",
    r"   .-+--+-----------+--+-.   ",
    r"  |  |  _  _  _  _  _  |  |  ",
    r"  |  | | || || || || | |  |  ",
    r"  |  | |_||_||_||_||_| |  |  ",
    r"  |  |   LIFE  FETCH   |  |  ",
    r"  |  |  /\    /\    /\ |  |  ",
    r"  |  | /  \__/  \__/  \|  |  ",
    r"   '-+--+-----------+--+-'   ",
    r"     |  |  o  o  o  |  |     ",
    r"      \  '--'   '--'  /      ",
    r"       '-------------'       ",
    r"      HARDWARE LIFECYCLE     ",
];

const CLASSIC_LOGO_ROAST: [&str; 15] = [
    r"       .-------------.       ",
    r"      /  .--.   .--.  \      ",
    r"     |  |    \_/    |  |     ",
    r"   .-+--+-----------+--+-.   ",
    r"  |  |  _  _  _  _  _  |  |  ",
    r"  |  | | || || || || | |  |  ",
    r"  |  | |_||_||_||_||_| |  |  ",
    r"  |  |   LIFE  FETCH   |  |  ",
    r"  |  |  /\    /\    /\ |  |  ",
    r"  |  | /  \__/  \__/  \|  |  ",
    r"   '-+--+-----------+--+-'   ",
    r"     |  |  o  o  o  |  |     ",
    r"      \  '--'   '--'  /      ",
    r"       '-------------'       ",
    r"         HARDWARE EOL        ",
];

fn platform_label(report: &LifecycleReport) -> &'static str {
    if report.platform_date_confidence == "low" {
        "Est. platform date"
    } else {
        "CPU Launched"
    }
}

fn show_date_confidence(info: &mut Vec<String>, pal: &Palette, report: &LifecycleReport) {
    if report.platform_date_confidence == "low" {
        info.push(kv(pal, "Date confidence", &format!("Low • {}", report.platform_date_source)));
    }
}

#[allow(dead_code)]
pub fn render_gaming(
    hw: &SystemHardware,
    report: &LifecycleReport,
    caps: Option<&CapabilitiesReport>,
    no_color: bool,
    verbose: bool,
    roast: bool,
) -> String {
    render_gaming_with_options(hw, report, caps, no_color, verbose, roast, false)
}

pub fn render_gaming_with_options(
    hw: &SystemHardware,
    report: &LifecycleReport,
    caps: Option<&CapabilitiesReport>,
    no_color: bool,
    verbose: bool,
    roast: bool,
    all_models: bool,
) -> String {
    let pal = Palette::new(no_color, report.status, roast);
    let mut info: Vec<String> = Vec::new();

    // Header
    info.push(format!(
        "{}{}@{}{}  {}[LVL {} • {}]{}",
        pal.accent,
        hw.username,
        hw.hostname,
        pal.reset,
        pal.magenta,
        report.level,
        report.rpg_class,
        pal.reset
    ));
    info.push(format!("{}══════════════════════════════════════════════{}", pal.dim, pal.reset));

    // System Vitals
    info.push(kv(&pal, "OS", &format!("{} ({})", hw.os_name, hw.arch)));
    info.push(kv(&pal, "Rig", &format_host_label(hw)));
    info.push(kv(
        &pal,
        "CPU",
        &format!("{} ({}C/{}T)", hw.cpu_model, hw.cpu_cores, hw.cpu_threads),
    ));
    for gpu_line in format_gpu_lines(&hw.gpus) {
        info.push(kv(&pal, "GPU", &gpu_line));
    }

    let mem_used_gb = (hw.mem_total_mb.saturating_sub(hw.mem_available_mb)) as f64 / 1024.0;
    let mem_tot_gb = hw.mem_total_mb as f64 / 1024.0;
    let mem_pct = if hw.mem_total_mb > 0 {
        (mem_used_gb / mem_tot_gb) * 100.0
    } else {
        0.0
    };
    info.push(kv(
        &pal,
        "RAM",
        &format!(
            "{} {:.1}/{:.1} GiB",
            render_mini_bar(mem_pct, 10, &pal, false),
            mem_used_gb,
            mem_tot_gb
        ),
    ));

    if !hw.storage.is_empty() {
        let total_gb: u64 = hw.storage.iter().map(|d| d.size_gb).sum();
        let summary = if hw.storage.len() == 1 {
            format!("{} ({} GB)", hw.storage[0].model, hw.storage[0].size_gb)
        } else {
            format!("{} drives ({} GB total)", hw.storage.len(), total_gb)
        };
        info.push(kv(&pal, "Storage", &summary));
    }

    // Omarchy-inspired Power & Battery Telemetry
    if let Some(power_line) = format_power_telemetry(hw) {
        info.push(kv(&pal, "Power", &power_line));
    }

    info.push(kv(&pal, "Uptime", &format_uptime(hw.uptime_secs)));

    // Gaming Era / Lifecycle HUD
    info.push(String::new());
    if roast {
        info.push(format!("{}══[ HARDWARE HP & EOL ]═══════════════════════{}", pal.accent, pal.reset));
        let hearts = render_hearts(report.remaining_pct, 10, &pal);
        let hp_now = report.remaining_months.max(0);
        let status_tag = match report.status {
            LifeStatus::Healthy => "HEALTHY",
            LifeStatus::Aging => "AGING",
            LifeStatus::NearEol => "CRITICAL",
            LifeStatus::PastEol => "EXPIRED",
        };
        info.push(kv(
            &pal,
            "HP",
            &format!(
                "{} {}{}/{} MOS ({:.0}%) [{}]{}",
                hearts, pal.status, hp_now, report.total_months, report.remaining_pct, status_tag, pal.reset
            ),
        ));
        let rem_str = if report.remaining_months > 0 {
            format!("{} left", format_months_duration(report.remaining_months))
        } else {
            format!("expired {} ago", format_months_duration(report.remaining_months))
        };
        info.push(kv(
            &pal,
            "Timeline",
            &format!(
                "Born {} ({} old) → EOL {} ({})",
                report.platform_birth.format_ym(),
                format_months_duration(report.platform_age_months),
                report.system_eol.format_ym(),
                rem_str
            ),
        ));
        info.push(kv(&pal, "Limiter", &report.roast_bottleneck));
    } else {
        info.push(format!("{}══[ HARDWARE ERA & LIFECYCLE ]════════════════{}", pal.accent, pal.reset));
        if report.remaining_months > 0 {
            let hearts = render_hearts(report.remaining_pct, 10, &pal);
            let status_tag = report.status.as_str().to_uppercase();
            info.push(kv(
                &pal,
                "Era",
                &format!(
                    "{} {}{}/{} MOS ({:.0}%) [{}]{}",
                    hearts, pal.status, report.remaining_months, report.total_months, report.remaining_pct, status_tag, pal.reset
                ),
            ));
        } else {
            let stars = format!("[{}{}{}]", pal.status, "★".repeat(10), pal.reset);
            info.push(kv(
                &pal,
                "Era",
                &format!(
                    "{} {}+{} overtime [VETERAN]{}",
                    stars,
                    pal.status,
                    format_months_duration(report.overtime_months),
                    pal.reset
                ),
            ));
        }

        let rem_str = if report.remaining_months > 0 {
            format!("{} left", format_months_duration(report.remaining_months))
        } else {
            format!("+{} overtime", format_months_duration(report.overtime_months))
        };
        info.push(kv(
            &pal,
            "Timeline",
            &format!(
                "{} {} ({} old) | Typical Lifecycle {} ({})",
                platform_label(report),
                report.platform_birth.format_ym(),
                format_months_duration(report.platform_age_months),
                report.system_eol.format_ym(),
                rem_str
            ),
        ));
        if let Some(wear) = &report.physical_wear {
            info.push(kv(&pal, "Physical Wear", wear));
        }
    }

    show_date_confidence(&mut info, &pal, report);

    if !report.buffs.is_empty() {
        let joined = report
            .buffs
            .iter()
            .map(|b| format!("{}+ {}{}", pal.green, b, pal.reset))
            .collect::<Vec<_>>()
            .join("  ");
        info.push(kv(&pal, "Buffs", &joined));
    }

    let active_debuffs = if roast {
        &report.roast_debuffs
    } else {
        &report.debuffs
    };
    if !active_debuffs.is_empty() {
        let joined = active_debuffs
            .iter()
            .map(|d| format!("{}! {}{}", pal.red, d, pal.reset))
            .collect::<Vec<_>>()
            .join("  ");
        info.push(kv(&pal, "Debuffs", &joined));
    }

    if verbose {
        info.push(String::new());
        if roast {
            info.push(format!("{}══[ COMPONENT HP ]════════════════════════════{}", pal.accent, pal.reset));
        } else {
            info.push(format!("{}══[ COMPONENT LIFECYCLE ]═════════════════════{}", pal.accent, pal.reset));
        }
        for c in &report.components {
            let bar = render_mini_bar(c.remaining_pct, 10, &pal, true);
            let rem = if c.remaining_months > 0 {
                format!("{} left", format_months_duration(c.remaining_months))
            } else if roast {
                format!("expired {} ago", format_months_duration(c.remaining_months))
            } else {
                format!("+{} overtime", format_months_duration(c.remaining_months))
            };
            let date_label = if roast { "EOL" } else { "Typical" };
            info.push(kv(
                &pal,
                &c.name,
                &format!("{} {:>3.0}% | {} {} | {}", bar, c.remaining_pct, date_label, c.eol_date.format_ym(), rem),
            ));
        }
    }

    if let Some(c) = caps {
        info.push(String::new());
        info.push(format!("{}══[ CAPABILITIES: GAMING & LOCAL AI ]═════════{}", pal.accent, pal.reset));
        let g_bar = render_mini_bar(c.gaming_score as f64, 10, &pal, true);
        info.push(kv(
            &pal,
            "Gaming",
            &format!("{} {} ({}/100)", g_bar, c.gaming_tier, c.gaming_score),
        ));
        info.push(kv(&pal, "Rig Specs", &c.gaming_summary));
        info.push(kv(&pal, "AI Tier", &format!("{} [{}]", c.ai_tier, c.ai_backend)));
        if let Some(pool_note) = &c.gpu_pool_note {
            info.push(kv(&pal, "GPU Pool", pool_note));
        }
        if !c.unpooled_gpus.is_empty() {
            info.push(format!(
                "{}Not pooled: {} - different vendor/backend{}",
                pal.dim,
                c.unpooled_gpus.join(", "),
                pal.reset
            ));
        }
        info.push(kv(&pal, "GPU LLM", &c.max_gpu_llm));
        info.push(kv(&pal, "Hybrid", &c.max_hybrid_llm));
        info.push(format!(
            "{}LLM Fit @ {} ctx{} {}({}){}",
            pal.accent,
            format_context_label(c.context_length),
            pal.reset,
            pal.dim,
            overhead_label(c),
            pal.reset
        ));
        info.push(format!(
            "{}Note: tok/s are bandwidth-based estimates, not measured benchmarks{}",
            pal.dim, pal.reset
        ));
        for line in format_model_fit_lines_visible(&c.llm_models, &pal, verbose || all_models) {
            info.push(line);
        }
    }

    if !no_color {
        info.push(String::new());
        info.push(color_swatches());
    }

    join_columns(&GAMING_LOGO, &info, pal.status, pal.reset)
}

#[allow(dead_code)]
pub fn render_classic(
    hw: &SystemHardware,
    report: &LifecycleReport,
    caps: Option<&CapabilitiesReport>,
    no_color: bool,
    verbose: bool,
    roast: bool,
) -> String {
    render_classic_with_options(hw, report, caps, no_color, verbose, roast, false)
}

pub fn render_classic_with_options(
    hw: &SystemHardware,
    report: &LifecycleReport,
    caps: Option<&CapabilitiesReport>,
    no_color: bool,
    verbose: bool,
    roast: bool,
    all_models: bool,
) -> String {
    let pal = Palette::new(no_color, report.status, roast);
    let mut info: Vec<String> = Vec::new();

    let header = format!("{}{}@{}{}", pal.accent, hw.username, hw.hostname, pal.reset);
    let sep_len = hw.username.len() + 1 + hw.hostname.len();
    info.push(header);
    info.push(format!("{}{}{}", pal.dim, "-".repeat(sep_len), pal.reset));

    info.push(kv(&pal, "OS", &format!("{} ({})", hw.os_name, hw.arch)));
    info.push(kv(&pal, "Kernel", &hw.kernel));
    info.push(kv(&pal, "Host", &format_host_label(hw)));

    if let Some(bios_d) = hw.bios_date {
        let bios_str = if hw.bios_version.is_empty() {
            bios_d.format_iso()
        } else {
            format!("{} ({})", hw.bios_version, bios_d.format_iso())
        };
        info.push(kv(&pal, "BIOS", &bios_str));
    }

    info.push(kv(
        &pal,
        "CPU",
        &format!("{} ({}C/{}T)", hw.cpu_model, hw.cpu_cores, hw.cpu_threads),
    ));

    for gpu_line in format_gpu_lines(&hw.gpus) {
        info.push(kv(&pal, "GPU", &gpu_line));
    }

    let mem_used_gb = (hw.mem_total_mb.saturating_sub(hw.mem_available_mb)) as f64 / 1024.0;
    let mem_tot_gb = hw.mem_total_mb as f64 / 1024.0;
    info.push(kv(&pal, "Memory", &format!("{:.1} GiB / {:.1} GiB", mem_used_gb, mem_tot_gb)));

    if !hw.storage.is_empty() {
        let total_gb: u64 = hw.storage.iter().map(|d| d.size_gb).sum();
        let summary = if hw.storage.len() == 1 {
            format!("{} ({} GB)", hw.storage[0].model, hw.storage[0].size_gb)
        } else {
            format!("{} drives ({} GB total)", hw.storage.len(), total_gb)
        };
        info.push(kv(&pal, "Storage", &summary));
    }

    if let Some(power_line) = format_power_telemetry(hw) {
        info.push(kv(&pal, "Power", &power_line));
    }

    info.push(kv(&pal, "Uptime", &format_uptime(hw.uptime_secs)));

    info.push(String::new());
    info.push(format!("{}Hardware Lifecycle{}", pal.accent, pal.reset));
    if roast {
        info.push(kv(
            &pal,
            "Est. Born",
            &format!(
                "{} ({} old)",
                report.platform_birth.format_ym(),
                format_months_duration(report.platform_age_months)
            ),
        ));
        info.push(kv(&pal, "System EOL", &report.system_eol.format_ym()));

        let rem_str = if report.remaining_months > 0 {
            format!(
                "{}{} remaining ({}){}",
                pal.status,
                format_months_duration(report.remaining_months),
                report.status.roast_str(),
                pal.reset
            )
        } else {
            format!(
                "{}Expired {} ago ({}){}",
                pal.status,
                format_months_duration(report.remaining_months),
                report.status.roast_str(),
                pal.reset
            )
        };
        info.push(kv(&pal, "Remaining", &rem_str));

        let bar = render_mini_bar(report.remaining_pct, 18, &pal, true);
        info.push(kv(&pal, "Life Left", &format!("{} {:.0}%", bar, report.remaining_pct)));
        info.push(kv(&pal, "Bottleneck", &report.roast_bottleneck));
    } else {
        info.push(kv(
            &pal,
            platform_label(report),
            &format!(
                "{} ({} old)",
                report.platform_birth.format_ym(),
                format_months_duration(report.platform_age_months)
            ),
        ));
        info.push(kv(&pal, "Typical Lifecycle", &report.system_eol.format_ym()));

        let status_str = if report.remaining_months > 0 {
            format!(
                "{}{} remaining ({}){}",
                pal.status,
                format_months_duration(report.remaining_months),
                report.status.as_str(),
                pal.reset
            )
        } else {
            format!(
                "{}+{} overtime ({}){}",
                pal.status,
                format_months_duration(report.overtime_months),
                report.status.as_str(),
                pal.reset
            )
        };
        info.push(kv(&pal, "Status", &status_str));

        let bar = if report.remaining_months > 0 {
            format!("{} {:.0}%", render_mini_bar(report.remaining_pct, 18, &pal, true), report.remaining_pct)
        } else {
            format!("[{}{}{}] Overtime", pal.status, "★".repeat(18), pal.reset)
        };
        info.push(kv(&pal, "Era Progress", &bar));
        if let Some(wear) = &report.physical_wear {
            info.push(kv(&pal, "Physical Wear", wear));
        }
    }

    show_date_confidence(&mut info, &pal, report);

    if verbose {
        info.push(String::new());
        info.push(format!("{}Component Breakdown{}", pal.accent, pal.reset));
        for c in &report.components {
            let rem = if c.remaining_months > 0 {
                format!("{} left", format_months_duration(c.remaining_months))
            } else if roast {
                format!("expired {} ago", format_months_duration(c.remaining_months))
            } else {
                format!("+{} overtime", format_months_duration(c.remaining_months))
            };
            let date_label = if roast { "EOL" } else { "Typical" };
            info.push(kv(
                &pal,
                &c.name,
                &format!("{} {} | {} | {}", date_label, c.eol_date.format_ym(), rem, c.note),
            ));
        }
    }

    if let Some(c) = caps {
        info.push(String::new());
        info.push(format!("{}Gaming & Local AI Capabilities{}", pal.accent, pal.reset));
        info.push(kv(&pal, "Gaming", &format!("{} ({}/100)", c.gaming_tier, c.gaming_score)));
        info.push(kv(&pal, "AI Tier", &format!("{} [{}]", c.ai_tier, c.ai_backend)));
        if let Some(pool_note) = &c.gpu_pool_note {
            info.push(kv(&pal, "GPU Pool", pool_note));
        }
        if !c.unpooled_gpus.is_empty() {
            info.push(format!(
                "{}Not pooled: {} - different vendor/backend{}",
                pal.dim,
                c.unpooled_gpus.join(", "),
                pal.reset
            ));
        }
        info.push(kv(&pal, "GPU LLM", &c.max_gpu_llm));
        info.push(kv(&pal, "Hybrid", &c.max_hybrid_llm));
        info.push(format!(
            "{}LLM Fit @ {} ctx{} {}({}){}",
            pal.accent,
            format_context_label(c.context_length),
            pal.reset,
            pal.dim,
            overhead_label(c),
            pal.reset
        ));
        info.push(format!(
            "{}Note: tok/s are bandwidth-based estimates, not measured benchmarks{}",
            pal.dim, pal.reset
        ));
        for line in format_model_fit_lines_visible(&c.llm_models, &pal, verbose || all_models) {
            info.push(line);
        }
    }

    if !no_color {
        info.push(String::new());
        info.push(color_swatches());
    }

    let logo = if roast { &CLASSIC_LOGO_ROAST } else { &CLASSIC_LOGO };
    join_columns(logo, &info, pal.status, pal.reset)
}

fn join_columns(logo: &[&str], info: &[String], logo_color: &str, reset: &str) -> String {
    let max_lines = logo.len().max(info.len());
    let mut out = String::new();
    out.push('\n');
    for i in 0..max_lines {
        let left = if i < logo.len() {
            format!("{}{}{}", logo_color, logo[i], reset)
        } else {
            " ".repeat(29)
        };
        let right = info.get(i).map(|s| s.as_str()).unwrap_or("");
        out.push_str(&format!(" {}   {}\n", left, right));
    }
    out.push('\n');
    out
}

fn format_host_label(hw: &SystemHardware) -> String {
    match (hw.vendor.is_empty(), hw.product_name.is_empty()) {
        (false, false) => {
            if hw.product_name.to_lowercase().starts_with(&hw.vendor.to_lowercase()) {
                format!("{} ({})", hw.product_name, hw.chassis.as_str())
            } else {
                format!("{} {} ({})", hw.vendor, hw.product_name, hw.chassis.as_str())
            }
        }
        (true, false) => format!("{} ({})", hw.product_name, hw.chassis.as_str()),
        _ => hw.chassis.as_str().to_string(),
    }
}

fn format_power_telemetry(hw: &SystemHardware) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(bat) = hw.batteries.first() {
        let cap = bat.capacity_pct.map(|c| format!("{}% ", c)).unwrap_or_default();
        parts.push(format!("{}{}", cap, bat.status));
        if let Some(w) = bat.power_watts {
            parts.push(format!("{:.1}W", w));
        }
        if let Some(mins) = bat.time_remaining_mins {
            parts.push(format!("{}h {}m left", mins / 60, mins % 60));
        }
        parts.push(match bat.health_pct {
            Some(health) => format!("{:.0}% health", health),
            None => "health unknown".to_string(),
        });
        if let Some(cyc) = bat.cycle_count {
            parts.push(format!("{} cycles", cyc));
        }
        if let Some(lim) = bat.charge_limit_pct {
            parts.push(format!("{}% cap", lim));
        }
    }
    if let Some(prof) = &hw.power_profile {
        parts.push(format!("profile: {}", prof));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" • "))
    }
}

fn format_context_label(ctx: u32) -> String {
    if ctx % 1024 == 0 {
        format!("{}k", ctx / 1024)
    } else {
        ctx.to_string()
    }
}

fn overhead_label(c: &CapabilitiesReport) -> String {
    if c.gpu_count > 1 {
        "weights + FP16 KV + 0.8G overhead + 0.5G per extra GPU".to_string()
    } else {
        "weights + FP16 KV + 0.8G overhead".to_string()
    }
}

fn verdict_color<'a>(verdict: &str, pal: &'a Palette) -> &'a str {
    match verdict {
        "GPU" => pal.green,
        "GPU (Tight)" | "CPU" => pal.yellow,
        "Hybrid" => pal.accent,
        _ => pal.red,
    }
}

fn format_verdict_tag(fit: &ModelFit, pal: &Palette) -> String {
    let col = verdict_color(&fit.verdict, pal);
    if fit.gpus_used > 1 {
        format!("{}[{} x{}]{}", col, fit.verdict, fit.gpus_used, pal.reset)
    } else {
        format!("{}[{}]{}", col, fit.verdict, pal.reset)
    }
}

fn format_tok_s_range(lo: f64, hi: f64) -> String {
    let lo = lo.max(0.0);
    let hi = hi.max(lo);
    if hi < 1.0 {
        format!("~{:.1}-{:.1} tok/s", lo, hi)
    } else if hi < 10.0 {
        let lo_r = lo.round().max(1.0);
        let hi_r = hi.round().max(lo_r);
        format!("~{:.0}-{:.0} tok/s", lo_r, hi_r)
    } else {
        format!("~{:.0}-{:.0} tok/s", lo.round(), hi.round())
    }
}

fn format_speed_suffix(fit: &ModelFit) -> String {
    match (fit.tok_s_min, fit.tok_s_max) {
        (Some(lo), Some(hi)) => {
            let range = format_tok_s_range(lo, hi);
            match &fit.speed_tier {
                Some(tier) => format!(" {} ({})", range, tier),
                None => format!(" {}", range),
            }
        }
        _ => String::new(),
    }
}

fn visible_width(s: &str) -> usize {
    let mut width = 0usize;
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                while let Some(&next) = chars.peek() {
                    chars.next();
                    if next.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            width += 1;
        }
    }
    width
}

fn format_model_fit_lines_visible(
    fits: &[ModelFit],
    pal: &Palette,
    show_all: bool,
) -> Vec<String> {
    let all_pairs: Vec<&[ModelFit]> = fits.chunks(2).collect();
    let has_featured = all_pairs
        .iter()
        .any(|pair| pair.first().is_some_and(|fit| fit.featured));
    let visible_pairs: Vec<&[ModelFit]> = if show_all || !has_featured {
        all_pairs.clone()
    } else {
        all_pairs
            .iter()
            .copied()
            .filter(|pair| pair.first().is_some_and(|fit| fit.featured))
            .collect()
    };
    if visible_pairs.is_empty() {
        return Vec::new();
    }

    let rows: Vec<(&[ModelFit], String)> = visible_pairs
        .iter()
        .map(|pair| {
            let q4 = &pair[0];
            let q4_str = format!(
                "Q4_K_M: {:.1}+{:.1}KV={:.1}G {}{}",
                q4.weights_gb,
                q4.kv_cache_gb,
                q4.total_gb,
                format_verdict_tag(q4, pal),
                format_speed_suffix(q4)
            );
            (*pair, q4_str)
        })
        .collect();

    let model_width = rows
        .iter()
        .map(|(pair, _)| visible_width(&pair[0].model))
        .max()
        .unwrap_or(0)
        .max(13);
    let q4_width = rows
        .iter()
        .map(|(_, q4_str)| visible_width(q4_str))
        .max()
        .unwrap_or(0);

    let mut lines = Vec::with_capacity(rows.len() + usize::from(!show_all));
    for (pair, q4_str) in &rows {
        let q4 = &pair[0];
        let model_pad = model_width.saturating_sub(visible_width(&q4.model));
        let q4_pad = q4_width.saturating_sub(visible_width(q4_str));
        let q8_suffix = if let Some(q8) = pair.get(1) {
            format!(
                "  |  Q8: {:.1}+{:.1}KV={:.1}G {}{}",
                q8.weights_gb,
                q8.kv_cache_gb,
                q8.total_gb,
                format_verdict_tag(q8, pal),
                format_speed_suffix(q8)
            )
        } else {
            String::new()
        };
        lines.push(format!(
            "{}{}{}{} {}{}{}",
            pal.bold,
            q4.model,
            " ".repeat(model_pad),
            pal.reset,
            q4_str,
            " ".repeat(q4_pad),
            q8_suffix
        ));
    }

    let hidden = all_pairs.len().saturating_sub(visible_pairs.len());
    if !show_all && hidden > 0 {
        lines.push(format!(
            "{}Showing {} featured tiers; use --all-models for full catalog{}",
            pal.dim,
            visible_pairs.len(),
            pal.reset
        ));
    }
    lines
}

fn kv(pal: &Palette, key: &str, val: &str) -> String {
    format!("{}{}:{}{} {}", pal.accent, key, pal.reset, pal.bold, val) + pal.reset
}

fn render_hearts(pct: f64, count: usize, pal: &Palette) -> String {
    let filled = ((pct / 100.0) * count as f64).round().clamp(0.0, count as f64) as usize;
    let empty = count - filled;
    format!(
        "[{}{}{}{}{}]",
        pal.status,
        "♥".repeat(filled),
        pal.dim,
        "♡".repeat(empty),
        pal.reset
    )
}

fn render_mini_bar(pct: f64, width: usize, pal: &Palette, life_mode: bool) -> String {
    let filled = ((pct / 100.0) * width as f64).round().clamp(0.0, width as f64) as usize;
    let empty = width - filled;
    let bar_color = if life_mode {
        if pct > 35.0 {
            pal.green
        } else if pct >= 15.0 {
            pal.yellow
        } else {
            pal.red
        }
    } else {
        pal.accent
    };
    format!(
        "[{}{}{}{}{}]",
        bar_color,
        "█".repeat(filled),
        pal.dim,
        "░".repeat(empty),
        pal.reset
    )
}

fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    if days > 0 {
        format!("{}d {}h {}m", days, hours, mins)
    } else if hours > 0 {
        format!("{}h {}m", hours, mins)
    } else {
        format!("{}m", mins)
    }
}

fn color_swatches() -> String {
    let mut s = String::new();
    for code in 40..=47 {
        s.push_str(&format!("\x1b[{}m   \x1b[0m", code));
    }
    s
}

pub fn render_json(
    hw: &SystemHardware,
    report: &LifecycleReport,
    caps: Option<&CapabilitiesReport>,
) -> String {
    let comps: Vec<String> = report
        .components
        .iter()
        .map(|c| {
            format!(
                r#"    {{ "name": "{}", "born": "{}", "eol": "{}", "remaining_months": {}, "remaining_pct": {:.1}, "note": "{}" }}"#,
                esc(&c.name),
                c.birth_date.format_iso(),
                c.eol_date.format_iso(),
                c.remaining_months,
                c.remaining_pct,
                esc(&c.note)
            )
        })
        .collect();

    let gpus_json = if hw.gpus.is_empty() {
        "[]".to_string()
    } else {
        let items: Vec<String> = hw
            .gpus
            .iter()
            .map(|g| {
                let vram_str = g
                    .vram_mb
                    .filter(|&m| m > 0)
                    .map(|m| format!("{:.1}", m as f64 / 1024.0))
                    .unwrap_or_else(|| "null".to_string());
                let bus_str = g
                    .bus_id
                    .as_ref()
                    .map(|b| format!("\"{}\"", esc(b)))
                    .unwrap_or_else(|| "null".to_string());
                format!(
                    r#"    {{ "name": "{}", "vendor": "{}", "discrete": {}, "vram_gb": {}, "unified_memory": {}, "bus_id": {} }}"#,
                    esc(&g.name),
                    g.vendor.as_str(),
                    g.discrete,
                    vram_str,
                    g.unified_memory,
                    bus_str
                )
            })
            .collect();
        format!("[\n{}\n  ]", items.join(",\n"))
    };

    let caps_json = if let Some(c) = caps {
        let models_json: Vec<String> = c
            .llm_models
            .iter()
            .map(|m| {
                let tok_min = m
                    .tok_s_min
                    .map(|v| format!("{:.1}", v))
                    .unwrap_or_else(|| "null".to_string());
                let tok_max = m
                    .tok_s_max
                    .map(|v| format!("{:.1}", v))
                    .unwrap_or_else(|| "null".to_string());
                let speed_tier = m
                    .speed_tier
                    .as_ref()
                    .map(|tier| format!("\"{}\"", esc(tier)))
                    .unwrap_or_else(|| "null".to_string());
                format!(
                    r#"      {{ "model": "{}", "quant": "{}", "weights_gb": {:.1}, "kv_cache_gb": {:.2}, "overhead_gb": {:.1}, "total_gb": {:.1}, "verdict": "{}", "gpus_used": {}, "tok_s_min": {}, "tok_s_max": {}, "speed_tier": {}, "featured": {} }}"#,
                    esc(&m.model),
                    esc(&m.quant),
                    m.weights_gb,
                    m.kv_cache_gb,
                    m.overhead_gb,
                    m.total_gb,
                    esc(&m.verdict),
                    m.gpus_used,
                    tok_min,
                    tok_max,
                    speed_tier,
                    m.featured
                )
            })
            .collect();
        let unpooled_json: Vec<String> = c
            .unpooled_gpus
            .iter()
            .map(|s| format!("\"{}\"", esc(s)))
            .collect();
        format!(
            r#",
  "capabilities": {{
    "gaming_tier": "{}",
    "gaming_score": {},
    "gaming_summary": "{}",
    "ai_tier": "{}",
    "ai_backend": "{}",
    "vram_gb": {},
    "vram_pooled_gb": {},
    "vram_best_gb": {},
    "gpu_count": {},
    "unpooled_gpus": [{}],
    "context_length": {},
    "max_gpu_llm": "{}",
    "max_hybrid_llm": "{}",
    "recommended_models": "{}",
    "llm_models": [
{}
    ]
  }}"#,
            esc(&c.gaming_tier),
            c.gaming_score,
            esc(&c.gaming_summary),
            esc(&c.ai_tier),
            esc(&c.ai_backend),
            c.vram_gb
                .map(|v| format!("{:.1}", v))
                .unwrap_or_else(|| "null".to_string()),
            c.vram_pooled_gb
                .map(|v| format!("{:.1}", v))
                .unwrap_or_else(|| "null".to_string()),
            c.vram_best_gb
                .map(|v| format!("{:.1}", v))
                .unwrap_or_else(|| "null".to_string()),
            c.gpu_count,
            unpooled_json.join(", "),
            c.context_length,
            esc(&c.max_gpu_llm),
            esc(&c.max_hybrid_llm),
            esc(&c.recommended_models),
            models_json.join(",\n")
        )
    } else {
        String::new()
    };

    format!(
        r#"{{
  "host": "{}@{}",
  "os": "{}",
  "chassis": "{}",
  "rpg_class": "{}",
  "level": {},
  "cpu": "{}",
  "gpus": {},
  "power_profile": {},
  "battery_health_pct": {},
  "platform_born": "{}",
  "platform_date_source": "{}",
  "platform_date_confidence": "{}",
  "platform_age_months": {},
  "system_eol": "{}",
  "remaining_months": {},
  "overtime_months": {},
  "remaining_pct": {:.1},
  "status": "{}",
  "status_label": "{}",
  "bottleneck": "{}",
  "components": [
{}
  ]{}
}}"#,
        esc(&hw.username),
        esc(&hw.hostname),
        esc(&hw.os_name),
        hw.chassis.as_str(),
        esc(&report.rpg_class),
        report.level,
        esc(&hw.cpu_model),
        gpus_json,
        hw.power_profile
            .as_ref()
            .map(|p| format!("\"{}\"", esc(p)))
            .unwrap_or_else(|| "null".to_string()),
        hw.batteries.first()
            .and_then(|bat| bat.health_pct)
            .map(|pct| format!("{:.1}", pct))
            .unwrap_or_else(|| "null".to_string()),
        report.platform_birth.format_iso(),
        esc(report.platform_date_source),
        report.platform_date_confidence,
        report.platform_age_months,
        report.system_eol.format_iso(),
        report.remaining_months,
        report.overtime_months,
        report.remaining_pct,
        report.status.as_str(),
        report.status.as_str(),
        esc(&report.bottleneck),
        comps.join(",\n"),
        caps_json
    )
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_gpu_model_fit_line_unchanged() {
        let pal = Palette::new(true, LifeStatus::Healthy, false);
        let fits = vec![
            ModelFit {
                model: "Qwen 2.5 32B".to_string(),
                quant: "Q4_K_M".to_string(),
                weights_gb: 19.9,
                kv_cache_gb: 2.0,
                overhead_gb: 0.8,
                total_gb: 22.7,
                verdict: "GPU (Tight)".to_string(),
                gpus_used: 1,
                tok_s_min: None,
                tok_s_max: None,
                speed_tier: None,
                featured: false,
            },
            ModelFit {
                model: "Qwen 2.5 32B".to_string(),
                quant: "Q8".to_string(),
                weights_gb: 34.8,
                kv_cache_gb: 2.0,
                overhead_gb: 0.8,
                total_gb: 37.6,
                verdict: "Hybrid".to_string(),
                gpus_used: 1,
                tok_s_min: None,
                tok_s_max: None,
                speed_tier: None,
                featured: false,
            },
        ];
        let lines = format_model_fit_lines_visible(&fits, &pal, true);
        assert_eq!(
            lines,
            vec!["Qwen 2.5 32B  Q4_K_M: 19.9+2.0KV=22.7G [GPU (Tight)]  |  Q8: 34.8+2.0KV=37.6G [Hybrid]"]
        );

        let pal_color = Palette::new(false, LifeStatus::Healthy, false);
        assert_eq!(verdict_color("GPU", &pal_color), pal_color.green);
        assert_eq!(verdict_color("GPU (Tight)", &pal_color), pal_color.yellow);
        assert_eq!(verdict_color("Hybrid", &pal_color), pal_color.accent);
        assert_eq!(verdict_color("No Fit", &pal_color), pal_color.red);
    }

    fn fit(
        model: &str,
        quant: &str,
        weights_gb: f64,
        verdict: &str,
        speed: Option<(f64, f64, &str)>,
        featured: bool,
    ) -> ModelFit {
        ModelFit {
            model: model.to_string(),
            quant: quant.to_string(),
            weights_gb,
            kv_cache_gb: 1.0,
            overhead_gb: 0.8,
            total_gb: weights_gb + 1.8,
            verdict: verdict.to_string(),
            gpus_used: 1,
            tok_s_min: speed.map(|(lo, _, _)| lo),
            tok_s_max: speed.map(|(_, hi, _)| hi),
            speed_tier: speed.map(|(_, _, tier)| tier.to_string()),
            featured,
        }
    }

    #[test]
    fn featured_filtering_defaults_compact_and_all_shows_everything() {
        let pal = Palette::new(true, LifeStatus::Healthy, false);
        let fits = vec![
            fit("Featured A", "Q4_K_M", 5.0, "GPU", None, true),
            fit("Featured A", "Q8", 8.0, "GPU", None, true),
            fit("Hidden B", "Q4_K_M", 10.0, "GPU", None, false),
            fit("Hidden B", "Q8", 16.0, "GPU (Tight)", None, false),
        ];

        let compact = format_model_fit_lines_visible(&fits, &pal, false);
        assert_eq!(compact.len(), 2);
        assert!(compact[0].contains("Featured A"));
        assert!(compact.iter().all(|l| !l.contains("Hidden B")));
        assert!(compact[1].contains("Showing 1 featured tiers; use --all-models for full catalog"));

        let all = format_model_fit_lines_visible(&fits, &pal, true);
        assert_eq!(all.len(), 2);
        assert!(all[0].contains("Featured A"));
        assert!(all[1].contains("Hidden B"));
        assert!(all.iter().all(|l| !l.contains("Showing")));

        // A custom catalog with no featured flags stays fully visible.
        let unfeatured: Vec<ModelFit> = fits
            .into_iter()
            .map(|mut f| {
                f.featured = false;
                f
            })
            .collect();
        let all_unfeatured = format_model_fit_lines_visible(&unfeatured, &pal, false);
        assert_eq!(all_unfeatured.len(), 2);
        assert!(all_unfeatured.iter().all(|l| !l.contains("Showing")));
    }

    fn strip_ansi(s: &str) -> String {
        let mut out = String::new();
        let mut escape = false;
        for ch in s.chars() {
            if ch == '\x1b' {
                escape = true;
            } else if escape {
                if ch.is_ascii_alphabetic() {
                    escape = false;
                }
            } else {
                out.push(ch);
            }
        }
        out
    }

    #[test]
    fn model_columns_align_visually_with_ansi_and_varying_widths() {
        let pal = Palette::new(false, LifeStatus::Healthy, false);
        let fits = vec![
            fit("Qwen3 8B", "Q4_K_M", 5.0, "GPU", Some((100.0, 130.0, "fast")), false),
            fit("Qwen3 8B", "Q8", 8.0, "GPU (Tight)", Some((60.0, 90.0, "fast")), false),
            fit(
                "Generic 30B-A3B MoE",
                "Q4_K_M",
                18.6,
                "Hybrid",
                Some((35.0, 50.0, "usable")),
                false,
            ),
            fit("Generic 30B-A3B MoE", "Q8", 32.0, "No Fit", None, false),
            fit("Llama 3.3 70B", "Q4_K_M", 42.5, "GPU (Tight)", Some((2.0, 3.0, "crawl")), false),
            fit("Llama 3.3 70B", "Q8", 75.0, "No Fit", None, false),
        ];
        let lines = format_model_fit_lines_visible(&fits, &pal, true);
        assert_eq!(lines.len(), 3);
        let plain: Vec<String> = lines.iter().map(|l| strip_ansi(l)).collect();
        assert!(plain.iter().all(|l| !l.contains('\x1b')));

        let q4_cols: Vec<usize> = plain
            .iter()
            .map(|l| l.find("Q4_K_M:").expect("Q4 label"))
            .collect();
        let pipe_cols: Vec<usize> = plain
            .iter()
            .map(|l| l.find("  |  Q8:").expect("divider"))
            .collect();
        assert!(q4_cols.iter().all(|&c| c == q4_cols[0]), "Q4 cols {q4_cols:?}");
        assert!(pipe_cols.iter().all(|&c| c == pipe_cols[0]), "pipe cols {pipe_cols:?}");
        assert!(
            plain.iter().any(|l| l.contains("Generic 30B-A3B MoE")),
            "long model name should be present"
        );
        assert!(
            plain[0].contains("[GPU (Tight)]"),
            "wide verdict badge should be present"
        );
    }

    use crate::date::SimpleDate;
    use crate::lifecycle::evaluate_lifecycle;
    use crate::probe::{BatteryInfo, ChassisKind};

    fn laptop() -> SystemHardware {
        SystemHardware {
            username: "bhanu".to_string(),
            hostname: "yash".to_string(),
            os_name: "Omarchy".to_string(),
            kernel: "6.12".to_string(),
            arch: "x86_64".to_string(),
            uptime_secs: 7200,
            vendor: "Dell".to_string(),
            product_name: "XPS 13 9380".to_string(),
            bios_version: "1.0".to_string(),
            bios_date: None,
            chassis: ChassisKind::Laptop,
            cpu_model: "Intel(R) Core(TM) i7-8565U CPU @ 1.80GHz".to_string(),
            cpu_cores: 4,
            cpu_threads: 8,
            mem_total_mb: 16000,
            mem_available_mb: 10000,
            gpus: vec![],
            storage: vec![],
            batteries: vec![BatteryInfo {
                name: "BAT0".to_string(),
                health_pct: Some(44.0),
                cycle_count: None,
                status: "Full".to_string(),
                capacity_pct: Some(100),
                power_watts: None,
                charge_limit_pct: Some(90),
                time_remaining_mins: None,
            }],
            power_profile: None,
        }
    }

    #[test]
    fn missing_health_preserves_charge_without_inventing_wear_or_lifetime() {
        let mut hw = laptop();
        hw.batteries[0].health_pct = None;
        hw.batteries[0].cycle_count = Some(42);
        hw.chassis = ChassisKind::Unknown;
        let report = evaluate_lifecycle(&hw, SimpleDate::new(2026, 12, 11));
        assert!(report.physical_wear.is_none());
        assert!(!report.components.iter().any(|c| c.name.contains("Battery")));
        for roast in [false, true] {
            for output in [
                render_gaming(&hw, &report, None, true, true, roast),
                render_classic(&hw, &report, None, true, true, roast),
            ] {
                assert!(output.contains("100% Full • health unknown • 42 cycles"));
                assert!(output.contains("(Unknown)"));
                assert!(!output.contains("100% health"));
                assert!(!output.contains("Battery Wear"));
                assert!(!output.contains("Battery (BAT0)"));
            }
        }
        let json = render_json(&hw, &report, None);
        assert!(json.contains(r#""battery_health_pct": null"#));
        assert!(json.contains(r#""chassis": "Unknown""#));
        assert!(!json.contains("Battery (BAT0)"));
    }

    #[test]
    fn battery_estimate_carries_into_next_year() {
        let today = SimpleDate::new(2026, 12, 11);
        let mut hw = laptop();
        for (health, months) in [(60.0, 0), (73.0, 5), (80.0, 16), (100.0, 48)] {
            hw.batteries[0].health_pct = Some(health);
            let report = evaluate_lifecycle(&hw, today);
            let battery = report.components.last().unwrap();
            assert_eq!(battery.remaining_months, months);
            assert_eq!(today.months_until(battery.eol_date), months);
        }
    }

    #[test]
    fn unknown_cpu_dates_are_labelled_in_every_format() {
        let mut hw = laptop();
        hw.cpu_model = "Unknown CPU".into();
        for bios in [None, Some(SimpleDate::new(2023, 1, 1))] {
            hw.bios_date = bios;
            let report = evaluate_lifecycle(&hw, SimpleDate::new(2026, 12, 11));
            let source = if bios.is_some() { "BIOS date estimate" } else { "Assumed age of two years" };
            for roast in [false, true] {
                for output in [
                    render_gaming(&hw, &report, None, true, false, roast),
                    render_classic(&hw, &report, None, true, false, roast),
                ] {
                    assert!(!output.contains("CPU Launched"));
                    assert!(output.contains(&format!("Date confidence: Low • {}", source)));
                }
            }
            let json = render_json(&hw, &report, None);
            assert!(json.contains(r#""platform_date_confidence": "low""#));
            assert!(json.contains(source));
        }
    }

    #[test]
    fn default_respects_veteran_hardware_and_roast_restores_eol() {
        let hw = laptop();
        let report = evaluate_lifecycle(&hw, SimpleDate::new(2026, 12, 11));
        assert_eq!(report.platform_date_confidence, "medium");

        // Default mode: celebratory Veteran framing + distinct Physical Wear
        let hud = render_gaming(&hw, &report, None, true, false, false);
        assert!(hud.contains("HARDWARE ERA & LIFECYCLE"));
        assert!(hud.contains("[VETERAN]"));
        assert!(hud.contains("overtime"));
        assert!(hud.contains("CPU Launched Aug 2018"));
        assert!(hud.contains("Physical Wear: Battery BAT0 (44% design capacity"));
        assert!(hud.contains("Silicon Veteran"));
        assert!(!hud.contains("EXPIRED"));
        assert!(!hud.contains("Past Rated EOL"));

        // Roast mode: cheeky EOL/EXPIRED framing
        let hud_roast = render_gaming(&hw, &report, None, true, false, true);
        assert!(hud_roast.contains("HARDWARE HP & EOL"));
        assert!(hud_roast.contains("[EXPIRED]"));
        assert!(hud_roast.contains("Past Rated EOL"));

        // Classic default vs roast
        let classic = render_classic(&hw, &report, None, true, false, false);
        assert!(classic.contains("Typical Lifecycle:"));
        assert!(classic.contains("Era Progress:"));
        assert!(classic.contains("HARDWARE LIFECYCLE"));
        let classic_roast = render_classic(&hw, &report, None, true, false, true);
        assert!(classic_roast.contains("System EOL:"));
        assert!(classic_roast.contains("HARDWARE EOL"));

        // JSON preserves backward-compatible keys and adds overtime_months / status_label
        let json = render_json(&hw, &report, None);
        assert!(json.contains("\"system_eol\":"));
        assert!(json.contains("\"remaining_months\":"));
        assert!(json.contains("\"overtime_months\":"));
        assert!(json.contains("\"remaining_pct\":"));
        assert!(json.contains("\"status\": \"Veteran\""));
        assert!(json.contains("\"status_label\": \"Veteran\""));
    }
}
