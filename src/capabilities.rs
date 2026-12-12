use crate::gpu::{format_vram_gib, group_gpus, primary_gpu, GpuInfo, GpuVendor};
use crate::probe::SystemHardware;

pub const EXTRA_GPU_OVERHEAD_GB: f64 = 0.5;
const BASE_OVERHEAD_GB: f64 = 0.8;

#[derive(Debug, Clone)]
pub struct ModelFit {
    pub model: String,
    pub quant: String,
    pub weights_gb: f64,
    pub kv_cache_gb: f64,
    pub overhead_gb: f64,
    pub total_gb: f64,
    pub verdict: String,
    pub gpus_used: usize,
}

#[derive(Debug, Clone)]
pub struct GpuPool {
    pub vendor: GpuVendor,
    pub backend: String,
    pub cards_mb: Vec<u64>,
    pub pooled_gb: f64,
    pub best_gb: f64,
    pub unified_memory: bool,
    #[allow(dead_code)]
    pub names: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CapabilitiesReport {
    pub gaming_tier: String,
    pub gaming_score: u32,
    pub gaming_summary: String,
    pub ai_tier: String,
    pub ai_backend: String,
    pub max_gpu_llm: String,
    pub max_hybrid_llm: String,
    pub recommended_models: String,
    pub vram_gb: Option<f64>,
    pub vram_pooled_gb: Option<f64>,
    pub vram_best_gb: Option<f64>,
    pub gpu_count: usize,
    pub gpu_pool_note: Option<String>,
    pub unpooled_gpus: Vec<String>,
    pub context_length: u32,
    pub llm_models: Vec<ModelFit>,
}

pub fn evaluate_capabilities(hw: &SystemHardware, context_length: u32) -> CapabilitiesReport {
    let ram_gb = hw.mem_total_mb as f64 / 1024.0;
    let primary = primary_gpu(&hw.gpus);
    // Rank cards independently. The largest memory budget need not be the fastest card.
    let ((gaming_tier, gaming_score), gaming_vram_gb) = hw.gpus.iter()
        .map(|g| {
            let vram = g.vram_mb.filter(|&m| g.discrete && m > 0).map(|m| m as f64 / 1024.0);
            (score_gaming(&g.name.to_lowercase(), vram, hw.cpu_cores, ram_gb), vram)
        })
        .max_by_key(|((_, score), vram)| (*score, vram.unwrap_or_default() as u64))
        .unwrap_or_else(|| (score_gaming("", None, hw.cpu_cores, ram_gb), None));

    let (pool, unpooled) = select_ai_pool(&hw.gpus);
    let gpu_count = pool.as_ref().map(|p| p.cards_mb.len()).unwrap_or(0);

    let mut g_parts = Vec::new();
    if let Some(v) = gaming_vram_gb {
        if hw.gpus.len() > 1 {
            g_parts.push(format!("{:.0} GiB VRAM (best card)", v));
        } else {
            g_parts.push(format!("{:.0} GiB VRAM", v));
        }
    }
    g_parts.push(format!("{}C/{}T", hw.cpu_cores, hw.cpu_threads));
    g_parts.push(format!("{:.0} GiB RAM", ram_gb));
    if !hw.storage.is_empty() && hw.storage.iter().all(|d| !d.is_rotational) {
        g_parts.push("All-Flash SSD".to_string());
    }
    let gaming_summary = g_parts.join(" • ");

    let ai_backend = detect_ai_backend(pool.as_ref(), primary, &hw.cpu_model);
    let llm_models = evaluate_model_fits(pool.as_ref(), ram_gb, context_length);
    let (ai_tier, max_gpu_llm, max_hybrid_llm, recommended_models) =
        summarize_local_ai(pool.as_ref(), &ai_backend, &llm_models);

    let vram_pooled_gb = pool.as_ref().map(|p| p.pooled_gb);
    let vram_best_gb = pool.as_ref().map(|p| p.best_gb);
    let gpu_pool_note = pool.as_ref().and_then(|p| format_pool_note(p, &hw.gpus));
    let unpooled_gpus = unpooled
        .iter()
        .map(|g| match g.vram_mb.filter(|&m| m > 0) {
            Some(m) => format!("{} ({})", g.name, format_vram_gib(m)),
            None => g.name.clone(),
        })
        .collect();

    CapabilitiesReport {
        gaming_tier,
        gaming_score,
        gaming_summary,
        ai_tier,
        ai_backend,
        max_gpu_llm,
        max_hybrid_llm,
        recommended_models,
        vram_gb: vram_pooled_gb,
        vram_pooled_gb,
        vram_best_gb,
        gpu_count,
        gpu_pool_note,
        unpooled_gpus,
        context_length,
        llm_models,
    }
}

fn backend_for_vendor(vendor: GpuVendor) -> &'static str {
    match vendor {
        GpuVendor::Nvidia => "CUDA (NVIDIA)",
        GpuVendor::Amd => "ROCm / Vulkan (AMD)",
        GpuVendor::Intel => "SYCL / Vulkan (Intel)",
        GpuVendor::Apple => "Metal Unified (Apple Silicon)",
        GpuVendor::Other => "CPU Inference",
    }
}

fn short_backend_name(vendor: GpuVendor) -> &'static str {
    match vendor {
        GpuVendor::Nvidia => "CUDA",
        GpuVendor::Amd => "ROCm/Vulkan",
        GpuVendor::Intel => "SYCL/Vulkan",
        GpuVendor::Apple => "Metal",
        GpuVendor::Other => "GPU",
    }
}

/// Groups eligible GPUs by vendor and selects the largest same-vendor pool.
/// Rationale: a single llama.cpp/vLLM build typically targets one compute backend
/// (CUDA across NVIDIA, ROCm/Vulkan across AMD). While Vulkan can technically mix
/// vendors, lifefetch deliberately takes the conservative same-vendor view.
pub fn select_ai_pool(gpus: &[GpuInfo]) -> (Option<GpuPool>, Vec<GpuInfo>) {
    let eligible: Vec<&GpuInfo> = gpus
        .iter()
        .filter(|g| (g.discrete || g.unified_memory) && g.vram_mb.unwrap_or(0) > 0)
        .collect();

    if eligible.is_empty() {
        return (None, Vec::new());
    }

    let vendors = [
        GpuVendor::Nvidia,
        GpuVendor::Amd,
        GpuVendor::Intel,
        GpuVendor::Apple,
        GpuVendor::Other,
    ];

    let mut best_pool: Option<GpuPool> = None;
    for vendor in vendors {
        let mut cards: Vec<&GpuInfo> = eligible
            .iter()
            .copied()
            .filter(|g| g.vendor == vendor)
            .collect();
        if cards.is_empty() {
            continue;
        }
        cards.sort_by_key(|b| std::cmp::Reverse(b.vram_mb));
        let unified_memory = cards[0].unified_memory;
        if unified_memory {
            // Multiple display entries still describe one physical RAM pool.
            cards.truncate(1);
        }
        let cards_mb: Vec<u64> = cards.iter().filter_map(|g| g.vram_mb).collect();
        let sum_mb: u64 = cards_mb.iter().sum();
        let pooled_gb = sum_mb as f64 / 1024.0;
        let best_gb = cards_mb.first().copied().unwrap_or(0) as f64 / 1024.0;
        let names = cards.iter().map(|g| g.name.clone()).collect();

        let candidate = GpuPool {
            vendor,
            unified_memory,
            backend: backend_for_vendor(vendor).to_string(),
            cards_mb,
            pooled_gb,
            best_gb,
            names,
        };

        let replace = match &best_pool {
            None => true,
            Some(curr) => {
                if (candidate.pooled_gb - curr.pooled_gb).abs() < 0.01 {
                    candidate.vendor == GpuVendor::Nvidia && curr.vendor != GpuVendor::Nvidia
                } else {
                    candidate.pooled_gb > curr.pooled_gb
                }
            }
        };
        if replace {
            best_pool = Some(candidate);
        }
    }

    let chosen_vendor = best_pool.as_ref().map(|p| p.vendor);
    let unpooled: Vec<GpuInfo> = eligible
        .into_iter()
        .filter(|g| Some(g.vendor) != chosen_vendor)
        .cloned()
        .collect();

    (best_pool, unpooled)
}

fn format_pool_note(pool: &GpuPool, all_gpus: &[GpuInfo]) -> Option<String> {
    if pool.cards_mb.len() <= 1 {
        return None;
    }
    let pooled_cards: Vec<GpuInfo> = all_gpus
        .iter()
        .filter(|g| {
            g.vendor == pool.vendor
                && (g.discrete || g.unified_memory)
                && g.vram_mb.unwrap_or(0) > 0
        })
        .cloned()
        .collect();
    let groups = group_gpus(&pooled_cards);
    let desc = groups
        .iter()
        .map(|g| {
            if g.count > 1 {
                format!("{}x {}", g.count, g.name)
            } else {
                g.name.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" + ");

    Some(format!(
        "{} = {:.0} GiB pooled ({}, layer split)",
        desc,
        pool.pooled_gb,
        short_backend_name(pool.vendor)
    ))
}

struct ModelSpec {
    name: &'static str,
    size_label: &'static str,
    q4_weights_gb: f64,
    q8_weights_gb: f64,
    layers: u32,
    kv_heads: u32,
    head_dim: u32,
}

const POPULAR_MODELS: [ModelSpec; 5] = [
    ModelSpec {
        name: "Mistral 7B",
        size_label: "7B",
        q4_weights_gb: 4.4,
        q8_weights_gb: 7.7,
        layers: 32,
        kv_heads: 8,
        head_dim: 128,
    },
    ModelSpec {
        name: "Llama 3.1 8B",
        size_label: "8B",
        q4_weights_gb: 4.9,
        q8_weights_gb: 8.5,
        layers: 32,
        kv_heads: 8,
        head_dim: 128,
    },
    ModelSpec {
        name: "Qwen 2.5 14B",
        size_label: "14B",
        q4_weights_gb: 9.0,
        q8_weights_gb: 15.7,
        layers: 48,
        kv_heads: 8,
        head_dim: 128,
    },
    ModelSpec {
        name: "Qwen 2.5 32B",
        size_label: "32B",
        q4_weights_gb: 19.9,
        q8_weights_gb: 34.8,
        layers: 64,
        kv_heads: 8,
        head_dim: 128,
    },
    ModelSpec {
        name: "Llama 3.1 70B",
        size_label: "70B",
        q4_weights_gb: 42.5,
        q8_weights_gb: 75.0,
        layers: 80,
        kv_heads: 8,
        head_dim: 128,
    },
];

/// Estimates FP16 GQA KV-cache size in GiB:
/// 2 (K+V) * layers * kv_heads * head_dim * 2 bytes (FP16) * context_length / 1024^3
fn estimate_kv_cache_gb(spec: &ModelSpec, context_length: u32) -> f64 {
    let bytes = 2.0
        * spec.layers as f64
        * spec.kv_heads as f64
        * spec.head_dim as f64
        * 2.0
        * context_length as f64;
    bytes / (1024.0 * 1024.0 * 1024.0)
}

fn fit_verdict(total_gb: f64, vram_gb: Option<f64>, ram_gb: f64) -> String {
    let usable_ram = ram_gb * 0.85;
    if let Some(vram) = vram_gb {
        if total_gb <= vram * 0.90 {
            "GPU".to_string()
        } else if total_gb <= vram {
            "GPU (Tight)".to_string()
        } else if total_gb <= vram + usable_ram {
            "Hybrid".to_string()
        } else {
            "No Fit".to_string()
        }
    } else if total_gb <= usable_ram {
        "CPU".to_string()
    } else {
        "No Fit".to_string()
    }
}

fn verdict_rank(v: &str) -> u8 {
    match v {
        "GPU" => 0,
        "GPU (Tight)" => 1,
        "Hybrid" => 2,
        "CPU" => 3,
        _ => 4,
    }
}

/// Each extra GPU in a layer/tensor split adds ~0.5 GiB of runtime/compute buffer overhead.
fn split_overhead_gb(k: usize) -> f64 {
    BASE_OVERHEAD_GB + EXTRA_GPU_OVERHEAD_GB * (k.saturating_sub(1) as f64)
}

fn evaluate_model_fits(pool: Option<&GpuPool>, ram_gb: f64, context_length: u32) -> Vec<ModelFit> {
    let mut fits = Vec::with_capacity(POPULAR_MODELS.len() * 2);

    for spec in &POPULAR_MODELS {
        let kv_gb = estimate_kv_cache_gb(spec, context_length);
        for (quant, weights_gb) in [("Q4_K_M", spec.q4_weights_gb), ("Q8", spec.q8_weights_gb)] {
            if let Some(p) = pool {
                let mut best_k = 1usize;
                let mut best_overhead = BASE_OVERHEAD_GB;
                let mut best_total = weights_gb + kv_gb + BASE_OVERHEAD_GB;
                let mut best_verdict = String::from("No Fit");
                let mut best_rank = u8::MAX;

                let mut running_mb = 0u64;
                for (idx, &card_mb) in p.cards_mb.iter().enumerate() {
                    let k = idx + 1;
                    running_mb += card_mb;
                    let vram_k = running_mb as f64 / 1024.0;
                    let overhead_k = split_overhead_gb(k);
                    let total_k = weights_gb + kv_gb + overhead_k;
                    // Only discrete cards can offload to a separate system RAM pool.
                    let extra_ram = if p.unified_memory { 0.0 } else { ram_gb };
                    let verdict_k = fit_verdict(total_k, Some(vram_k), extra_ram);
                    let rank_k = verdict_rank(&verdict_k);
                    if rank_k < best_rank {
                        best_rank = rank_k;
                        best_k = k;
                        best_overhead = overhead_k;
                        best_total = total_k;
                        best_verdict = verdict_k;
                    }
                }

                fits.push(ModelFit {
                    model: spec.name.to_string(),
                    quant: quant.to_string(),
                    weights_gb,
                    kv_cache_gb: kv_gb,
                    overhead_gb: best_overhead,
                    total_gb: best_total,
                    verdict: best_verdict,
                    gpus_used: best_k,
                });
            } else {
                let total_gb = weights_gb + kv_gb + BASE_OVERHEAD_GB;
                let verdict = fit_verdict(total_gb, None, ram_gb);
                fits.push(ModelFit {
                    model: spec.name.to_string(),
                    quant: quant.to_string(),
                    weights_gb,
                    kv_cache_gb: kv_gb,
                    overhead_gb: BASE_OVERHEAD_GB,
                    total_gb,
                    verdict,
                    gpus_used: 0,
                });
            }
        }
    }
    fits
}

fn score_gaming(
    gpu_lower: &str,
    vram_gb: Option<f64>,
    cores: usize,
    ram_gb: f64,
) -> (String, u32) {
    let vram = vram_gb.unwrap_or(0.0);

    // The 12 GiB RTX 3060 has more VRAM than the faster 8 GiB 3070.
    if gpu_lower.contains("rtx 3060") || gpu_lower.contains("rtx 3070") {
        let base = if gpu_lower.contains("3070") { 78 } else { 70 };
        let bonus = if gpu_lower.contains("60 ti") || gpu_lower.contains("70 ti") { 4 } else { 0 };
        return ("1080p-1440p High / 60+ FPS".to_string(), base + bonus);
    }

    // Flagship / High-end GPUs
    if vram >= 20.0
        || gpu_lower.contains("3090")
        || gpu_lower.contains("4090")
        || gpu_lower.contains("5090")
        || gpu_lower.contains("7900 xtx")
        || gpu_lower.contains("m3 max")
        || gpu_lower.contains("m4 max")
    {
        let score = if cores >= 8 && ram_gb >= 16.0 { 95 } else { 88 };
        return ("4K Ultra / Ray Tracing".to_string(), score);
    }

    if vram >= 11.0
        || gpu_lower.contains("3080")
        || gpu_lower.contains("4070")
        || gpu_lower.contains("4080")
        || gpu_lower.contains("7800")
        || gpu_lower.contains("6800")
        || gpu_lower.contains("m4 pro")
        || gpu_lower.contains("m3 pro")
    {
        return ("1440p Ultra / 120+ FPS".to_string(), 85);
    }

    if vram >= 7.5
        || gpu_lower.contains("3060")
        || gpu_lower.contains("3070")
        || gpu_lower.contains("4060")
        || gpu_lower.contains("6600")
        || gpu_lower.contains("6700")
    {
        return ("1080p-1440p High / 60+ FPS".to_string(), 72);
    }

    if vram >= 3.5
        || gpu_lower.contains("1060")
        || gpu_lower.contains("1650")
        || gpu_lower.contains("1660")
        || gpu_lower.contains("960")
        || gpu_lower.contains("970")
        || gpu_lower.contains("apple m")
    {
        return ("1080p Low-Med / eSports".to_string(), 48);
    }

    if !gpu_lower.is_empty() {
        ("Indie / 2D / Retro (720p-1080p)".to_string(), 28)
    } else {
        ("Headless / Basic 2D".to_string(), 15)
    }
}

fn detect_ai_backend(pool: Option<&GpuPool>, primary: Option<&GpuInfo>, cpu_model: &str) -> String {
    if let Some(p) = pool {
        return p.backend.clone();
    }
    if let Some(g) = primary {
        if g.vendor != GpuVendor::Other {
            return backend_for_vendor(g.vendor).to_string();
        }
    }
    if cpu_model.to_lowercase().contains("apple m") {
        return "Metal Unified (Apple Silicon)".to_string();
    }
    "CPU Inference".to_string()
}

fn size_label_for_model(name: &str) -> &'static str {
    POPULAR_MODELS
        .iter()
        .find(|m| m.name == name)
        .map(|m| m.size_label)
        .unwrap_or("?")
}

fn format_tier_vram_paren(pool: &GpuPool) -> String {
    let n = pool.cards_mb.len();
    if n <= 1 {
        return format!("{:.0} GiB VRAM", pool.pooled_gb);
    }
    let all_same = pool.cards_mb.iter().all(|&m| m == pool.cards_mb[0]);
    if all_same {
        format!(
            "{}x{:.0} = {:.0} GiB VRAM",
            n,
            pool.cards_mb[0] as f64 / 1024.0,
            pool.pooled_gb
        )
    } else {
        format!("{} GPUs, {:.0} GiB VRAM", n, pool.pooled_gb)
    }
}

fn summarize_local_ai(
    pool: Option<&GpuPool>,
    backend: &str,
    llm_models: &[ModelFit],
) -> (String, String, String, String) {
    let vram = pool.map(|p| p.pooled_gb).unwrap_or(0.0);

    let ai_tier = match pool {
        Some(p) if p.unified_memory => format!("Unified memory ({:.1} GiB budget)", vram),
        Some(p) if vram >= 40.0 => {
            if p.cards_mb.len() > 1 {
                format!("AI Workstation ({})", format_tier_vram_paren(p))
            } else {
                "AI Workstation (40+ GiB VRAM)".to_string()
            }
        }
        Some(p) if vram >= 20.0 => format!("Enthusiast GPU ({})", format_tier_vram_paren(p)),
        Some(p) if vram >= 11.0 => format!("Mid-Range AI ({})", format_tier_vram_paren(p)),
        Some(p) if vram >= 7.0 => format!("Entry AI GPU ({})", format_tier_vram_paren(p)),
        Some(p) if vram >= 3.5 && backend.contains("CUDA") => {
            format!("Light GPU / Hybrid ({})", format_tier_vram_paren(p))
        }
        Some(p) if vram >= 3.5 => format!("Entry GPU ({})", format_tier_vram_paren(p)),
        _ => "CPU-Only Inference".to_string(),
    };

    let is_gpu_fit = |v: &str| v == "GPU" || v == "GPU (Tight)";
    let is_any_fit = |v: &str| v != "No Fit";

    let max_gpu_q4 = llm_models
        .iter()
        .filter(|m| m.quant == "Q4_K_M" && is_gpu_fit(&m.verdict))
        .last()
        .map(|m| size_label_for_model(&m.model));
    let max_gpu_q8 = llm_models
        .iter()
        .filter(|m| m.quant == "Q8" && is_gpu_fit(&m.verdict))
        .last()
        .map(|m| size_label_for_model(&m.model));

    let max_gpu_llm = if pool.is_none() {
        "N/A (no high-VRAM GPU)".to_string()
    } else {
        match (max_gpu_q4, max_gpu_q8) {
            (Some(q4), Some(q8)) if q4 != q8 => format!("Up to {} (Q4_K_M) / {} (Q8)", q4, q8),
            (Some(q4), Some(_)) => format!("Up to {} (Q4_K_M / Q8)", q4),
            (Some(q4), None) => format!("Up to {} (Q4_K_M)", q4),
            (None, _) => "No listed model fits".to_string(),
        }
    };

    let max_any_q4 = llm_models
        .iter()
        .filter(|m| m.quant == "Q4_K_M" && is_any_fit(&m.verdict))
        .last()
        .map(|m| size_label_for_model(&m.model));

    let max_hybrid_llm = if pool.is_some_and(|p| p.unified_memory) {
        "N/A (shared memory)".to_string()
    } else if pool.is_some() {
        match max_any_q4 {
            Some(size) => format!("Up to {} (Q4 w/ CPU offload)", size),
            None => "No listed model fits".to_string(),
        }
    } else {
        match max_any_q4 {
            Some(size) => format!("Up to {} (CPU Q4)", size),
            None => "No listed model fits".to_string(),
        }
    };

    let fitting_models: Vec<&str> = llm_models
        .iter()
        .filter(|m| m.quant == "Q4_K_M" && is_any_fit(&m.verdict))
        .map(|m| m.model.as_str())
        .collect();

    let recommended_models = fitting_models.join(" • ");

    (ai_tier, max_gpu_llm, max_hybrid_llm, recommended_models)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::SimpleDate;
    use crate::display::{render_gaming, render_json};
    use crate::gpu::{format_gpu_lines, merge_gpu_sources, parse_drm_card, parse_lspci_gpus, parse_nvidia_smi_cards};
    use crate::lifecycle::evaluate_lifecycle;
    use crate::probe::{ChassisKind, StorageDevice};

    fn gpu(name: &str, vendor: GpuVendor, discrete: bool, vram_mb: Option<u64>) -> GpuInfo {
        GpuInfo {
            name: name.to_string(),
            vendor,
            discrete,
            vram_mb,
            unified_memory: false,
            bus_id: None,
        }
    }

    fn base_hw() -> SystemHardware {
        SystemHardware {
            username: "bhanu".to_string(),
            hostname: "test".to_string(),
            os_name: "Linux".to_string(),
            kernel: "6.8".to_string(),
            arch: "x86_64".to_string(),
            uptime_secs: 100,
            vendor: "Dell".to_string(),
            product_name: "Test".to_string(),
            bios_version: "1.0".to_string(),
            bios_date: None,
            chassis: ChassisKind::Desktop,
            cpu_model: "AMD Ryzen 9 5950X".to_string(),
            cpu_cores: 16,
            cpu_threads: 32,
            mem_total_mb: 32000,
            mem_available_mb: 24000,
            gpus: vec![gpu(
                "NVIDIA GeForce RTX 3090",
                GpuVendor::Nvidia,
                true,
                Some(24576),
            )],
            storage: vec![StorageDevice {
                model: "NVMe".to_string(),
                size_gb: 1000,
                is_rotational: false,
            }],
            batteries: vec![],
            power_profile: None,
        }
    }

    #[test]
    fn rtx_3090_gets_4k_and_32b_tier() {
        let caps = evaluate_capabilities(&base_hw(), 8192);
        assert_eq!(caps.gaming_tier, "4K Ultra / Ray Tracing");
        assert!(caps.max_gpu_llm.contains("32B"));
    }

    #[test]
    fn gtx_960_gets_esports_and_hybrid_tier() {
        let mut hw = base_hw();
        hw.gpus = vec![gpu(
            "NVIDIA GeForce GTX 960",
            GpuVendor::Nvidia,
            true,
            Some(4096),
        )];
        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.gaming_tier, "1080p Low-Med / eSports");
        assert!(caps.max_hybrid_llm.contains("32B"));
    }

    #[test]
    fn cpu_only_16gb_hybrid_matches_model_table_across_contexts() {
        let mut hw = base_hw();
        hw.gpus = vec![gpu(
            "Intel Corporation WhiskeyLake-U GT2 [UHD Graphics 620]",
            GpuVendor::Intel,
            false,
            None,
        )];
        hw.mem_total_mb = 15680; // ~15.3 GiB
        let caps_8k = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps_8k.max_hybrid_llm, "Up to 14B (CPU Q4)");
        assert!(caps_8k.recommended_models.contains("Qwen 2.5 14B"));

        let caps_32k = evaluate_capabilities(&hw, 32768);
        assert_eq!(caps_32k.max_hybrid_llm, "Up to 8B (CPU Q4)");
        assert!(!caps_32k.recommended_models.contains("Qwen 2.5 14B"));
    }

    #[test]
    fn qwen_32b_q4_fits_24gb_at_8k_but_spills_at_32k() {
        let hw = base_hw(); // 24 GiB VRAM, 31.25 GiB RAM
        let caps_8k = evaluate_capabilities(&hw, 8192);
        let qwen_8k = caps_8k
            .llm_models
            .iter()
            .find(|m| m.model == "Qwen 2.5 32B" && m.quant == "Q4_K_M")
            .unwrap();
        assert_eq!(qwen_8k.verdict, "GPU (Tight)");
        assert_eq!(qwen_8k.gpus_used, 1);

        let caps_32k = evaluate_capabilities(&hw, 32768);
        let qwen_32k = caps_32k
            .llm_models
            .iter()
            .find(|m| m.model == "Qwen 2.5 32B" && m.quant == "Q4_K_M")
            .unwrap();
        assert_eq!(qwen_32k.verdict, "Hybrid");
    }

    #[test]
    fn two_rtx_3090_display_and_fit() {
        let lspci = parse_lspci_gpus(
            "01:00.0 VGA compatible controller: NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)\n\
             02:00.0 VGA compatible controller: NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)",
        );
        let smi = parse_nvidia_smi_cards(
            "0, NVIDIA GeForce RTX 3090, 24576, 00000000:01:00.0\n\
             1, NVIDIA GeForce RTX 3090, 24576, 00000000:02:00.0",
        );
        let mut hw = base_hw();
        hw.gpus = merge_gpu_sources(lspci, smi, vec![]);
        assert_eq!(hw.gpus.len(), 2);
        assert_eq!(
            format_gpu_lines(&hw.gpus),
            vec!["2x NVIDIA GeForce RTX 3090 (24 GiB each)"]
        );

        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.vram_pooled_gb, Some(48.0));
        assert_eq!(caps.vram_best_gb, Some(24.0));
        assert_eq!(caps.gpu_count, 2);
        assert_eq!(caps.gaming_tier, "4K Ultra / Ray Tracing");

        let llama70 = caps
            .llm_models
            .iter()
            .find(|m| m.model == "Llama 3.1 70B" && m.quant == "Q4_K_M")
            .unwrap();
        assert_eq!(llama70.verdict, "GPU (Tight)");
        assert_eq!(llama70.gpus_used, 2);
        assert!((llama70.total_gb - 46.3).abs() < 0.05);

        let qwen32 = caps
            .llm_models
            .iter()
            .find(|m| m.model == "Qwen 2.5 32B" && m.quant == "Q4_K_M")
            .unwrap();
        assert_eq!(qwen32.verdict, "GPU");
        assert_eq!(qwen32.gpus_used, 2);

        let report = evaluate_lifecycle(&hw, SimpleDate::new(2026, 12, 10));
        let hud = render_gaming(&hw, &report, Some(&caps), true, false, false);
        let json = render_json(&hw, &report, Some(&caps));
        assert!(json.contains("\"gpus\": ["));
        assert!(json.contains("\"vram_pooled_gb\": 48.0"));
        assert!(json.contains("\"vram_best_gb\": 24.0"));
        assert!(json.contains("\"gpu_count\": 2"));
        assert!(json.contains("\"gpus_used\": 2"));
        assert!(json.contains("\"vram_gb\": 48.0"));

        for line in hud.lines() {
            if line.contains("GPU:")
                || line.contains("GPU Pool:")
                || line.contains("Gaming:")
                || line.contains("AI Tier:")
                || line.contains("Llama 3.1 70B")
                || line.contains("Qwen 2.5 32B")
            {
                println!("{}", line.trim());
            }
        }
        println!("AFTER_JSON_CAPABILITIES_SNIPPET:");
        for line in json.lines() {
            if line.contains("\"gpus\"")
                || line.contains("\"NVIDIA GeForce RTX 3090\"")
                || line.contains("\"vram_gb\"")
                || line.contains("\"vram_pooled_gb\"")
                || line.contains("\"vram_best_gb\"")
                || line.contains("\"gpu_count\"")
                || line.contains("Llama 3.1 70B")
            {
                println!("{}", line);
            }
        }
    }

    #[test]
    fn mixed_sizes_same_vendor_3090_plus_3060() {
        let mut hw = base_hw();
        hw.gpus = vec![
            gpu("NVIDIA GeForce RTX 3090", GpuVendor::Nvidia, true, Some(24576)),
            gpu("NVIDIA GeForce RTX 3060", GpuVendor::Nvidia, true, Some(12288)),
        ];
        assert_eq!(
            format_gpu_lines(&hw.gpus),
            vec![
                "NVIDIA GeForce RTX 3090 (24 GiB)",
                "NVIDIA GeForce RTX 3060 (12 GiB)",
            ]
        );
        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.vram_pooled_gb, Some(36.0));
        assert_eq!(caps.vram_best_gb, Some(24.0));
        assert_eq!(caps.gaming_tier, "4K Ultra / Ray Tracing");
        let (pool, _) = select_ai_pool(&hw.gpus);
        assert_eq!(pool.unwrap().cards_mb, vec![24576, 12288]);
    }

    #[test]
    fn gaming_prefers_3070_even_with_less_vram() {
        let mut hw = base_hw();
        let a = gpu("NVIDIA GeForce RTX 3060", GpuVendor::Nvidia, true, Some(12288));
        let b = gpu("NVIDIA GeForce RTX 3070", GpuVendor::Nvidia, true, Some(8192));
        hw.gpus = vec![a.clone()];
        let slower = evaluate_capabilities(&hw, 8192);
        hw.gpus = vec![b.clone()];
        let faster = evaluate_capabilities(&hw, 8192);
        assert!(faster.gaming_score > slower.gaming_score);
        hw.gpus = vec![a, b];
        let mixed = evaluate_capabilities(&hw, 8192);
        assert_eq!(mixed.gaming_score, faster.gaming_score);
        assert!(mixed.gaming_summary.contains("8 GiB VRAM (best card)"));
        assert_eq!(mixed.vram_pooled_gb, Some(20.0));
        assert!(!hw.set_unified_memory_pct(85));
    }

    #[test]
    fn two_rtx_3060_gaming_uses_single_card_not_pool() {
        let mut hw = base_hw();
        hw.gpus = vec![
            gpu("NVIDIA GeForce RTX 3060", GpuVendor::Nvidia, true, Some(12288)),
            gpu("NVIDIA GeForce RTX 3060", GpuVendor::Nvidia, true, Some(12288)),
        ];
        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.vram_pooled_gb, Some(24.0));
        assert_eq!(caps.vram_best_gb, Some(12.0));
        // The combined memory does not promote two 3060s to a flagship gaming card.
        assert_eq!(caps.gaming_score, 70);
    }

    #[test]
    fn igpu_first_with_nvidia_dgpu_uses_cuda_and_counts_dgpu() {
        let lspci = parse_lspci_gpus(
            "00:02.0 VGA compatible controller: Intel Corporation UHD Graphics 630\n\
             01:00.0 3D controller: NVIDIA Corporation GP107M [GeForce GTX 1050 Ti Mobile]",
        );
        let smi = parse_nvidia_smi_cards("0, NVIDIA GeForce GTX 1050 Ti, 4096, 00000000:01:00.0");
        let mut hw = base_hw();
        hw.chassis = ChassisKind::Laptop;
        hw.gpus = merge_gpu_sources(lspci, smi, vec![]);

        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.ai_backend, "CUDA (NVIDIA)");
        assert_eq!(caps.vram_pooled_gb, Some(4.0));
        assert_eq!(caps.gpu_count, 1);

        let report = evaluate_lifecycle(&hw, SimpleDate::new(2026, 12, 10));
        assert_eq!(report.rpg_class, "Cyber Nomad");
    }

    #[test]
    fn two_amd_via_sysfs_sums_vram_instead_of_max() {
        let c0 = parse_drm_card(
            "card0",
            "0x1002",
            Some(16 * 1024 * 1024 * 1024),
            "PCI_SLOT_NAME=0000:03:00.0\n",
        )
        .unwrap();
        let c1 = parse_drm_card(
            "card1",
            "0x1002",
            Some(16 * 1024 * 1024 * 1024),
            "PCI_SLOT_NAME=0000:04:00.0\n",
        )
        .unwrap();
        let mut hw = base_hw();
        hw.gpus = merge_gpu_sources(vec![], vec![], vec![c0, c1]);
        assert_eq!(hw.gpus.len(), 2);

        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.vram_pooled_gb, Some(32.0));
        assert_eq!(caps.vram_best_gb, Some(16.0));
        assert_eq!(caps.ai_backend, "ROCm / Vulkan (AMD)");
    }

    #[test]
    fn mixed_vendor_nvidia_plus_amd_does_not_pool_across_vendors() {
        let mut hw = base_hw();
        hw.gpus = vec![
            gpu("NVIDIA GeForce RTX 3090", GpuVendor::Nvidia, true, Some(24576)),
            gpu("AMD Radeon RX 7900 XTX", GpuVendor::Amd, true, Some(24576)),
        ];
        let caps = evaluate_capabilities(&hw, 8192);
        // Tie prefers NVIDIA
        assert_eq!(caps.ai_backend, "CUDA (NVIDIA)");
        assert_eq!(caps.vram_gb, Some(24.0));
        assert_eq!(caps.gpu_count, 1);
        assert_eq!(caps.unpooled_gpus, vec!["AMD Radeon RX 7900 XTX (24 GiB)"]);

        hw.gpus = vec![
            gpu("NVIDIA GeForce RTX 3090", GpuVendor::Nvidia, true, Some(24576)),
            gpu("AMD Radeon RX 6600", GpuVendor::Amd, true, Some(8192)),
        ];
        let caps2 = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps2.vram_gb, Some(24.0));
        assert_eq!(caps2.unpooled_gpus, vec!["AMD Radeon RX 6600 (8 GiB)"]);
    }

    #[test]
    fn igpu_only_and_amd_apu_carveout_have_no_pool() {
        let mut hw = base_hw();
        hw.gpus = vec![gpu("AMD Radeon Graphics", GpuVendor::Amd, false, Some(512))];
        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.vram_gb, None);
        assert_eq!(caps.gpu_count, 0);
        assert_eq!(caps.max_gpu_llm, "N/A (no high-VRAM GPU)");
        assert_eq!(caps.gaming_tier, "Indie / 2D / Retro (720p-1080p)");
    }

    #[test]
    fn no_gpu_is_headless_cpu_inference() {
        let mut hw = base_hw();
        hw.gpus = vec![];
        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.gaming_tier, "Headless / Basic 2D");
        assert_eq!(caps.vram_gb, None);
        assert_eq!(caps.ai_backend, "CPU Inference");
    }

    #[test]
    fn apple_silicon_unified_memory_pool() {
        let mut hw = base_hw();
        hw.cpu_model = "Apple M4 Pro".to_string();
        hw.mem_total_mb = 24576;
        hw.gpus = vec![GpuInfo {
            name: "Apple M4 Pro".to_string(),
            vendor: GpuVendor::Apple,
            discrete: false,
            vram_mb: Some((24576 * 70) / 100),
            unified_memory: true,
            bus_id: None,
        }];
        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.ai_backend, "Metal Unified (Apple Silicon)");
        assert_eq!(caps.gpu_count, 1);
        assert!(caps.vram_gb.unwrap() > 16.0);
        assert_eq!(
            format_gpu_lines(&hw.gpus),
            vec!["Apple M4 Pro (unified memory)"]
        );
    }

    #[test]
    fn unified_budget_is_counted_once_and_only_changes_ai() {
        let mut hw = base_hw();
        hw.mem_total_mb = 16 * 1024;
        let mut apple = gpu("Apple M4", GpuVendor::Apple, false, Some(hw.mem_total_mb * 70 / 100));
        apple.unified_memory = true;
        hw.gpus = vec![apple.clone(), apple];
        let default = evaluate_capabilities(&hw, 8192);
        assert_eq!(default.gpu_count, 1);
        assert_eq!(default.max_gpu_llm, "Up to 8B (Q4_K_M / Q8)");
        assert!(default.max_hybrid_llm.contains("N/A"));
        assert!(hw.set_unified_memory_pct(85));
        let raised = evaluate_capabilities(&hw, 8192);
        assert_eq!(raised.gaming_score, default.gaming_score);
        assert_eq!(raised.gaming_summary, default.gaming_summary);
        assert!(raised.max_gpu_llm.contains("14B"));
        for caps in [&default, &raised] {
            assert!(caps.llm_models.iter().all(|m| m.verdict != "Hybrid"));
            assert!(!caps.recommended_models.contains("32B"));
            let qwen = caps.llm_models.iter()
                .find(|m| m.model == "Qwen 2.5 32B" && m.quant == "Q4_K_M").unwrap();
            assert_eq!(qwen.verdict, "No Fit");
        }
        assert!(hw.set_unified_memory_pct(100));
        assert_eq!(evaluate_capabilities(&hw, 8192).vram_gb, Some(16.0));
        assert!(hw.set_unified_memory_pct(1));
        let tiny = evaluate_capabilities(&hw, 8192);
        assert!(tiny.recommended_models.is_empty());
        assert_eq!(tiny.max_gpu_llm, "No listed model fits");
    }

    #[test]
    fn four_rtx_3090_fits_llama_70b_q8_on_four_gpus() {
        let lspci = parse_lspci_gpus(
            "01:00.0 VGA compatible controller: NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)\n\
             02:00.0 VGA compatible controller: NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)\n\
             03:00.0 VGA compatible controller: NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)\n\
             04:00.0 VGA compatible controller: NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)",
        );
        let smi = parse_nvidia_smi_cards(
            "0, NVIDIA GeForce RTX 3090, 24576, 00000000:01:00.0\n\
             1, NVIDIA GeForce RTX 3090, 24576, 00000000:02:00.0\n\
             2, NVIDIA GeForce RTX 3090, 24576, 00000000:03:00.0\n\
             3, NVIDIA GeForce RTX 3090, 24576, 00000000:04:00.0",
        );
        let mut hw = base_hw();
        hw.gpus = merge_gpu_sources(lspci, smi, vec![]);
        assert_eq!(
            format_gpu_lines(&hw.gpus),
            vec!["4x NVIDIA GeForce RTX 3090 (24 GiB each)"]
        );

        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.vram_pooled_gb, Some(96.0));
        assert_eq!(caps.vram_best_gb, Some(24.0));
        assert_eq!(caps.gaming_tier, "4K Ultra / Ray Tracing");
        assert!(caps.ai_tier.contains("4x24 = 96 GiB VRAM"));

        let llama70_q8 = caps
            .llm_models
            .iter()
            .find(|m| m.model == "Llama 3.1 70B" && m.quant == "Q8")
            .unwrap();
        // 75.0 + 2.5 KV + 2.3 overhead (4 cards) = 79.8 GiB <= 86.4 (90% of 96) -> GPU
        assert_eq!(llama70_q8.verdict, "GPU");
        assert_eq!(llama70_q8.gpus_used, 4);
    }

    #[test]
    fn eight_mixed_nvidia_gpus() {
        let mut hw = base_hw();
        hw.gpus = vec![
            gpu("NVIDIA GeForce RTX 4090", GpuVendor::Nvidia, true, Some(24576)),
            gpu("NVIDIA GeForce RTX 4090", GpuVendor::Nvidia, true, Some(24576)),
            gpu("NVIDIA GeForce RTX 4090", GpuVendor::Nvidia, true, Some(24576)),
            gpu("NVIDIA GeForce RTX 4090", GpuVendor::Nvidia, true, Some(24576)),
            gpu("NVIDIA GeForce RTX 3090", GpuVendor::Nvidia, true, Some(24576)),
            gpu("NVIDIA GeForce RTX 3090", GpuVendor::Nvidia, true, Some(24576)),
            gpu("NVIDIA GeForce RTX 3060", GpuVendor::Nvidia, true, Some(12288)),
            gpu("NVIDIA GeForce RTX 3060", GpuVendor::Nvidia, true, Some(12288)),
        ];
        assert_eq!(
            format_gpu_lines(&hw.gpus),
            vec![
                "4x NVIDIA GeForce RTX 4090 (24 GiB each)",
                "2x NVIDIA GeForce RTX 3090 (24 GiB each)",
                "2x NVIDIA GeForce RTX 3060 (12 GiB each)",
            ]
        );
        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.gpu_count, 8);
        assert_eq!(caps.vram_pooled_gb, Some(168.0));
        assert!(caps.ai_tier.contains("8 GPUs, 168 GiB VRAM"));

        let llama70_q4 = caps
            .llm_models
            .iter()
            .find(|m| m.model == "Llama 3.1 70B" && m.quant == "Q4_K_M")
            .unwrap();
        // k=3 -> 72 GiB (90% = 64.8), total 42.5 + 2.5 + 1.8 = 46.8 -> GPU
        assert_eq!(llama70_q4.verdict, "GPU");
        assert_eq!(llama70_q4.gpus_used, 3);
    }

    #[test]
    fn six_distinct_models_display_and_json() {
        let mut hw = base_hw();
        hw.gpus = (1..=6)
            .map(|i| gpu(&format!("NVIDIA RTX Card {}", i), GpuVendor::Nvidia, true, Some(8192)))
            .collect();
        let lines = format_gpu_lines(&hw.gpus);
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[4], "+2 more GPUs (see --json)");

        let report = evaluate_lifecycle(&hw, SimpleDate::new(2026, 12, 10));
        let json = render_json(&hw, &report, None);
        for i in 1..=6 {
            assert!(json.contains(&format!("NVIDIA RTX Card {}", i)));
        }
    }
}
