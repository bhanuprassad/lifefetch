#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Apple,
    Other,
}

impl GpuVendor {
    pub fn as_str(&self) -> &'static str {
        match self {
            GpuVendor::Nvidia => "nvidia",
            GpuVendor::Amd => "amd",
            GpuVendor::Intel => "intel",
            GpuVendor::Apple => "apple",
            GpuVendor::Other => "other",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuInfo {
    pub name: String,
    pub vendor: GpuVendor,
    pub discrete: bool,
    pub vram_mb: Option<u64>,
    pub unified_memory: bool,
    pub bus_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub struct NvidiaCard {
    pub index: u32,
    pub name: String,
    pub vram_mb: u64,
    pub bus_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub struct DrmCard {
    pub vendor: GpuVendor,
    pub vram_mb: Option<u64>,
    pub bus_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub struct GpuGroup {
    pub name: String,
    pub count: usize,
    pub vram_mb_each: Option<u64>,
    pub discrete: bool,
    pub unified_memory: bool,
}

pub fn vendor_from_name(name: &str) -> GpuVendor {
    let lower = name.to_lowercase();
    if lower.contains("nvidia")
        || lower.contains("geforce")
        || lower.contains("rtx")
        || lower.contains("gtx")
        || lower.contains("quadro")
        || lower.contains("tesla")
    {
        GpuVendor::Nvidia
    } else if lower.contains("amd")
        || lower.contains("radeon")
        || lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|tok| tok == "ati")
    {
        GpuVendor::Amd
    } else if lower.contains("intel") {
        GpuVendor::Intel
    } else if lower.contains("apple") {
        GpuVendor::Apple
    } else {
        GpuVendor::Other
    }
}

#[allow(dead_code)]
pub fn vendor_from_pci_id(hex: &str) -> GpuVendor {
    match hex.trim().to_lowercase().as_str() {
        "0x10de" => GpuVendor::Nvidia,
        "0x1002" => GpuVendor::Amd,
        "0x8086" => GpuVendor::Intel,
        _ => GpuVendor::Other,
    }
}

pub fn clean_gpu_name(raw: &str) -> String {
    let s = raw.trim();
    let lower = s.to_lowercase();
    if let Some(idx) = lower.rfind(" (rev ") {
        if s.ends_with(')') {
            return s[..idx].trim_end().to_string();
        }
    }
    s.to_string()
}

pub fn normalize_pci_bus_id(raw: &str) -> Option<String> {
    let s = raw.trim().to_lowercase();
    let parts: Vec<&str> = s.split(':').collect();
    let (domain_str, bus_str, dev_func) = match parts.len() {
        2 => ("0000", parts[0], parts[1]),
        3 => (parts[0], parts[1], parts[2]),
        _ => return None,
    };

    if domain_str.is_empty()
        || domain_str.len() > 8
        || !domain_str.chars().all(|c| c.is_ascii_hexdigit())
    {
        return None;
    }
    let domain_val = u32::from_str_radix(domain_str, 16).ok()?;
    let domain = format!("{:04x}", domain_val & 0xffff);

    if bus_str.len() != 2 || !bus_str.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }

    let (dev, func) = dev_func.split_once('.')?;
    if dev.len() != 2
        || !dev.chars().all(|c| c.is_ascii_hexdigit())
        || func.len() != 1
        || !func.chars().all(|c| c.is_ascii_hexdigit())
    {
        return None;
    }

    Some(format!("{}:{}:{}.{}", domain, bus_str, dev, func))
}

fn contains_word_arc(lower: &str) -> bool {
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| tok == "arc")
}

fn is_amd_mobile_apu_model(lower: &str) -> bool {
    // Matches mobile APU graphics names like "Radeon 780M", "Radeon 680M", "Radeon 760M", "Radeon 890M"
    if !lower.contains("radeon") {
        return false;
    }
    for tok in lower.split(|c: char| !c.is_ascii_alphanumeric()) {
        if tok.len() == 4 && tok.ends_with('m') {
            let b = tok.as_bytes();
            if matches!(b[0], b'6' | b'7' | b'8')
                && b[1].is_ascii_digit()
                && b[2] == b'0'
            {
                return true;
            }
        }
    }
    false
}

pub fn classify_discrete(vendor: GpuVendor, name: &str, vram_mb: Option<u64>) -> bool {
    let lower = name.to_lowercase();
    match vendor {
        GpuVendor::Nvidia => !lower.contains("jetson") && !lower.contains("tegra"),
        GpuVendor::Intel => {
            contains_word_arc(&lower)
                || lower.contains("dg1")
                || lower.contains("dg2")
                || lower.contains("data center gpu")
                || lower.contains("ponte vecchio")
                || lower.contains("flex")
        }
        GpuVendor::Amd => {
            if lower.contains("radeon rx")
                || lower.contains("radeon pro")
                || lower.contains("radeon vii")
                || lower.contains("instinct")
                || lower.contains("firepro")
                || (lower.contains("navi") && lower.contains("rx"))
            {
                true
            } else if lower.contains("radeon graphics")
                || (lower.contains("vega")
                    && (lower.contains("mobile") || lower.contains("graphics")))
                || is_amd_mobile_apu_model(&lower)
            {
                false
            } else {
                vram_mb.unwrap_or(0) >= 2048
            }
        }
        GpuVendor::Apple | GpuVendor::Other => false,
    }
}

#[allow(dead_code)]
pub fn parse_lspci_gpus(text: &str) -> Vec<GpuInfo> {
    const MARKERS: [&str; 3] = [
        "VGA compatible controller:",
        "3D controller:",
        "Display controller:",
    ];

    let mut gpus = Vec::new();
    for line in text.lines() {
        let Some(marker) = MARKERS.iter().find(|&&m| line.contains(m)) else {
            continue;
        };
        let bus_id = line.split_whitespace().next().and_then(normalize_pci_bus_id);
        let Some((_, after)) = line.split_once(marker) else {
            continue;
        };
        let name = clean_gpu_name(after);
        if name.is_empty() {
            continue;
        }
        let vendor = vendor_from_name(&name);
        let discrete = classify_discrete(vendor, &name, None);
        gpus.push(GpuInfo {
            name,
            vendor,
            discrete,
            vram_mb: None,
            unified_memory: false,
            bus_id,
        });
    }
    gpus
}

#[allow(dead_code)]
pub fn parse_nvidia_smi_cards(text: &str) -> Vec<NvidiaCard> {
    let mut cards = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let fields: Vec<&str> = trimmed.split(',').map(str::trim).collect();
        if fields.len() < 4 {
            continue;
        }
        let Ok(index) = fields[0].parse::<u32>() else {
            continue;
        };
        let bus_id = normalize_pci_bus_id(fields[fields.len() - 1]);
        let mem_str = fields[fields.len() - 2];
        let vram_mb = mem_str.parse::<u64>().unwrap_or(0);
        let name = clean_gpu_name(&fields[1..fields.len() - 2].join(", "));
        if name.is_empty() {
            continue;
        }
        cards.push(NvidiaCard {
            index,
            name,
            vram_mb,
            bus_id,
        });
    }
    cards
}

#[allow(dead_code)]
pub fn parse_drm_card(
    card_name: &str,
    vendor_hex: &str,
    vram_bytes: Option<u64>,
    uevent: &str,
) -> Option<DrmCard> {
    if !card_name.starts_with("card") || card_name.contains('-') {
        return None;
    }
    let vendor = vendor_from_pci_id(vendor_hex);
    let vram_mb = vram_bytes.filter(|&b| b > 0).map(|b| b / (1024 * 1024));
    let bus_id = uevent.lines().find_map(|line| {
        line.trim()
            .strip_prefix("PCI_SLOT_NAME=")
            .and_then(normalize_pci_bus_id)
    });
    Some(DrmCard {
        vendor,
        vram_mb,
        bus_id,
    })
}

#[allow(dead_code)]
fn generic_vendor_name(vendor: GpuVendor) -> &'static str {
    match vendor {
        GpuVendor::Nvidia => "NVIDIA GPU",
        GpuVendor::Amd => "AMD Radeon GPU",
        GpuVendor::Intel => "Intel GPU",
        GpuVendor::Apple => "Apple GPU",
        GpuVendor::Other => "Display Adapter",
    }
}

#[allow(dead_code)]
pub fn merge_gpu_sources(
    mut lspci: Vec<GpuInfo>,
    nvidia: Vec<NvidiaCard>,
    drm: Vec<DrmCard>,
) -> Vec<GpuInfo> {
    let mut used_nvidia = vec![false; nvidia.len()];
    let mut used_drm = vec![false; drm.len()];

    // 1. Match lspci entries by bus_id
    for gpu in &mut lspci {
        if let Some(ref bus) = gpu.bus_id {
            if let Some((idx, nv)) = nvidia
                .iter()
                .enumerate()
                .find(|(i, n)| !used_nvidia[*i] && n.bus_id.as_deref() == Some(bus.as_str()))
            {
                used_nvidia[idx] = true;
                gpu.name = nv.name.clone();
                gpu.vendor = GpuVendor::Nvidia;
                gpu.vram_mb = if nv.vram_mb > 0 { Some(nv.vram_mb) } else { None };
                continue;
            }
            if let Some((idx, d)) = drm
                .iter()
                .enumerate()
                .find(|(i, d)| !used_drm[*i] && d.bus_id.as_deref() == Some(bus.as_str()))
            {
                used_drm[idx] = true;
                if gpu.vendor == GpuVendor::Other && d.vendor != GpuVendor::Other {
                    gpu.vendor = d.vendor;
                }
                if gpu.vram_mb.is_none() {
                    gpu.vram_mb = d.vram_mb;
                }
            }
        }
    }

    // 2. Fallback order-based match for NVIDIA when bus IDs are unavailable on both sides
    for gpu in &mut lspci {
        if gpu.vendor == GpuVendor::Nvidia && gpu.vram_mb.is_none() && gpu.bus_id.is_none() {
            if let Some((idx, nv)) = nvidia
                .iter()
                .enumerate()
                .find(|(i, n)| !used_nvidia[*i] && n.bus_id.is_none())
            {
                used_nvidia[idx] = true;
                gpu.name = nv.name.clone();
                gpu.vram_mb = if nv.vram_mb > 0 { Some(nv.vram_mb) } else { None };
            }
        }
    }

    // 3. Append any nvidia-smi cards not listed by lspci
    for (i, nv) in nvidia.into_iter().enumerate() {
        if !used_nvidia[i] {
            let vram = if nv.vram_mb > 0 { Some(nv.vram_mb) } else { None };
            lspci.push(GpuInfo {
                name: nv.name,
                vendor: GpuVendor::Nvidia,
                discrete: true,
                vram_mb: vram,
                unified_memory: false,
                bus_id: nv.bus_id,
            });
        }
    }

    // 4. Append DRM cards when lspci was empty (e.g. pciutils missing)
    if lspci.is_empty() {
        for (i, d) in drm.into_iter().enumerate() {
            if !used_drm[i] {
                let name = generic_vendor_name(d.vendor).to_string();
                let discrete = classify_discrete(d.vendor, &name, d.vram_mb);
                lspci.push(GpuInfo {
                    name,
                    vendor: d.vendor,
                    discrete,
                    vram_mb: d.vram_mb,
                    unified_memory: false,
                    bus_id: d.bus_id,
                });
            }
        }
    }

    // 5. Re-classify discrete after VRAM/vendor merge and sort
    for gpu in &mut lspci {
        if !gpu.unified_memory {
            gpu.discrete = classify_discrete(gpu.vendor, &gpu.name, gpu.vram_mb);
        }
    }
    sort_gpus(&mut lspci);
    lspci
}

pub fn sort_gpus(gpus: &mut [GpuInfo]) {
    gpus.sort_by(|a, b| {
        b.discrete
            .cmp(&a.discrete)
            .then_with(|| b.vram_mb.cmp(&a.vram_mb))
            .then_with(|| a.bus_id.cmp(&b.bus_id))
            .then_with(|| a.name.cmp(&b.name))
    });
}

pub fn primary_gpu(gpus: &[GpuInfo]) -> Option<&GpuInfo> {
    gpus.iter()
        .find(|g| g.discrete)
        .or_else(|| gpus.first())
}

pub fn group_gpus(gpus: &[GpuInfo]) -> Vec<GpuGroup> {
    let mut groups: Vec<GpuGroup> = Vec::new();
    for g in gpus {
        if let Some(existing) = groups.iter_mut().find(|grp| {
            grp.name == g.name
                && grp.vram_mb_each == g.vram_mb
                && grp.discrete == g.discrete
                && grp.unified_memory == g.unified_memory
        }) {
            existing.count += 1;
        } else {
            groups.push(GpuGroup {
                name: g.name.clone(),
                count: 1,
                vram_mb_each: g.vram_mb,
                discrete: g.discrete,
                unified_memory: g.unified_memory,
            });
        }
    }
    groups
}

pub fn format_vram_gib(vram_mb: u64) -> String {
    let gib = vram_mb as f64 / 1024.0;
    if (gib - gib.round()).abs() < 0.05 {
        format!("{:.0} GiB", gib.round())
    } else {
        format!("{:.1} GiB", gib)
    }
}

pub fn format_gpu_lines(gpus: &[GpuInfo]) -> Vec<String> {
    let groups = group_gpus(gpus);
    let mut lines = Vec::new();

    for grp in groups.iter().take(4) {
        let mut s = if grp.count > 1 {
            format!("{}x {}", grp.count, grp.name)
        } else {
            grp.name.clone()
        };

        if grp.unified_memory {
            s.push_str(" (unified memory)");
        } else if !grp.discrete {
            s.push_str(" (integrated)");
        } else if let Some(vram_mb) = grp.vram_mb_each {
            if vram_mb > 0 {
                let vram_str = format_vram_gib(vram_mb);
                if grp.count > 1 {
                    s.push_str(&format!(" ({} each)", vram_str));
                } else {
                    s.push_str(&format!(" ({})", vram_str));
                }
            }
        }

        lines.push(s);
    }

    if groups.len() > 4 {
        let remaining_cards: usize = groups[4..].iter().map(|g| g.count).sum();
        lines.push(format!("+{} more GPUs (see --json)", remaining_cards));
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_pci_bus_ids() {
        assert_eq!(normalize_pci_bus_id("01:00.0"), Some("0000:01:00.0".to_string()));
        assert_eq!(normalize_pci_bus_id("0000:01:00.0"), Some("0000:01:00.0".to_string()));
        assert_eq!(
            normalize_pci_bus_id("00000000:0A:00.0"),
            Some("0000:0a:00.0".to_string())
        );
        assert_eq!(normalize_pci_bus_id("not-a-bus-id"), None);
    }

    #[test]
    fn cleans_gpu_names() {
        assert_eq!(
            clean_gpu_name("NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)"),
            "NVIDIA Corporation GA102 [GeForce RTX 3090]"
        );
        assert_eq!(
            clean_gpu_name("Vendor: Card Name (rev 00)"),
            "Vendor: Card Name"
        );
    }

    #[test]
    fn classifies_discrete_gpus() {
        assert!(classify_discrete(GpuVendor::Intel, "Intel Arc A770 Graphics", None));
        assert!(!classify_discrete(GpuVendor::Intel, "Intel UHD Graphics 620", None));
        assert!(classify_discrete(GpuVendor::Amd, "AMD Radeon RX 7900 XTX", Some(24576)));
        assert!(!classify_discrete(GpuVendor::Amd, "AMD Radeon Graphics", Some(512)));
        assert!(!classify_discrete(GpuVendor::Amd, "AMD Radeon 780M", Some(512)));
        assert!(classify_discrete(GpuVendor::Nvidia, "NVIDIA GeForce RTX 3090", Some(24576)));
    }

    #[test]
    fn parses_nvidia_smi_with_comma_and_na() {
        let smi = "\
0, NVIDIA, Quadro RTX 8000, 49152, 00000000:01:00.0
1, NVIDIA GeForce RTX 3090, [N/A], 00000000:02:00.0
";
        let cards = parse_nvidia_smi_cards(smi);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].name, "NVIDIA, Quadro RTX 8000");
        assert_eq!(cards[0].vram_mb, 49152);
        assert_eq!(cards[0].bus_id.as_deref(), Some("0000:01:00.0"));
        assert_eq!(cards[1].name, "NVIDIA GeForce RTX 3090");
        assert_eq!(cards[1].vram_mb, 0);
        assert_eq!(cards[1].bus_id.as_deref(), Some("0000:02:00.0"));
    }

    #[test]
    fn merges_single_nvidia() {
        let lspci = parse_lspci_gpus(
            "01:00.0 VGA compatible controller: NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)",
        );
        let smi = parse_nvidia_smi_cards("0, NVIDIA GeForce RTX 3090, 24576, 00000000:01:00.0");
        let merged = merge_gpu_sources(lspci, smi, vec![]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].name, "NVIDIA GeForce RTX 3090");
        assert_eq!(merged[0].vram_mb, Some(24576));
        assert_eq!(merged[0].bus_id.as_deref(), Some("0000:01:00.0"));
        assert!(merged[0].discrete);
        assert!(!merged[0].name.contains("(rev"));
    }

    #[test]
    fn merges_two_identical_rtx_3090_without_dedupe() {
        let lspci = parse_lspci_gpus(
            "01:00.0 VGA compatible controller: NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)\n\
             02:00.0 VGA compatible controller: NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)",
        );
        let smi = parse_nvidia_smi_cards(
            "0, NVIDIA GeForce RTX 3090, 24576, 00000000:01:00.0\n\
             1, NVIDIA GeForce RTX 3090, 24576, 00000000:02:00.0",
        );
        let merged = merge_gpu_sources(lspci, smi, vec![]);
        assert_eq!(merged.len(), 2);
        assert_eq!(
            format_gpu_lines(&merged),
            vec!["2x NVIDIA GeForce RTX 3090 (24 GiB each)"]
        );
    }

    #[test]
    fn merges_igpu_first_with_nvidia_dgpu() {
        let lspci = parse_lspci_gpus(
            "00:02.0 VGA compatible controller: Intel Corporation UHD Graphics 630\n\
             01:00.0 3D controller: NVIDIA Corporation GP107M [GeForce GTX 1050 Ti Mobile]",
        );
        let smi = parse_nvidia_smi_cards(
            "0, NVIDIA GeForce GTX 1050 Ti, 4096, 00000000:01:00.0",
        );
        let merged = merge_gpu_sources(lspci, smi, vec![]);
        assert_eq!(merged.len(), 2);
        assert!(merged[0].discrete);
        assert_eq!(merged[0].vendor, GpuVendor::Nvidia);
        assert!(!merged[1].discrete);
        assert_eq!(merged[1].vendor, GpuVendor::Intel);
        assert_eq!(
            format_gpu_lines(&merged),
            vec![
                "NVIDIA GeForce GTX 1050 Ti (4 GiB)",
                "Intel Corporation UHD Graphics 630 (integrated)",
            ]
        );
    }

    #[test]
    fn parses_drm_cards_and_filters_connectors() {
        assert!(parse_drm_card("card0-HDMI-A-1", "0x1002", None, "").is_none());
        let c0 = parse_drm_card(
            "card0",
            "0x1002",
            Some(17_163_091_968),
            "PCI_SLOT_NAME=0000:03:00.0\n",
        )
        .unwrap();
        let c1 = parse_drm_card(
            "card1",
            "0x1002",
            Some(17_163_091_968),
            "PCI_SLOT_NAME=0000:04:00.0\n",
        )
        .unwrap();
        let merged = merge_gpu_sources(vec![], vec![], vec![c0, c1]);
        assert_eq!(merged.len(), 2);
        assert!(merged.iter().all(|g| g.vendor == GpuVendor::Amd && g.discrete));
    }

    #[test]
    fn collapses_more_than_four_distinct_gpu_groups() {
        let gpus: Vec<GpuInfo> = (1..=6)
            .map(|i| GpuInfo {
                name: format!("GPU Model {}", i),
                vendor: GpuVendor::Nvidia,
                discrete: true,
                vram_mb: Some(8192),
                unified_memory: false,
                bus_id: Some(format!("0000:0{}:00.0", i)),
            })
            .collect();
        let lines = format_gpu_lines(&gpus);
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[4], "+2 more GPUs (see --json)");
    }
}
