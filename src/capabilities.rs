use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use crate::gpu::{format_vram_gib, group_gpus, primary_gpu, GpuInfo, GpuVendor};
use crate::probe::SystemHardware;

pub const EXTRA_GPU_OVERHEAD_GB: f64 = 0.5;
const BASE_OVERHEAD_GB: f64 = 0.8;
pub const MODELS_URL: &str =
    "https://raw.githubusercontent.com/bhanuprassad/lifefetch/main/models.json";
const EMBEDDED_MODELS_JSON: &str = include_str!("../models.json");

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
    pub tok_s_min: Option<f64>,
    pub tok_s_max: Option<f64>,
    pub speed_tier: Option<String>,
    pub featured: bool,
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

#[allow(dead_code)]
pub fn evaluate_capabilities(hw: &SystemHardware, context_length: u32) -> CapabilitiesReport {
    evaluate_capabilities_with_catalog(hw, context_length, embedded_catalog())
}

pub fn evaluate_capabilities_with_catalog(
    hw: &SystemHardware,
    context_length: u32,
    catalog: &ModelCatalog,
) -> CapabilitiesReport {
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
    let llm_models = evaluate_model_fits(
        pool.as_ref(),
        ram_gb,
        context_length,
        &hw.cpu_model,
        catalog,
    );
    let (ai_tier, max_gpu_llm, max_hybrid_llm, recommended_models) =
        summarize_local_ai(pool.as_ref(), &ai_backend, &llm_models, catalog);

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

#[derive(Debug, Clone, PartialEq)]
pub struct ModelSpec {
    pub name: String,
    pub size_label: String,
    pub q4_weights_gb: f64,
    pub q8_weights_gb: f64,
    pub q4_active_weights_gb: f64,
    pub q8_active_weights_gb: f64,
    pub layers: u32,
    pub kv_heads: u32,
    pub head_dim: u32,
    pub featured: bool,
}

impl ModelSpec {
    fn active_weights_gb(&self, quant: &str) -> f64 {
        if quant == "Q8" {
            self.q8_active_weights_gb
        } else {
            self.q4_active_weights_gb
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelCatalog {
    #[allow(dead_code)]
    pub schema_version: u32,
    #[allow(dead_code)]
    pub updated: String,
    #[allow(dead_code)]
    pub note: String,
    pub models: Vec<ModelSpec>,
}

#[derive(Debug)]
pub struct CatalogLoad {
    pub catalog: ModelCatalog,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

struct JsonParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while matches!(
            self.bytes.get(self.pos),
            Some(b' ' | b'\n' | b'\r' | b'\t')
        ) {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_document(mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        let value = self.parse_value()?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(format!("unexpected trailing data at byte {}", self.pos));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => self.parse_literal("true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal("false", JsonValue::Bool(false)),
            Some(b'n') => self.parse_literal("null", JsonValue::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            Some(c) => Err(format!(
                "unexpected character '{}' at byte {}",
                c as char, self.pos
            )),
            None => Err("unexpected end of JSON input".to_string()),
        }
    }

    fn parse_literal(&mut self, literal: &str, value: JsonValue) -> Result<JsonValue, String> {
        if self.src[self.pos..].starts_with(literal) {
            self.pos += literal.len();
            Ok(value)
        } else {
            Err(format!("invalid literal at byte {}", self.pos))
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("expected object key string at byte {}", self.pos));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' after key '{}' at byte {}", key, self.pos));
            }
            self.pos += 1;
            let value = self.parse_value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(entries));
                }
                other => {
                    return Err(format!(
                        "expected ',' or '}}' in object at byte {} (found {})",
                        self.pos,
                        other.map(|b| format!("'{}'", b as char)).unwrap_or_else(|| "end of input".to_string())
                    ));
                }
            }
        }
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                other => {
                    return Err(format!(
                        "expected ',' or ']' in array at byte {} (found {})",
                        self.pos,
                        other.map(|b| format!("'{}'", b as char)).unwrap_or_else(|| "end of input".to_string())
                    ));
                }
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.pos += 1; // opening quote
        let mut out = String::new();
        loop {
            let b = self
                .peek()
                .ok_or_else(|| format!("unterminated string at byte {}", self.pos))?;
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = self
                        .peek()
                        .ok_or_else(|| format!("unterminated escape at byte {}", self.pos))?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err(format!(
                                    "incomplete unicode escape at byte {}",
                                    self.pos
                                ));
                            }
                            let hex = &self.src[self.pos..self.pos + 4];
                            if !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
                                return Err(format!(
                                    "invalid unicode escape '\\u{}' at byte {}",
                                    hex, self.pos
                                ));
                            }
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| format!("invalid unicode escape at byte {}", self.pos))?;
                            let ch = char::from_u32(code).ok_or_else(|| {
                                format!("unsupported unicode code point at byte {}", self.pos)
                            })?;
                            out.push(ch);
                            self.pos += 4;
                        }
                        other => {
                            return Err(format!(
                                "invalid escape '\\{}' at byte {}",
                                other as char, self.pos
                            ));
                        }
                    }
                }
                0..=0x1f => {
                    return Err(format!(
                        "unescaped control character in string at byte {}",
                        self.pos
                    ));
                }
                _ => {
                    let ch = self.src[self.pos..]
                        .chars()
                        .next()
                        .ok_or_else(|| format!("invalid UTF-8 at byte {}", self.pos))?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }

    fn parse_number(&mut self) -> Result<f64, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == digits_start {
            return Err(format!("invalid number at byte {}", start));
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(format!("invalid number fraction at byte {}", start));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(format!("invalid number exponent at byte {}", start));
            }
        }
        let raw = &self.src[start..self.pos];
        let value: f64 = raw
            .parse()
            .map_err(|_| format!("invalid number '{}' at byte {}", raw, start))?;
        if !value.is_finite() {
            return Err(format!("non-finite number '{}' at byte {}", raw, start));
        }
        Ok(value)
    }
}

fn object_entries<'a>(
    value: &'a JsonValue,
    context: &str,
) -> Result<&'a [(String, JsonValue)], String> {
    match value {
        JsonValue::Object(entries) => Ok(entries),
        _ => Err(format!("{} must be a JSON object", context)),
    }
}

fn field<'a>(obj: &'a [(String, JsonValue)], key: &str) -> Option<&'a JsonValue> {
    obj.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn required_string(
    obj: &[(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<String, String> {
    match field(obj, key) {
        Some(JsonValue::String(s)) if !s.trim().is_empty() => Ok(s.clone()),
        Some(JsonValue::String(_)) => Err(format!("{}.{} must not be empty", context, key)),
        Some(_) => Err(format!("{}.{} must be a string", context, key)),
        None => Err(format!("{}.{} is required", context, key)),
    }
}

fn optional_string(
    obj: &[(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<Option<String>, String> {
    match field(obj, key) {
        Some(JsonValue::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("{}.{} must be a string", context, key)),
        None => Ok(None),
    }
}

fn required_f64(obj: &[(String, JsonValue)], key: &str, context: &str) -> Result<f64, String> {
    match field(obj, key) {
        Some(JsonValue::Number(n)) if *n > 0.0 => Ok(*n),
        Some(JsonValue::Number(_)) => Err(format!("{}.{} must be greater than 0", context, key)),
        Some(_) => Err(format!("{}.{} must be a number", context, key)),
        None => Err(format!("{}.{} is required", context, key)),
    }
}

fn optional_f64(
    obj: &[(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<Option<f64>, String> {
    match field(obj, key) {
        Some(JsonValue::Number(n)) if *n > 0.0 => Ok(Some(*n)),
        Some(JsonValue::Number(_)) => Err(format!("{}.{} must be greater than 0", context, key)),
        Some(_) => Err(format!("{}.{} must be a number", context, key)),
        None => Ok(None),
    }
}

fn optional_bool(
    obj: &[(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<Option<bool>, String> {
    match field(obj, key) {
        Some(JsonValue::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("{}.{} must be a boolean", context, key)),
        None => Ok(None),
    }
}

fn required_u32(obj: &[(String, JsonValue)], key: &str, context: &str) -> Result<u32, String> {
    match field(obj, key) {
        Some(JsonValue::Number(n))
            if *n > 0.0 && n.fract() == 0.0 && *n <= u32::MAX as f64 =>
        {
            Ok(*n as u32)
        }
        Some(JsonValue::Number(_)) => Err(format!(
            "{}.{} must be a positive integer",
            context, key
        )),
        Some(_) => Err(format!("{}.{} must be a number", context, key)),
        None => Err(format!("{}.{} is required", context, key)),
    }
}

pub fn parse_catalog(json: &str) -> Result<ModelCatalog, String> {
    let root = JsonParser::new(json).parse_document()?;
    let obj = object_entries(&root, "models.json root")?;
    let schema_version = required_u32(obj, "schema_version", "root")?;
    if schema_version != 1 {
        return Err(format!(
            "unsupported models.json schema_version {} (expected 1)",
            schema_version
        ));
    }
    let updated = optional_string(obj, "updated", "root")?.unwrap_or_default();
    let note = optional_string(obj, "note", "root")?.unwrap_or_default();

    let model_values = match field(obj, "models") {
        Some(JsonValue::Array(items)) => items,
        Some(_) => return Err("root.models must be an array".to_string()),
        None => return Err("root.models is required".to_string()),
    };
    if model_values.is_empty() {
        return Err("root.models must contain at least one model".to_string());
    }

    let mut models = Vec::with_capacity(model_values.len());
    for (idx, item) in model_values.iter().enumerate() {
        let context = format!("models[{}]", idx);
        let mobj = object_entries(item, &context)?;
        let name = required_string(mobj, "name", &context)?;
        let size_label = required_string(mobj, "size_label", &context)?;
        let q4_weights_gb = required_f64(mobj, "q4_weights_gb", &context)?;
        let q8_weights_gb = required_f64(mobj, "q8_weights_gb", &context)?;
        let q4_active_weights_gb =
            optional_f64(mobj, "q4_active_weights_gb", &context)?.unwrap_or(q4_weights_gb);
        let q8_active_weights_gb =
            optional_f64(mobj, "q8_active_weights_gb", &context)?.unwrap_or(q8_weights_gb);
        if q4_active_weights_gb > q4_weights_gb + 1e-9 {
            return Err(format!(
                "{}.q4_active_weights_gb cannot exceed q4_weights_gb",
                context
            ));
        }
        if q8_active_weights_gb > q8_weights_gb + 1e-9 {
            return Err(format!(
                "{}.q8_active_weights_gb cannot exceed q8_weights_gb",
                context
            ));
        }
        let layers = required_u32(mobj, "layers", &context)?;
        let kv_heads = required_u32(mobj, "kv_heads", &context)?;
        let head_dim = required_u32(mobj, "head_dim", &context)?;
        let featured = optional_bool(mobj, "featured", &context)?.unwrap_or(false);
        models.push(ModelSpec {
            name,
            size_label,
            q4_weights_gb,
            q8_weights_gb,
            q4_active_weights_gb,
            q8_active_weights_gb,
            layers,
            kv_heads,
            head_dim,
            featured,
        });
    }

    Ok(ModelCatalog {
        schema_version,
        updated,
        note,
        models,
    })
}

pub fn embedded_catalog() -> &'static ModelCatalog {
    static EMBEDDED: OnceLock<ModelCatalog> = OnceLock::new();
    EMBEDDED.get_or_init(|| {
        parse_catalog(EMBEDDED_MODELS_JSON).expect("embedded models.json must be valid")
    })
}

pub fn user_models_path() -> Option<PathBuf> {
    env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join(".config")
            .join("lifefetch")
            .join("models.json")
    })
}

pub fn load_catalog(explicit: Option<&Path>) -> Result<CatalogLoad, String> {
    let config_path = user_models_path();
    load_catalog_with_config(explicit, config_path.as_deref())
}

pub fn load_catalog_with_config(
    explicit: Option<&Path>,
    config_path: Option<&Path>,
) -> Result<CatalogLoad, String> {
    if let Some(path) = explicit {
        let text = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read models catalog '{}': {}", path.display(), e))?;
        let catalog = parse_catalog(&text)
            .map_err(|e| format!("Invalid models catalog '{}': {}", path.display(), e))?;
        return Ok(CatalogLoad {
            catalog,
            warning: None,
        });
    }

    if let Some(path) = config_path {
        if path.exists() {
            match fs::read_to_string(path) {
                Ok(text) => match parse_catalog(&text) {
                    Ok(catalog) => {
                        return Ok(CatalogLoad {
                            catalog,
                            warning: None,
                        });
                    }
                    Err(e) => {
                        return Ok(CatalogLoad {
                            catalog: embedded_catalog().clone(),
                            warning: Some(format!(
                                "ignoring invalid models catalog '{}': {}; using embedded catalog",
                                path.display(),
                                e
                            )),
                        });
                    }
                },
                Err(e) => {
                    return Ok(CatalogLoad {
                        catalog: embedded_catalog().clone(),
                        warning: Some(format!(
                            "could not read models catalog '{}': {}; using embedded catalog",
                            path.display(),
                            e
                        )),
                    });
                }
            }
        }
    }

    Ok(CatalogLoad {
        catalog: embedded_catalog().clone(),
        warning: None,
    })
}

pub fn update_models_catalog() -> Result<PathBuf, String> {
    let dest = user_models_path()
        .ok_or_else(|| "Cannot determine ~/.config path (HOME is not set)".to_string())?;
    let output = Command::new("curl")
        .args(["-fsSL", "--max-time", "30", MODELS_URL])
        .output()
        .map_err(|e| format!("Failed to run curl: {}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "curl failed ({}): {}",
            output.status,
            stderr.trim()
        ));
    }
    let text = String::from_utf8(output.stdout)
        .map_err(|_| "Downloaded models.json is not valid UTF-8".to_string())?;
    parse_catalog(&text)
        .map_err(|e| format!("Downloaded models.json failed validation: {}", e))?;

    let dir = dest
        .parent()
        .ok_or_else(|| format!("Invalid destination path '{}'", dest.display()))?;
    fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create '{}': {}", dir.display(), e))?;
    let tmp = dir.join(format!(".models.json.tmp.{}", std::process::id()));
    fs::write(&tmp, text.as_bytes())
        .map_err(|e| format!("Failed to write '{}': {}", tmp.display(), e))?;
    if let Ok(file) = fs::File::open(&tmp) {
        let _ = file.sync_all();
    }
    if let Err(e) = fs::rename(&tmp, &dest) {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "Failed to replace '{}': {}",
            dest.display(),
            e
        ));
    }
    Ok(dest)
}

/// Conservative fallback for CPU inference without access to DDR speed/channel count.
const SYSTEM_RAM_FALLBACK_BW_GB_S: f64 = 40.0;

struct BandwidthEntry {
    pattern: &'static str,
    gb_s: f64,
}

/// Nominal peak memory bandwidth in GB/s for common GPUs/SoCs.
/// Values are vendor specs, not measured benchmarks; the token estimator scales
/// them down by realistic backend efficiency.
const MEMORY_BANDWIDTH_TABLE: &[BandwidthEntry] = &[
    // NVIDIA GeForce (specific variants first)
    BandwidthEntry { pattern: "rtx 5090", gb_s: 1792.0 },
    BandwidthEntry { pattern: "rtx 5080", gb_s: 960.0 },
    BandwidthEntry { pattern: "rtx 5070 ti", gb_s: 896.0 },
    BandwidthEntry { pattern: "rtx 5070", gb_s: 672.0 },
    BandwidthEntry { pattern: "rtx 5060 ti", gb_s: 448.0 },
    BandwidthEntry { pattern: "rtx 5060", gb_s: 448.0 },
    BandwidthEntry { pattern: "rtx 4090", gb_s: 1008.0 },
    BandwidthEntry { pattern: "rtx 4080 super", gb_s: 736.0 },
    BandwidthEntry { pattern: "rtx 4080", gb_s: 717.0 },
    BandwidthEntry { pattern: "rtx 4070 ti super", gb_s: 672.0 },
    BandwidthEntry { pattern: "rtx 4070 ti", gb_s: 504.0 },
    BandwidthEntry { pattern: "rtx 4070 super", gb_s: 504.0 },
    BandwidthEntry { pattern: "rtx 4070", gb_s: 504.0 },
    BandwidthEntry { pattern: "rtx 4060 ti", gb_s: 288.0 },
    BandwidthEntry { pattern: "rtx 4060", gb_s: 272.0 },
    BandwidthEntry { pattern: "rtx 3090 ti", gb_s: 1008.0 },
    BandwidthEntry { pattern: "rtx 3090", gb_s: 936.0 },
    BandwidthEntry { pattern: "rtx 3080 ti", gb_s: 912.0 },
    BandwidthEntry { pattern: "rtx 3080", gb_s: 760.0 },
    BandwidthEntry { pattern: "rtx 3070 ti", gb_s: 608.0 },
    BandwidthEntry { pattern: "rtx 3070", gb_s: 448.0 },
    BandwidthEntry { pattern: "rtx 3060 ti", gb_s: 448.0 },
    BandwidthEntry { pattern: "rtx 3060", gb_s: 360.0 },
    BandwidthEntry { pattern: "rtx 3050", gb_s: 224.0 },
    BandwidthEntry { pattern: "rtx 2080 ti", gb_s: 616.0 },
    BandwidthEntry { pattern: "rtx 2080 super", gb_s: 496.0 },
    BandwidthEntry { pattern: "rtx 2080", gb_s: 448.0 },
    BandwidthEntry { pattern: "rtx 2070", gb_s: 448.0 },
    BandwidthEntry { pattern: "rtx 2060", gb_s: 336.0 },
    BandwidthEntry { pattern: "gtx 1080 ti", gb_s: 484.0 },
    BandwidthEntry { pattern: "gtx 1080", gb_s: 320.0 },
    BandwidthEntry { pattern: "gtx 1070", gb_s: 256.0 },
    BandwidthEntry { pattern: "gtx 1060", gb_s: 192.0 },
    BandwidthEntry { pattern: "gtx 1660 super", gb_s: 336.0 },
    BandwidthEntry { pattern: "gtx 1660 ti", gb_s: 288.0 },
    BandwidthEntry { pattern: "gtx 1660", gb_s: 192.0 },
    BandwidthEntry { pattern: "gtx 1650", gb_s: 128.0 },
    BandwidthEntry { pattern: "gtx 980 ti", gb_s: 337.0 },
    BandwidthEntry { pattern: "gtx 980", gb_s: 224.0 },
    BandwidthEntry { pattern: "gtx 970", gb_s: 224.0 },
    BandwidthEntry { pattern: "gtx 960", gb_s: 112.0 },
    BandwidthEntry { pattern: "gtx 750 ti", gb_s: 86.0 },
    // AMD Radeon
    BandwidthEntry { pattern: "rx 9070 xt", gb_s: 640.0 },
    BandwidthEntry { pattern: "rx 7900 xtx", gb_s: 960.0 },
    BandwidthEntry { pattern: "rx 7900 xt", gb_s: 800.0 },
    BandwidthEntry { pattern: "rx 7800 xt", gb_s: 624.0 },
    BandwidthEntry { pattern: "rx 7700 xt", gb_s: 432.0 },
    BandwidthEntry { pattern: "rx 7600", gb_s: 288.0 },
    BandwidthEntry { pattern: "rx 6900 xt", gb_s: 512.0 },
    BandwidthEntry { pattern: "rx 6800 xt", gb_s: 512.0 },
    BandwidthEntry { pattern: "rx 6800", gb_s: 512.0 },
    BandwidthEntry { pattern: "rx 6700 xt", gb_s: 432.0 },
    BandwidthEntry { pattern: "rx 6650 xt", gb_s: 280.0 },
    BandwidthEntry { pattern: "rx 6600", gb_s: 224.0 },
    BandwidthEntry { pattern: "rx 5700 xt", gb_s: 448.0 },
    BandwidthEntry { pattern: "rx 580", gb_s: 256.0 },
    BandwidthEntry { pattern: "vega 64", gb_s: 484.0 },
    // Intel Arc
    BandwidthEntry { pattern: "arc b580", gb_s: 456.0 },
    BandwidthEntry { pattern: "arc b570", gb_s: 380.0 },
    BandwidthEntry { pattern: "arc a770", gb_s: 512.0 },
    BandwidthEntry { pattern: "arc a750", gb_s: 512.0 },
    BandwidthEntry { pattern: "arc a580", gb_s: 512.0 },
    BandwidthEntry { pattern: "arc a380", gb_s: 186.0 },
    // Apple Silicon (most specific first)
    BandwidthEntry { pattern: "m4 max", gb_s: 546.0 },
    BandwidthEntry { pattern: "m4 pro", gb_s: 273.0 },
    BandwidthEntry { pattern: "m4", gb_s: 120.0 },
    BandwidthEntry { pattern: "m3 ultra", gb_s: 819.0 },
    BandwidthEntry { pattern: "m3 max", gb_s: 400.0 },
    BandwidthEntry { pattern: "m3 pro", gb_s: 150.0 },
    BandwidthEntry { pattern: "m3", gb_s: 100.0 },
    BandwidthEntry { pattern: "m2 ultra", gb_s: 800.0 },
    BandwidthEntry { pattern: "m2 max", gb_s: 400.0 },
    BandwidthEntry { pattern: "m2 pro", gb_s: 200.0 },
    BandwidthEntry { pattern: "m2", gb_s: 100.0 },
    BandwidthEntry { pattern: "m1 ultra", gb_s: 800.0 },
    BandwidthEntry { pattern: "m1 max", gb_s: 400.0 },
    BandwidthEntry { pattern: "m1 pro", gb_s: 200.0 },
    BandwidthEntry { pattern: "m1", gb_s: 68.0 },
];

fn lookup_bandwidth_gb_s(name: &str) -> Option<f64> {
    let lower = name.to_lowercase();
    MEMORY_BANDWIDTH_TABLE
        .iter()
        .find(|entry| lower.contains(entry.pattern))
        .map(|entry| entry.gb_s)
}

fn gpu_bandwidth_gb_s(pool: &GpuPool) -> f64 {
    if let Some(name) = pool.names.first() {
        if let Some(bw) = lookup_bandwidth_gb_s(name) {
            return bw;
        }
    }
    match pool.vendor {
        GpuVendor::Nvidia => 300.0,
        GpuVendor::Amd => 320.0,
        GpuVendor::Intel => 200.0,
        GpuVendor::Apple => 120.0,
        GpuVendor::Other => 288.0,
    }
}

fn cpu_bandwidth_gb_s(cpu_model: &str) -> f64 {
    if cpu_model.to_lowercase().contains("apple m") {
        lookup_bandwidth_gb_s(cpu_model).unwrap_or(120.0)
    } else {
        SYSTEM_RAM_FALLBACK_BW_GB_S
    }
}

#[allow(clippy::too_many_arguments)]
fn estimate_speed(
    verdict: &str,
    active_weights_gb: f64,
    weights_gb: f64,
    kv_gb: f64,
    overhead_gb: f64,
    vram_gb: Option<f64>,
    pool: Option<&GpuPool>,
    cpu_model: &str,
) -> Option<(f64, f64, String)> {
    if active_weights_gb <= 0.0 || !active_weights_gb.is_finite() {
        return None;
    }

    let (effective_bw, eff_min, eff_max) = match verdict {
        "GPU" | "GPU (Tight)" => {
            let p = pool?;
            (gpu_bandwidth_gb_s(p), 0.60, 0.80)
        }
        "CPU" => (cpu_bandwidth_gb_s(cpu_model), 0.40, 0.65),
        "Hybrid" => {
            let p = pool?;
            let vram = vram_gb?;
            let usable_weights = (vram * 0.90 - kv_gb - overhead_gb).max(0.0);
            let frac_vram = (usable_weights / weights_gb.max(0.001)).clamp(0.0, 1.0);
            let frac_cpu = 1.0 - frac_vram;
            let raw_bw = frac_vram * gpu_bandwidth_gb_s(p)
                + frac_cpu * cpu_bandwidth_gb_s(cpu_model);
            // Offloaded layers cross PCIe every token; penalize more when more spills to CPU.
            let mut pcie_penalty = 0.55 + 0.25 * frac_vram;
            let is_moe = active_weights_gb < weights_gb * 0.98;
            if is_moe && frac_vram > 0.0 && frac_cpu > 0.0 {
                // Routed experts span layers, so spilled MoE weights pay extra host-RAM/PCIe cost.
                let moe_spill_penalty = (1.0 - 1.05 * frac_cpu).max(0.50);
                pcie_penalty *= moe_spill_penalty;
            }
            let eff_min = 0.40 + (0.60 - 0.40) * frac_vram;
            let eff_max = 0.65 + (0.80 - 0.65) * frac_vram;
            (raw_bw * pcie_penalty, eff_min, eff_max)
        }
        _ => return None,
    };

    let tok_min = effective_bw * eff_min / active_weights_gb;
    let tok_max = effective_bw * eff_max / active_weights_gb;
    if !tok_min.is_finite() || !tok_max.is_finite() || tok_max <= 0.0 {
        return None;
    }
    let midpoint = (tok_min + tok_max) / 2.0;
    let tier = if midpoint >= 15.0 {
        "fast"
    } else if midpoint >= 4.0 {
        "usable"
    } else {
        "crawl"
    };
    Some((tok_min, tok_max, tier.to_string()))
}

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

fn evaluate_model_fits(
    pool: Option<&GpuPool>,
    ram_gb: f64,
    context_length: u32,
    cpu_model: &str,
    catalog: &ModelCatalog,
) -> Vec<ModelFit> {
    let mut fits = Vec::with_capacity(catalog.models.len() * 2);

    for spec in &catalog.models {
        let kv_gb = estimate_kv_cache_gb(spec, context_length);
        for (quant, weights_gb) in [("Q4_K_M", spec.q4_weights_gb), ("Q8", spec.q8_weights_gb)] {
            let active_weights_gb = spec.active_weights_gb(quant);
            if let Some(p) = pool {
                let mut best_k = 1usize;
                let mut best_overhead = BASE_OVERHEAD_GB;
                let mut best_total = weights_gb + kv_gb + BASE_OVERHEAD_GB;
                let mut best_verdict = String::from("No Fit");
                let mut best_rank = u8::MAX;
                let mut best_vram_gb = p.cards_mb.first().copied().unwrap_or(0) as f64 / 1024.0;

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
                        best_vram_gb = vram_k;
                    }
                }

                let speed = estimate_speed(
                    &best_verdict,
                    active_weights_gb,
                    weights_gb,
                    kv_gb,
                    best_overhead,
                    Some(best_vram_gb),
                    Some(p),
                    cpu_model,
                );
                let (tok_s_min, tok_s_max, speed_tier) = match speed {
                    Some((lo, hi, tier)) => (Some(lo), Some(hi), Some(tier)),
                    None => (None, None, None),
                };
                fits.push(ModelFit {
                    model: spec.name.clone(),
                    quant: quant.to_string(),
                    weights_gb,
                    kv_cache_gb: kv_gb,
                    overhead_gb: best_overhead,
                    total_gb: best_total,
                    verdict: best_verdict,
                    gpus_used: best_k,
                    tok_s_min,
                    tok_s_max,
                    speed_tier,
                    featured: spec.featured,
                });
            } else {
                let total_gb = weights_gb + kv_gb + BASE_OVERHEAD_GB;
                let verdict = fit_verdict(total_gb, None, ram_gb);
                let speed = estimate_speed(
                    &verdict,
                    active_weights_gb,
                    weights_gb,
                    kv_gb,
                    BASE_OVERHEAD_GB,
                    None,
                    None,
                    cpu_model,
                );
                let (tok_s_min, tok_s_max, speed_tier) = match speed {
                    Some((lo, hi, tier)) => (Some(lo), Some(hi), Some(tier)),
                    None => (None, None, None),
                };
                fits.push(ModelFit {
                    model: spec.name.clone(),
                    quant: quant.to_string(),
                    weights_gb,
                    kv_cache_gb: kv_gb,
                    overhead_gb: BASE_OVERHEAD_GB,
                    total_gb,
                    verdict,
                    gpus_used: 0,
                    tok_s_min,
                    tok_s_max,
                    speed_tier,
                    featured: spec.featured,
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

fn size_label_for_model<'a>(catalog: &'a ModelCatalog, name: &str) -> &'a str {
    catalog
        .models
        .iter()
        .find(|m| m.name == name)
        .map(|m| m.size_label.as_str())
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
    catalog: &ModelCatalog,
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
        .max_by(|a, b| a.weights_gb.total_cmp(&b.weights_gb))
        .map(|m| size_label_for_model(catalog, &m.model));
    let max_gpu_q8 = llm_models
        .iter()
        .filter(|m| m.quant == "Q8" && is_gpu_fit(&m.verdict))
        .max_by(|a, b| a.weights_gb.total_cmp(&b.weights_gb))
        .map(|m| size_label_for_model(catalog, &m.model));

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
        .max_by(|a, b| a.weights_gb.total_cmp(&b.weights_gb))
        .map(|m| size_label_for_model(catalog, &m.model));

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

    fn find_fit<'a>(caps: &'a CapabilitiesReport, model: &str, quant: &str) -> &'a ModelFit {
        caps.llm_models
            .iter()
            .find(|m| m.model == model && m.quant == quant)
            .unwrap()
    }

    #[test]
    fn gpu_estimate_is_a_realistic_range_and_fast() {
        let hw = base_hw();
        let caps = evaluate_capabilities(&hw, 8192);
        let fit = find_fit(&caps, "Llama 3.1 8B", "Q4_K_M");
        assert_eq!(fit.verdict, "GPU");
        let lo = fit.tok_s_min.unwrap();
        let hi = fit.tok_s_max.unwrap();
        assert!(lo > 50.0 && hi > lo && hi < 200.0, "unexpected range {lo}-{hi}");
        assert_eq!(fit.speed_tier.as_deref(), Some("fast"));
    }

    #[test]
    fn apple_silicon_uses_unified_memory_bandwidth() {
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
        let fit = find_fit(&caps, "Llama 3.1 8B", "Q4_K_M");
        assert!(fit.verdict == "GPU" || fit.verdict == "GPU (Tight)");
        let lo = fit.tok_s_min.unwrap();
        let hi = fit.tok_s_max.unwrap();
        // M4 Pro nominal bandwidth 273 GB/s -> roughly 33-45 tok/s for 8B Q4.
        assert!(lo > 20.0 && hi > lo && hi < 60.0, "unexpected range {lo}-{hi}");
        assert_eq!(fit.speed_tier.as_deref(), Some("fast"));
    }

    #[test]
    fn cpu_only_uses_conservative_system_ram_fallback() {
        let mut hw = base_hw();
        hw.gpus.clear();
        hw.cpu_model = "Intel(R) Core(TM) i7-6700K CPU @ 4.00GHz".to_string();
        hw.mem_total_mb = 32768;
        let caps = evaluate_capabilities(&hw, 8192);
        let fit = find_fit(&caps, "Llama 3.1 8B", "Q4_K_M");
        assert_eq!(fit.verdict, "CPU");
        let lo = fit.tok_s_min.unwrap();
        let hi = fit.tok_s_max.unwrap();
        // 40 GB/s conservative fallback, 40-65% CPU efficiency -> ~3.3-5.3 tok/s.
        assert!(lo > 2.0 && lo < 5.0, "unexpected min {lo}");
        assert!(hi > lo && hi < 7.0, "unexpected max {hi}");
        assert_eq!(fit.speed_tier.as_deref(), Some("usable"));
    }

    #[test]
    fn hybrid_2gb_vram_plus_32gb_ram_penalizes_offload() {
        let mut hw = base_hw();
        hw.cpu_model = "Intel(R) Core(TM) i7-6700K CPU @ 4.00GHz".to_string();
        hw.mem_total_mb = 32768;
        hw.gpus = vec![gpu(
            "NVIDIA GeForce GTX 960",
            GpuVendor::Nvidia,
            true,
            Some(2048),
        )];
        let caps = evaluate_capabilities(&hw, 8192);
        let hybrid = find_fit(&caps, "Llama 3.1 8B", "Q4_K_M");
        assert_eq!(hybrid.verdict, "Hybrid");
        let lo = hybrid.tok_s_min.unwrap();
        let hi = hybrid.tok_s_max.unwrap();
        assert!(lo > 0.0 && lo < 3.0 && hi > lo && hi < 4.0, "unexpected range {lo}-{hi}");
        assert_eq!(hybrid.speed_tier.as_deref(), Some("crawl"));

        // Offload must not be estimated faster than the same machine's CPU-only path.
        hw.gpus.clear();
        let cpu_caps = evaluate_capabilities(&hw, 8192);
        let cpu_only = find_fit(&cpu_caps, "Llama 3.1 8B", "Q4_K_M");
        assert!(hybrid.tok_s_max.unwrap() < cpu_only.tok_s_max.unwrap());
    }

    #[test]
    fn moe_fits_by_total_weights_but_speeds_by_active_weights() {
        let caps = evaluate_capabilities(&base_hw(), 8192);
        let moe = find_fit(&caps, "Qwen3 30B-A3B", "Q4_K_M");
        let dense = find_fit(&caps, "Qwen 2.5 32B", "Q4_K_M");

        // Memory fit uses the full 30B parameter footprint, not the 3B active slice.
        assert!(moe.weights_gb > 18.0);
        assert!(moe.total_gb > 20.0);
        assert!(moe.verdict == "GPU (Tight)" || moe.verdict == "GPU");

        // Tokens/sec uses only active weights, so MoE is far faster than dense 32B.
        assert!(moe.tok_s_min.unwrap() > 100.0);
        assert!(moe.tok_s_min.unwrap() > dense.tok_s_min.unwrap() * 5.0);
        assert!(moe.tok_s_max.unwrap() > dense.tok_s_max.unwrap() * 5.0);
    }

    #[test]
    fn moe_hybrid_offload_penalizes_spilled_experts() {
        // Qwen3 30B-A3B Q8 is 32.0 GiB of weights + ~1.55 GiB KV/overhead: it spills
        // from a 24 GiB RTX 3090 onto 32 GiB of system RAM.
        let caps = evaluate_capabilities(&base_hw(), 8192);
        let moe = find_fit(&caps, "Qwen3 30B-A3B", "Q8");
        assert_eq!(moe.verdict, "Hybrid");
        let lo = moe.tok_s_min.unwrap();
        let hi = moe.tok_s_max.unwrap();
        // Without the MoE spill penalty this was ~62-88 tok/s. Spilled experts must
        // stay clearly below that optimistic range.
        assert!(lo > 20.0 && lo < 45.0, "unexpected min {lo}");
        assert!(hi > lo && hi < 58.0, "unexpected max {hi}");

        // Even with the conservative penalty, active-weight speed beats dense 32B Q8.
        let dense = find_fit(&caps, "Qwen 2.5 32B", "Q8");
        assert_eq!(dense.verdict, "Hybrid");
        assert!(hi > dense.tok_s_max.unwrap() * 3.0);
    }

    #[test]
    fn caps_display_and_json_include_bandwidth_estimates() {
        let hw = base_hw();
        let caps = evaluate_capabilities(&hw, 8192);
        let report = evaluate_lifecycle(&hw, SimpleDate::new(2026, 12, 21));

        let hud = render_gaming(&hw, &report, Some(&caps), true, false, false);
        assert!(hud.contains("tok/s"));
        assert!(hud.contains("bandwidth-based estimates, not measured benchmarks"));
        assert!(hud.contains("Showing 5 featured tiers; use --all-models for full catalog"));
        assert!(hud.contains("Qwen3 30B-A3B"));
        assert!(!hud.contains("Generic 30B-A3B MoE"));

        let hud_all = crate::display::render_gaming_with_options(
            &hw, &report, Some(&caps), true, false, false, true,
        );
        assert!(hud_all.contains("Generic 30B-A3B MoE"));
        assert!(!hud_all.contains("Showing 5 featured tiers"));

        let classic = crate::display::render_classic(&hw, &report, Some(&caps), true, false, false);
        assert!(classic.contains("tok/s"));
        assert!(classic.contains("bandwidth-based estimates, not measured benchmarks"));
        assert!(classic.contains("Showing 5 featured tiers; use --all-models for full catalog"));

        let json = render_json(&hw, &report, Some(&caps));
        assert!(json.contains("\"tok_s_min\":"));
        assert!(json.contains("\"tok_s_max\":"));
        assert!(json.contains("\"speed_tier\": \"fast\""));
        assert!(json.contains("\"featured\": true"));
        assert!(json.contains("\"featured\": false"));
    }

    #[test]
    fn parses_valid_catalog_and_defaults_dense_active_weights() {
        let valid = r#"{
          "schema_version": 1,
          "updated": "2026-12-21",
          "models": [
            {
              "name": "Dense 8B",
              "size_label": "8B",
              "q4_weights_gb": 4.9,
              "q8_weights_gb": 8.5,
              "layers": 32,
              "kv_heads": 8,
              "head_dim": 128
            },
            {
              "name": "MoE 30B-A3B",
              "size_label": "30B-A3B",
              "q4_weights_gb": 18.6,
              "q8_weights_gb": 32.0,
              "q4_active_weights_gb": 2.1,
              "q8_active_weights_gb": 3.6,
              "layers": 48,
              "kv_heads": 4,
              "head_dim": 128
            }
          ]
        }"#;
        let catalog = parse_catalog(valid).unwrap();
        assert_eq!(catalog.schema_version, 1);
        assert_eq!(catalog.updated, "2026-12-21");
        assert_eq!(catalog.models.len(), 2);
        assert_eq!(catalog.models[0].q4_active_weights_gb, 4.9);
        assert_eq!(catalog.models[0].q8_active_weights_gb, 8.5);
        assert_eq!(catalog.models[1].q4_active_weights_gb, 2.1);
        assert_eq!(catalog.models[1].q8_active_weights_gb, 3.6);
        assert_eq!(catalog.models[1].size_label, "30B-A3B");
        assert!(!catalog.models[0].featured);
        assert!(!catalog.models[1].featured);

        let featured = valid.replace(
            r#""name": "Dense 8B","#,
            r#""name": "Dense 8B", "featured": true,"#,
        );
        let catalog = parse_catalog(&featured).unwrap();
        assert!(catalog.models[0].featured);
        assert!(!catalog.models[1].featured);
    }

    #[test]
    fn embedded_catalog_marks_five_distinct_featured_tiers() {
        let catalog = embedded_catalog();
        assert_eq!(catalog.models.len(), 13);
        let featured: Vec<&str> = catalog
            .models
            .iter()
            .filter(|m| m.featured)
            .map(|m| m.name.as_str())
            .collect();
        assert_eq!(
            featured,
            vec![
                "Llama 3.1 8B",
                "Qwen 2.5 14B",
                "Qwen3 30B-A3B",
                "Qwen3 32B",
                "Llama 3.3 70B",
            ]
        );
    }

    #[test]
    fn rejects_malformed_catalogs_with_errors() {
        let malformed = [
            "",
            "{",
            r#"{"schema_version": 1, "models": [}"#,
            r#"{"schema_version": 2, "models": []}"#,
            r#"{"schema_version": 1, "models": []}"#,
            r#"{"schema_version": 1, "models": [{"name": "X"}]}"#,
            r#"{"schema_version": 1, "models": [{"name": "X", "size_label": "X", "q4_weights_gb": -1, "q8_weights_gb": 2, "layers": 1, "kv_heads": 1, "head_dim": 1}]}"#,
            r#"{"schema_version": 1, "models": [{"name": "X", "size_label": "X", "q4_weights_gb": 2, "q8_weights_gb": 3, "q4_active_weights_gb": 4, "layers": 1, "kv_heads": 1, "head_dim": 1}]}"#,
            r#"{"schema_version": 1, "models": [{"name": "X", "size_label": "X", "q4_weights_gb": 2, "q8_weights_gb": 3, "layers": 1.5, "kv_heads": 1, "head_dim": 1}]}"#,
            r#"{"schema_version": 1, "models": [{"name": "X", "size_label": "X", "q4_weights_gb": 2, "q8_weights_gb": 3, "layers": 1, "kv_heads": 1, "head_dim": 1, "featured": "yes"}]}"#,
            r#"{"schema_version": 1, "models": [{"name": "X", "size_label": "X", "q4_weights_gb": 2, "q8_weights_gb": 3, "layers": 1, "kv_heads": 1, "head_dim": 1},]}"#,
            r#"{"schema_version": 1, "models": [], "note": "bad \q escape"}"#,
        ];
        for input in malformed {
            let err = parse_catalog(input).expect_err(input);
            assert!(!err.is_empty(), "empty error for {input}");
        }
    }

    #[test]
    fn custom_and_malformed_user_catalogs_fallback_as_designed() {
        let dir = std::env::temp_dir().join(format!(
            "lifefetch-models-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let bad = dir.join("bad.json");
        std::fs::write(&bad, "{ definitely not json").unwrap();
        let fallback = load_catalog_with_config(None, Some(&bad)).unwrap();
        assert!(fallback.warning.is_some());
        assert_eq!(fallback.catalog, *embedded_catalog());

        let missing = dir.join("missing.json");
        let missing_load = load_catalog_with_config(None, Some(&missing)).unwrap();
        assert!(missing_load.warning.is_none());
        assert_eq!(missing_load.catalog, *embedded_catalog());

        let explicit = load_catalog_with_config(Some(&bad), None);
        assert!(explicit.is_err());

        let custom = r#"{
          "schema_version": 1,
          "models": [{
            "name": "Custom 1B",
            "size_label": "1B",
            "q4_weights_gb": 0.7,
            "q8_weights_gb": 1.2,
            "layers": 16,
            "kv_heads": 4,
            "head_dim": 64
          }]
        }"#;
        let good = dir.join("good.json");
        std::fs::write(&good, custom).unwrap();
        let loaded = load_catalog_with_config(None, Some(&good)).unwrap();
        assert!(loaded.warning.is_none());
        assert_eq!(loaded.catalog.models.len(), 1);
        assert_eq!(loaded.catalog.models[0].name, "Custom 1B");

        let explicit_good = load_catalog_with_config(Some(&good), Some(&bad)).unwrap();
        assert!(explicit_good.warning.is_none());
        assert_eq!(explicit_good.catalog.models[0].name, "Custom 1B");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
