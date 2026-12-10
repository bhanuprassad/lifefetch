use crate::probe::SystemHardware;

#[derive(Debug, Clone)]
pub struct ModelFit {
    pub model: String,
    pub quant: String,
    pub weights_gb: f64,
    pub kv_cache_gb: f64,
    pub overhead_gb: f64,
    pub total_gb: f64,
    pub verdict: String,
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
    pub context_length: u32,
    pub llm_models: Vec<ModelFit>,
}

pub fn evaluate_capabilities(hw: &SystemHardware, context_length: u32) -> CapabilitiesReport {
    let vram_gb = hw.gpu_vram_mb.map(|mb| mb as f64 / 1024.0);
    let ram_gb = hw.mem_total_mb as f64 / 1024.0;
    let gpu_lower = hw
        .gpus
        .first()
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    let (gaming_tier, gaming_score) = score_gaming(&gpu_lower, vram_gb, hw.cpu_cores, ram_gb);
    let mut g_parts = Vec::new();
    if let Some(v) = vram_gb {
        g_parts.push(format!("{:.0} GiB VRAM", v));
    }
    g_parts.push(format!("{}C/{}T", hw.cpu_cores, hw.cpu_threads));
    g_parts.push(format!("{:.0} GiB RAM", ram_gb));
    if !hw.storage.is_empty() && hw.storage.iter().all(|d| !d.is_rotational) {
        g_parts.push("All-Flash SSD".to_string());
    }
    let gaming_summary = g_parts.join(" • ");

    let ai_backend = detect_ai_backend(&gpu_lower, &hw.cpu_model);
    let llm_models = evaluate_model_fits(vram_gb, ram_gb, context_length);
    let (ai_tier, max_gpu_llm, max_hybrid_llm, recommended_models) =
        summarize_local_ai(vram_gb, &ai_backend, &llm_models);

    CapabilitiesReport {
        gaming_tier,
        gaming_score,
        gaming_summary,
        ai_tier,
        ai_backend,
        max_gpu_llm,
        max_hybrid_llm,
        recommended_models,
        vram_gb,
        context_length,
        llm_models,
    }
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

fn evaluate_model_fits(vram_gb: Option<f64>, ram_gb: f64, context_length: u32) -> Vec<ModelFit> {
    let mut fits = Vec::with_capacity(POPULAR_MODELS.len() * 2);
    let overhead_gb = 0.8; // CUDA/Metal/GGUF runtime & compute buffer overhead

    for spec in &POPULAR_MODELS {
        let kv_gb = estimate_kv_cache_gb(spec, context_length);
        for (quant, weights_gb) in [("Q4_K_M", spec.q4_weights_gb), ("Q8", spec.q8_weights_gb)] {
            let total_gb = weights_gb + kv_gb + overhead_gb;
            let verdict = fit_verdict(total_gb, vram_gb, ram_gb);
            fits.push(ModelFit {
                model: spec.name.to_string(),
                quant: quant.to_string(),
                weights_gb,
                kv_cache_gb: kv_gb,
                overhead_gb,
                total_gb,
                verdict,
            });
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

fn detect_ai_backend(gpu_lower: &str, cpu_lower: &str) -> String {
    if gpu_lower.contains("nvidia") || gpu_lower.contains("geforce") || gpu_lower.contains("rtx") || gpu_lower.contains("gtx") {
        "CUDA (NVIDIA)".to_string()
    } else if cpu_lower.to_lowercase().contains("apple m") {
        "Metal Unified (Apple Silicon)".to_string()
    } else if gpu_lower.contains("amd") || gpu_lower.contains("radeon") {
        "ROCm / Vulkan (AMD)".to_string()
    } else if gpu_lower.contains("intel") {
        "SYCL / Vulkan (Intel)".to_string()
    } else {
        "CPU Inference".to_string()
    }
}

fn size_label_for_model(name: &str) -> &'static str {
    POPULAR_MODELS
        .iter()
        .find(|m| m.name == name)
        .map(|m| m.size_label)
        .unwrap_or("?")
}

fn summarize_local_ai(
    vram_gb: Option<f64>,
    backend: &str,
    llm_models: &[ModelFit],
) -> (String, String, String, String) {
    let vram = vram_gb.unwrap_or(0.0);

    let ai_tier = if vram >= 40.0 {
        "AI Workstation (40+ GiB VRAM)".to_string()
    } else if vram >= 20.0 {
        format!("Enthusiast GPU ({:.0} GiB VRAM)", vram)
    } else if vram >= 11.0 {
        format!("Mid-Range AI ({:.0} GiB VRAM)", vram)
    } else if vram >= 7.0 {
        format!("Entry AI GPU ({:.0} GiB VRAM)", vram)
    } else if vram >= 3.5 && backend.contains("CUDA") {
        format!("Light GPU / Hybrid ({:.0} GiB VRAM)", vram)
    } else if vram >= 3.5 {
        format!("Entry GPU ({:.0} GiB VRAM)", vram)
    } else {
        "CPU-Only Inference".to_string()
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

    let max_gpu_llm = if vram_gb.is_none() {
        "N/A (no high-VRAM GPU)".to_string()
    } else {
        match (max_gpu_q4, max_gpu_q8) {
            (Some(q4), Some(q8)) if q4 != q8 => format!("Up to {} (Q4_K_M) / {} (Q8)", q4, q8),
            (Some(q4), Some(_)) => format!("Up to {} (Q4_K_M / Q8)", q4),
            (Some(q4), None) => format!("Up to {} (Q4_K_M)", q4),
            (None, _) => "Up to 3B-4B (Q4_K_M)".to_string(),
        }
    };

    let max_any_q4 = llm_models
        .iter()
        .filter(|m| m.quant == "Q4_K_M" && is_any_fit(&m.verdict))
        .last()
        .map(|m| size_label_for_model(&m.model));

    let max_hybrid_llm = if vram_gb.is_some() {
        match max_any_q4 {
            Some(size) => format!("Up to {} (Q4 w/ CPU offload)", size),
            None => "Up to 3B-4B (Q4 w/ CPU offload)".to_string(),
        }
    } else {
        match max_any_q4 {
            Some(size) => format!("Up to {} (CPU Q4)", size),
            None => "Up to 3B (CPU Q4)".to_string(),
        }
    };

    let fitting_models: Vec<&str> = llm_models
        .iter()
        .filter(|m| m.quant == "Q4_K_M" && is_any_fit(&m.verdict))
        .map(|m| m.model.as_str())
        .collect();

    let recommended_models = if fitting_models.is_empty() {
        "Llama 3.2 3B • Qwen 2.5 3B • Phi-3 Mini".to_string()
    } else {
        fitting_models.join(" • ")
    };

    (ai_tier, max_gpu_llm, max_hybrid_llm, recommended_models)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::{ChassisKind, StorageDevice};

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
            gpus: vec!["NVIDIA GeForce RTX 3090".to_string()],
            gpu_vram_mb: Some(24576),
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
        hw.gpus = vec!["NVIDIA GeForce GTX 960".to_string()];
        hw.gpu_vram_mb = Some(4096);
        let caps = evaluate_capabilities(&hw, 8192);
        assert_eq!(caps.gaming_tier, "1080p Low-Med / eSports");
        assert!(caps.max_hybrid_llm.contains("32B"));
    }

    #[test]
    fn cpu_only_16gb_hybrid_matches_model_table_across_contexts() {
        let mut hw = base_hw();
        hw.gpus = vec!["Intel Corporation WhiskeyLake-U GT2 [UHD Graphics 620]".to_string()];
        hw.gpu_vram_mb = None;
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

        let caps_32k = evaluate_capabilities(&hw, 32768);
        let qwen_32k = caps_32k
            .llm_models
            .iter()
            .find(|m| m.model == "Qwen 2.5 32B" && m.quant == "Q4_K_M")
            .unwrap();
        assert_eq!(qwen_32k.verdict, "Hybrid");
    }
}
