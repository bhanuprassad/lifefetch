# lifefetch

**How old is your rig? What can it still do?**

A tiny Rust CLI that reveals your hardware's era, gaming potential and which local AI models it can run. Built for Linux and macOS with no external Rust crates.

![Pop!_OS desktop showing the Mature era and model fit estimates on an RTX 3090](assets/demo.png)

```bash
cargo install --git https://github.com/bhanuprassad/lifefetch
lifefetch --caps
```

[Other install options](#installation) · [CLI options](#cli-options) · [How estimates work](#how-estimates-work)

## Try it

```bash
lifefetch --verbose --caps       # Component lifecycle and model fit at 8k
lifefetch --caps --context 32k   # See what changes with a longer context
lifefetch -C --all-models        # Show the full 13-tier model catalog in the HUD
lifefetch --classic              # Classic two-column layout
lifefetch --roast                # Bring back the EXPIRED treatment
```

On the 24 GiB RTX 3090 above, Qwen 2.5 32B Q4_K_M needs an estimated **22.7 GiB at 8k** and **28.7 GiB at 32k**. The longer context pushes part of the model into system RAM. These are memory estimates, not measured inference speeds.

<details>
<summary>Desktop output in plain text</summary>

```text

       ╔═══════════════╗         user@linux  [LVL 6 • Heavy Battlestation]
     ╔═╝  ▄▄▄▄▄▄▄▄▄▄▄  ╚═╗       ══════════════════════════════════════════════
    ╔╝   █  ▄▄   ▄▄  █   ╚╗      OS: Pop!_OS 24.04 LTS (x86_64)
    ║    █  ▀▀   ▀▀  █    ║      Rig: Alienware Aurora Ryzen Edition (Desktop)
    ║  ╔═╩═══════════╩═╗  ║      CPU: AMD Ryzen 9 5950X 16-Core Processor (16C/32T)
    ║  ║  ♥  LIFE  ♥   ║  ║      GPU: NVIDIA GeForce RTX 3090 (24 GiB)
    ║  ║  ▄█▄ ▄█▄ ▄█▄  ║  ║      RAM: [████░░░░░░] 13.1/30.2 GiB
    ║  ║   ▀   ▀   ▀   ║  ║      Storage: 2 drives (5024 GB total)
    ║  ╚═╦═══════════╦═╝  ║      Uptime: 3d 11h 49m
    ║   ╔╩═══════════╩╗   ║
    ╚╗  ║  ◄►  ▲▼  ●  ║  ╔╝      ══[ HARDWARE ERA & LIFECYCLE ]════════════════
     ╚═╗╚═════════════╝╔═╝       Era: [♥♥♥♡♡♡♡♡♡♡] 35/108 MOS (32%) [MATURE]
       ╚═══════════════╝         Timeline: CPU Launched Nov 2020 (6y 1m old) | Typical Lifecycle Nov 2029 (2y 11m left)
        [ HARDWARE HUD ]         Buffs: + Multi-Core Titan (16C/32T)  + High-RAM (30 GiB)  + All-Flash NVMe/SSD  + Fresh Firmware

                                 ══[ CAPABILITIES: GAMING & LOCAL AI ]═════════
                                 Gaming: [██████████] 4K Ultra / Ray Tracing (95/100)
                                 Rig Specs: 24 GiB VRAM • 16C/32T • 30 GiB RAM • All-Flash SSD
                                 AI Tier: Enthusiast GPU (24 GiB VRAM) [CUDA (NVIDIA)]
                                 GPU LLM: Up to 32B (Q4_K_M) / 14B (Q8)
                                 Hybrid: Up to 70B (Q4 w/ CPU offload)
                                 LLM Fit @ 8k ctx (weights + FP16 KV + 0.8G overhead)
                                 Note: tok/s are bandwidth-based estimates, not measured benchmarks
                                 Llama 3.1 8B  Q4_K_M: 4.9+1.0KV=6.7G [GPU] ~115-153 tok/s (fast)          |  Q8: 8.5+1.0KV=10.3G [GPU] ~66-88 tok/s (fast)
                                 Qwen 2.5 14B  Q4_K_M: 9.0+1.5KV=11.3G [GPU] ~62-83 tok/s (fast)           |  Q8: 15.7+1.5KV=18.0G [GPU] ~36-48 tok/s (fast)
                                 Qwen3 30B-A3B Q4_K_M: 18.6+0.8KV=20.2G [GPU] ~267-357 tok/s (fast)        |  Q8: 32.0+0.8KV=33.5G [Hybrid] ~38-53 tok/s (fast)
                                 Qwen3 32B     Q4_K_M: 20.0+2.0KV=22.8G [GPU (Tight)] ~28-37 tok/s (fast)  |  Q8: 34.9+2.0KV=37.7G [Hybrid] ~5-7 tok/s (usable)
                                 Llama 3.3 70B Q4_K_M: 42.5+2.5KV=45.8G [Hybrid] ~3-5 tok/s (crawl)        |  Q8: 75.0+2.5KV=78.3G [No Fit]
                                 Showing 5 featured tiers; use --all-models for full catalog
```

</details>

### Apple Silicon

The base M4 dates to May 2024. For M4 Pro and M4 Max, the timeline starts in [November 2024, when the first models shipped](https://www.apple.com/newsroom/2024/10/new-macbook-pro-features-m4-family-of-chips-and-apple-intelligence/).

```bash
lifefetch -C
lifefetch --unified-memory-pct 85
```

Apple Silicon shares one memory pool between the CPU and GPU. By default, lifefetch budgets 70% of physical memory for inference. On a 16 GiB Mac, setting the budget to 85% raises it from 11.2 to 13.6 GiB. Qwen 2.5 32B Q4_K_M still shows `No Fit` at 8k. There is no separate RAM pool for hybrid offload.

The override accepts whole percentages from 1 to 100 and enables `--caps`. It changes only the estimate for this run. Leave headroom for macOS and other applications.

![Apple M4 Pro output from macOS with a 16.8 GiB unified memory budget](docs/macos-demo.png)

<details>
<summary>Apple Silicon output in plain text</summary>

```text
       ╔═══════════════╗         user@mac  [LVL 2 • Field Runner]
     ╔═╝  ▄▄▄▄▄▄▄▄▄▄▄  ╚═╗       ══════════════════════════════════════════════
    ╔╝   █  ▄▄   ▄▄  █   ╚╗      OS: macOS 27.2.1 (aarch64)
    ║    █  ▀▀   ▀▀  █    ║      Rig: Apple Mac16,8 (Laptop)
    ║  ╔═╩═══════════╩═╗  ║      CPU: Apple M4 Pro (14C/14T)
    ║  ║  ♥  LIFE  ♥   ║  ║      GPU: Apple M4 Pro (unified memory)
    ║  ║  ▄█▄ ▄█▄ ▄█▄  ║  ║      RAM: [███████░░░] 17.1/24.0 GiB
    ║  ║   ▀   ▀   ▀   ║  ║      Storage: APPLE SSD AP1024Z (1000 GB)
    ║  ╚═╦═══════════╦═╝  ║      Power: 100% Discharging • 5h 30m left • 100% health • 40 cycles • profile: automatic
    ║   ╔╩═══════════╩╗   ║      Uptime: 2d 19h 54m
    ╚╗  ║  ◄►  ▲▼  ●  ║  ╔╝
     ╚═╗╚═════════════╝╔═╝       ══[ HARDWARE ERA & LIFECYCLE ]════════════════
       ╚═══════════════╝         Era: [♥♥♥♥♥♥♥♡♡♡] 47/72 MOS (65%) [PRIME]
        [ HARDWARE HUD ]         Timeline: CPU Launched Nov 2024 (2y 1m old) | Typical Lifecycle Nov 2030 (3y 11m left)
                                 Physical Wear: Battery BAT0 (100% design capacity, 40 cycles, Healthy)
                                 Buffs: + Multi-Core Titan (14C/14T)  + All-Flash NVMe/SSD

                                 ══[ CAPABILITIES: GAMING & LOCAL AI ]═════════
                                 Gaming: [█████████░] 1440p Ultra / 120+ FPS (85/100)
                                 Rig Specs: 14C/14T • 24 GiB RAM • All-Flash SSD
                                 AI Tier: Unified memory (16.8 GiB budget) [Metal Unified (Apple Silicon)]
                                 GPU LLM: Up to 14B (Q4_K_M) / 8B (Q8)
                                 Hybrid: N/A (shared memory)
                                 LLM Fit @ 8k ctx (weights + FP16 KV + 0.8G overhead)
                                 Mistral 7B    Q4_K_M: 4.4+1.0KV=6.2G [GPU]  |  Q8: 7.7+1.0KV=9.5G [GPU]
                                 Llama 3.1 8B  Q4_K_M: 4.9+1.0KV=6.7G [GPU]  |  Q8: 8.5+1.0KV=10.3G [GPU]
                                 Qwen 2.5 14B  Q4_K_M: 9.0+1.5KV=11.3G [GPU]  |  Q8: 15.7+1.5KV=18.0G [No Fit]
                                 Qwen 2.5 32B  Q4_K_M: 19.9+2.0KV=22.7G [No Fit]  |  Q8: 34.8+2.0KV=37.6G [No Fit]
                                 Llama 3.1 70B Q4_K_M: 42.5+2.5KV=45.8G [No Fit]  |  Q8: 75.0+2.5KV=78.3G [No Fit]
```

</details>

### A veteran laptop

This Dell XPS 13 is past the typical six-year laptop window. Its battery reports 44% design capacity. The age estimate and the wear reading are separate.

![Illustrative Omarchy laptop output with Veteran status and battery wear](docs/omarchy-demo.png)

The Linux desktop and MacBook Pro outputs come from native runs with usernames and hostnames removed. The Omarchy example uses sample hardware data rendered by the same CLI.

<details>
<summary>Omarchy example in plain text</summary>

```text
       ╔═══════════════╗         user@xps  [LVL 8 • Field Runner]
     ╔═╝  ▄▄▄▄▄▄▄▄▄▄▄  ╚═╗       ══════════════════════════════════════════════
    ╔╝   █  ▄▄   ▄▄  █   ╚╗      OS: Omarchy (x86_64)
    ║    █  ▀▀   ▀▀  █    ║      Rig: Dell Inc. XPS 13 9380 (Laptop)
    ║  ╔═╩═══════════╩═╗  ║      CPU: Intel(R) Core(TM) i7-8565U CPU @ 1.80GHz (4C/8T)
    ║  ║  ♥  LIFE  ♥   ║  ║      GPU: Intel Corporation WhiskeyLake-U GT2 [UHD Graphics 620] (integrated)
    ║  ║  ▄█▄ ▄█▄ ▄█▄  ║  ║      RAM: [███░░░░░░░] 5.2/15.3 GiB
    ║  ║   ▀   ▀   ▀   ║  ║      Storage: SSDPEKKF010T8 NVMe INTEL 1024GB (1024 GB)
    ║  ╚═╦═══════════╦═╝  ║      Power: 100% Full • 0.0W • 44% health • 90% cap • profile: quiet
    ║   ╔╩═══════════╩╗   ║      Uptime: 13h 9m
    ╚╗  ║  ◄►  ▲▼  ●  ║  ╔╝
     ╚═╗╚═════════════╝╔═╝       ══[ HARDWARE ERA & LIFECYCLE ]════════════════
       ╚═══════════════╝         Era: [★★★★★★★★★★] +2y 4m overtime [VETERAN]
        [ HARDWARE HUD ]         Timeline: CPU Launched Aug 2018 (8y 4m old) | Typical Lifecycle Aug 2024 (+2y 4m overtime)
                                 Physical Wear: Battery BAT0 (44% design capacity, Heavy wear)
                                 Buffs: + Silicon Veteran (+2y 4m overtime)  + All-Flash NVMe/SSD
                                 Debuffs: ! Battery Wear (44% Max HP)

                                 ══[ COMPONENT LIFECYCLE ]═════════════════════
                                 CPU / Platform: [░░░░░░░░░░]   0% | Typical Aug 2024 | +2y 4m overtime
                                 Storage: [░░░░░░░░░░]   0% | Typical Aug 2024 | +2y 4m overtime
                                 Battery (BAT0): [░░░░░░░░░░]   0% | Typical Dec 2026 | +< 1 month overtime

                                 ══[ CAPABILITIES: GAMING & LOCAL AI ]═════════
                                 Gaming: [███░░░░░░░] Indie / 2D / Retro (720p-1080p) (28/100)
                                 Rig Specs: 4C/8T • 15 GiB RAM • All-Flash SSD
                                 AI Tier: CPU-Only Inference [SYCL / Vulkan (Intel)]
                                 GPU LLM: N/A (no high-VRAM GPU)
                                 Hybrid: Up to 14B (CPU Q4)
                                 LLM Fit @ 8k ctx (weights + FP16 KV + 0.8G overhead)
                                 Mistral 7B    Q4_K_M: 4.4+1.0KV=6.2G [CPU]  |  Q8: 7.7+1.0KV=9.5G [CPU]
                                 Llama 3.1 8B  Q4_K_M: 4.9+1.0KV=6.7G [CPU]  |  Q8: 8.5+1.0KV=10.3G [CPU]
                                 Qwen 2.5 14B  Q4_K_M: 9.0+1.5KV=11.3G [CPU]  |  Q8: 15.7+1.5KV=18.0G [No Fit]
                                 Qwen 2.5 32B  Q4_K_M: 19.9+2.0KV=22.7G [No Fit]  |  Q8: 34.8+2.0KV=37.6G [No Fit]
                                 Llama 3.1 70B Q4_K_M: 42.5+2.5KV=45.8G [No Fit]  |  Q8: 75.0+2.5KV=78.3G [No Fit]
```

</details>

<details>
<summary>Classic layout (lifefetch --classic)</summary>

```text
        .-------------.          user@linux
       /  .--.   .--.  \         -----------
      |  |    \_/    |  |        OS: Pop!_OS 24.04 LTS (x86_64)
    .-+--+-----------+--+-.      Kernel: 7.2.15-76070215-generic
   |  |  _  _  _  _  _  |  |     Host: Alienware Aurora Ryzen Edition (Desktop)
   |  | | || || || || | |  |     BIOS: 2.8.0 (2024-03-27)
   |  | |_||_||_||_||_| |  |     CPU: AMD Ryzen 9 5950X 16-Core Processor (16C/32T)
   |  |   LIFE  FETCH   |  |     GPU: NVIDIA GeForce RTX 3090 (24 GiB)
   |  |  /\    /\    /\ |  |     Memory: 13.9 GiB / 30.2 GiB
   |  | /  \__/  \__/  \|  |     Storage: 2 drives (5024 GB total)
    '-+--+-----------+--+-'      Uptime: 8d 1h 26m
      |  |  o  o  o  |  |
       \  '--'   '--'  /         Hardware Lifecycle
        '-------------'          CPU Launched: Nov 2020 (6y 1m old)
       HARDWARE LIFECYCLE        Typical Lifecycle: Nov 2029
                                 Status: 2y 11m remaining (Mature)
                                 Era Progress: [██████░░░░░░░░░░░░] 32%
```

</details>

<details>
<summary>JSON output (lifefetch --json --caps)</summary>

```json
{
  "host": "user@linux",
  "os": "Pop!_OS 24.04 LTS",
  "chassis": "Desktop",
  "rpg_class": "Heavy Battlestation",
  "level": 6,
  "cpu": "AMD Ryzen 9 5950X 16-Core Processor",
  "gpus": [
    { "name": "NVIDIA GeForce RTX 3090", "vendor": "nvidia", "discrete": true, "vram_gb": 24.0, "unified_memory": false, "bus_id": "0000:0b:00.0" }
  ],
  "power_profile": null,
  "battery_health_pct": null,
  "platform_born": "2020-11-01",
  "platform_date_source": "AMD Ryzen database",
  "platform_date_confidence": "medium",
  "platform_age_months": 73,
  "system_eol": "2029-11-01",
  "remaining_months": 35,
  "overtime_months": 0,
  "remaining_pct": 32.4,
  "status": "Mature",
  "status_label": "Mature",
  "bottleneck": "Storage (+1m overtime)",
  "components": [
    { "name": "CPU / Platform", "born": "2020-11-01", "eol": "2029-11-01", "remaining_months": 35, "remaining_pct": 32.4, "note": "AMD Ryzen database (9y rated)" },
    { "name": "Storage", "born": "2020-11-01", "eol": "2026-11-01", "remaining_months": -1, "remaining_pct": 0.0, "note": "NVMe/SSD (6y rated)" }
  ],
  "capabilities": {
    "gaming_tier": "4K Ultra / Ray Tracing",
    "gaming_score": 95,
    "gaming_summary": "24 GiB VRAM • 16C/32T • 30 GiB RAM • All-Flash SSD",
    "ai_tier": "Enthusiast GPU (24 GiB VRAM)",
    "ai_backend": "CUDA (NVIDIA)",
    "vram_gb": 24.0,
    "vram_pooled_gb": 24.0,
    "vram_best_gb": 24.0,
    "gpu_count": 1,
    "unpooled_gpus": [],
    "context_length": 8192,
    "max_gpu_llm": "Up to 32B (Q4_K_M) / 14B (Q8)",
    "max_hybrid_llm": "Up to 70B (Q4 w/ CPU offload)",
    "recommended_models": "Mistral 7B • Llama 3.1 8B • Generic 8B dense • Qwen 2.5 14B • Generic 14B dense • Qwen3 30B-A3B • Generic 30B-A3B MoE • Qwen 2.5 32B • Generic 32B dense • Qwen3 32B • Llama 3.1 70B • Llama 3.3 70B • Generic 70B dense",
    "llm_models": [
      { "model": "Mistral 7B", "quant": "Q4_K_M", "weights_gb": 4.4, "kv_cache_gb": 1.00, "overhead_gb": 0.8, "total_gb": 6.2, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 127.6, "tok_s_max": 170.2, "speed_tier": "fast", "featured": false },
      { "model": "Mistral 7B", "quant": "Q8", "weights_gb": 7.7, "kv_cache_gb": 1.00, "overhead_gb": 0.8, "total_gb": 9.5, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 72.9, "tok_s_max": 97.2, "speed_tier": "fast", "featured": false },
      { "model": "Llama 3.1 8B", "quant": "Q4_K_M", "weights_gb": 4.9, "kv_cache_gb": 1.00, "overhead_gb": 0.8, "total_gb": 6.7, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 114.6, "tok_s_max": 152.8, "speed_tier": "fast", "featured": true },
      { "model": "Llama 3.1 8B", "quant": "Q8", "weights_gb": 8.5, "kv_cache_gb": 1.00, "overhead_gb": 0.8, "total_gb": 10.3, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 66.1, "tok_s_max": 88.1, "speed_tier": "fast", "featured": true },
      { "model": "Generic 8B dense", "quant": "Q4_K_M", "weights_gb": 4.9, "kv_cache_gb": 1.00, "overhead_gb": 0.8, "total_gb": 6.7, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 114.6, "tok_s_max": 152.8, "speed_tier": "fast", "featured": false },
      { "model": "Generic 8B dense", "quant": "Q8", "weights_gb": 8.5, "kv_cache_gb": 1.00, "overhead_gb": 0.8, "total_gb": 10.3, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 66.1, "tok_s_max": 88.1, "speed_tier": "fast", "featured": false },
      { "model": "Qwen 2.5 14B", "quant": "Q4_K_M", "weights_gb": 9.0, "kv_cache_gb": 1.50, "overhead_gb": 0.8, "total_gb": 11.3, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 62.4, "tok_s_max": 83.2, "speed_tier": "fast", "featured": true },
      { "model": "Qwen 2.5 14B", "quant": "Q8", "weights_gb": 15.7, "kv_cache_gb": 1.50, "overhead_gb": 0.8, "total_gb": 18.0, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 35.8, "tok_s_max": 47.7, "speed_tier": "fast", "featured": true },
      { "model": "Generic 14B dense", "quant": "Q4_K_M", "weights_gb": 9.0, "kv_cache_gb": 1.50, "overhead_gb": 0.8, "total_gb": 11.3, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 62.4, "tok_s_max": 83.2, "speed_tier": "fast", "featured": false },
      { "model": "Generic 14B dense", "quant": "Q8", "weights_gb": 15.7, "kv_cache_gb": 1.50, "overhead_gb": 0.8, "total_gb": 18.0, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 35.8, "tok_s_max": 47.7, "speed_tier": "fast", "featured": false },
      { "model": "Qwen3 30B-A3B", "quant": "Q4_K_M", "weights_gb": 18.6, "kv_cache_gb": 0.75, "overhead_gb": 0.8, "total_gb": 20.2, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 267.4, "tok_s_max": 356.6, "speed_tier": "fast", "featured": true },
      { "model": "Qwen3 30B-A3B", "quant": "Q8", "weights_gb": 32.0, "kv_cache_gb": 0.75, "overhead_gb": 0.8, "total_gb": 33.5, "verdict": "Hybrid", "gpus_used": 1, "tok_s_min": 37.7, "tok_s_max": 53.4, "speed_tier": "fast", "featured": true },
      { "model": "Generic 30B-A3B MoE", "quant": "Q4_K_M", "weights_gb": 18.6, "kv_cache_gb": 0.75, "overhead_gb": 0.8, "total_gb": 20.2, "verdict": "GPU", "gpus_used": 1, "tok_s_min": 267.4, "tok_s_max": 356.6, "speed_tier": "fast", "featured": false },
      { "model": "Generic 30B-A3B MoE", "quant": "Q8", "weights_gb": 32.0, "kv_cache_gb": 0.75, "overhead_gb": 0.8, "total_gb": 33.5, "verdict": "Hybrid", "gpus_used": 1, "tok_s_min": 37.7, "tok_s_max": 53.4, "speed_tier": "fast", "featured": false },
      { "model": "Qwen 2.5 32B", "quant": "Q4_K_M", "weights_gb": 19.9, "kv_cache_gb": 2.00, "overhead_gb": 0.8, "total_gb": 22.7, "verdict": "GPU (Tight)", "gpus_used": 1, "tok_s_min": 28.2, "tok_s_max": 37.6, "speed_tier": "fast", "featured": false },
      { "model": "Qwen 2.5 32B", "quant": "Q8", "weights_gb": 34.8, "kv_cache_gb": 2.00, "overhead_gb": 0.8, "total_gb": 37.6, "verdict": "Hybrid", "gpus_used": 1, "tok_s_min": 5.2, "tok_s_max": 7.5, "speed_tier": "usable", "featured": false },
      { "model": "Generic 32B dense", "quant": "Q4_K_M", "weights_gb": 19.9, "kv_cache_gb": 2.00, "overhead_gb": 0.8, "total_gb": 22.7, "verdict": "GPU (Tight)", "gpus_used": 1, "tok_s_min": 28.2, "tok_s_max": 37.6, "speed_tier": "fast", "featured": false },
      { "model": "Generic 32B dense", "quant": "Q8", "weights_gb": 34.8, "kv_cache_gb": 2.00, "overhead_gb": 0.8, "total_gb": 37.6, "verdict": "Hybrid", "gpus_used": 1, "tok_s_min": 5.2, "tok_s_max": 7.5, "speed_tier": "usable", "featured": false },
      { "model": "Qwen3 32B", "quant": "Q4_K_M", "weights_gb": 20.0, "kv_cache_gb": 2.00, "overhead_gb": 0.8, "total_gb": 22.8, "verdict": "GPU (Tight)", "gpus_used": 1, "tok_s_min": 28.1, "tok_s_max": 37.4, "speed_tier": "fast", "featured": true },
      { "model": "Qwen3 32B", "quant": "Q8", "weights_gb": 34.9, "kv_cache_gb": 2.00, "overhead_gb": 0.8, "total_gb": 37.7, "verdict": "Hybrid", "gpus_used": 1, "tok_s_min": 5.2, "tok_s_max": 7.5, "speed_tier": "usable", "featured": true },
      { "model": "Llama 3.1 70B", "quant": "Q4_K_M", "weights_gb": 42.5, "kv_cache_gb": 2.50, "overhead_gb": 0.8, "total_gb": 45.8, "verdict": "Hybrid", "gpus_used": 1, "tok_s_min": 3.2, "tok_s_max": 4.7, "speed_tier": "crawl", "featured": false },
      { "model": "Llama 3.1 70B", "quant": "Q8", "weights_gb": 75.0, "kv_cache_gb": 2.50, "overhead_gb": 0.8, "total_gb": 78.3, "verdict": "No Fit", "gpus_used": 1, "tok_s_min": null, "tok_s_max": null, "speed_tier": null, "featured": false },
      { "model": "Llama 3.3 70B", "quant": "Q4_K_M", "weights_gb": 42.5, "kv_cache_gb": 2.50, "overhead_gb": 0.8, "total_gb": 45.8, "verdict": "Hybrid", "gpus_used": 1, "tok_s_min": 3.2, "tok_s_max": 4.7, "speed_tier": "crawl", "featured": true },
      { "model": "Llama 3.3 70B", "quant": "Q8", "weights_gb": 75.0, "kv_cache_gb": 2.50, "overhead_gb": 0.8, "total_gb": 78.3, "verdict": "No Fit", "gpus_used": 1, "tok_s_min": null, "tok_s_max": null, "speed_tier": null, "featured": true },
      { "model": "Generic 70B dense", "quant": "Q4_K_M", "weights_gb": 42.5, "kv_cache_gb": 2.50, "overhead_gb": 0.8, "total_gb": 45.8, "verdict": "Hybrid", "gpus_used": 1, "tok_s_min": 3.2, "tok_s_max": 4.7, "speed_tier": "crawl", "featured": false },
      { "model": "Generic 70B dense", "quant": "Q8", "weights_gb": 75.0, "kv_cache_gb": 2.50, "overhead_gb": 0.8, "total_gb": 78.3, "verdict": "No Fit", "gpus_used": 1, "tok_s_min": null, "tok_s_max": null, "speed_tier": null, "featured": false }
    ]
  }
}
```

</details>

## Features

- **Zero-Dependency Native Binary**: Pure Rust `std` — compiles in ~3s with no external crates.
- **Cross-Platform Probing (Linux & macOS)**:
  - **Linux**: Reads DMI/SMBIOS (`sys_vendor`, `product_name`, `bios_date`), CPU (`/proc/cpuinfo`), Memory (`/proc/meminfo`), Storage (`/sys/block`), per-card GPU info (`lspci -D`, `nvidia-smi` per-card query, `/sys/class/drm/card*` sysfs VRAM; Intel Arc VRAM is best-effort), Battery (`/sys/class/power_supply`), and power profile without `sudo`.
  - **macOS**: Reads `sysctl`, `vm_stat`, `system_profiler`, `diskutil`, `pmset`, and `ioreg` (`AppleSmartBattery` health %, cycle count, time remaining).
- **Hardware Era & Physical Wear Engine**:
  - Matches CPU launch dates across AMD Ryzen/EPYC/Threadripper, Intel Core/Ultra, and Apple Silicon (`M1`–`M5`) with BIOS-date cross-checking.
  - Separates **silicon era / typical lifecycle** (`Prime`, `Mature`, `Late Cycle`, `Veteran` with `+overtime`) from **measurable physical wear** (such as laptop battery design capacity).
  - Surfaces RPG **Era**, **Class**, **Level**, **Buffs** (including `Silicon Veteran`), and real **Debuffs** — or pass `--roast` for the cheeky `HARDWARE EOL / EXPIRED` mode.
- **Omarchy-Inspired Power & Battery Telemetry**: Live wattage draw, battery health %, cycle count, firmware charge cap, and active power profile.
- **Gaming & Local AI/LLM Capabilities (`--caps`, `--context`)**: Scores gaming resolution/FPS tier and computes per-model fit verdicts (`GPU`, `GPU (Tight)`, `Hybrid`, `CPU`, `No Fit`) across `Q4_K_M` and `Q8` using model weights + FP16 GQA KV-cache at your chosen `--context` length (`8k`, `32k`, etc.).
  - **Bandwidth-based token estimates**: Estimates decode speed as a range (`tok_s_min`/`tok_s_max` plus `crawl`/`usable`/`fast` tier) from nominal GPU/SoC memory bandwidth or a conservative system-RAM fallback, scaled by backend efficiency. Hybrid offload blends VRAM and RAM bandwidth with a PCIe penalty. These are bandwidth-based estimates, not measured benchmarks.
  - **Compact HUD & full catalog**: The default `-C` HUD shows five featured tiers (Llama 3.1 8B, Qwen 2.5 14B, Qwen3 30B-A3B, Qwen3 32B, Llama 3.3 70B) with a footer hint; add `--all-models` or `-v` to show all 13 catalog entries. `--json` always includes the full catalog.
  - **MoE & updatable catalog**: Dense and Mixture-of-Experts models come from a versioned embedded `models.json`. MoE memory fit uses total weights while speed uses active weights, with an extra conservative penalty for MoE experts spilled to CPU in hybrid offload. Override with `--models <PATH>`, load `~/.config/lifefetch/models.json` when present, or opt in to `--update-models`.
  - **Multi-GPU**: Gaming scores each GPU independently and uses the highest score. Model rules take precedence for the RTX 3060 and 3070. Local AI pools VRAM only across discrete GPUs of the **same vendor** (CUDA across NVIDIA, ROCm/Vulkan across AMD; one llama.cpp/vLLM build typically targets one backend, so mixed-vendor rigs use the largest same-vendor pool and report other discrete cards as not pooled). iGPUs and AMD APU carve-outs are not counted as VRAM. Splitting across `k` cards adds `~0.5 GiB` of runtime/compute overhead per extra GPU (`0.8 + 0.5 * (k - 1)` GiB); verdict thresholds remain `GPU` ≤ 90% of pooled VRAM, `GPU (Tight)` ≤ 100%, `Hybrid` ≤ VRAM + 85% RAM on discrete GPUs only. These are fit estimates only—real layer splits are uneven and throughput depends on PCIe/NVLink bandwidth. Intel Arc VRAM detection is best-effort.

---

## CLI Options

| Flag | Description |
| :--- | :--- |
| *(default)* | Gaming HUD with hardware era, buffs, debuffs and lifecycle timeline |
| `-v`, `--verbose` | Show per-component lifecycle estimates; with `-C`, show the full model catalog |
| `-C`, `--caps` | Show Gaming & Local AI/LLM hardware capabilities |
| `--all-models` | Show all model tiers in the HUD (default shows 5 featured tiers; `--json` always has all) |
| `-x`, `--context <TOKENS>` | Context length for per-model LLM fit (`8k`, `32k`, `16384`) [default: `8k`]. Enables `--caps`. |
| `--unified-memory-pct <N>` | Apple Silicon AI memory budget, 1–100% (default 70%). Enables `--caps`. |
| `--models <PATH>` | Load a custom models.json catalog |
| `--update-models` | Fetch and save the latest models.json catalog (network access) |
| `-c`, `--classic` | Use classic neofetch-style layout |
| `--roast` | Use cheeky `HARDWARE EOL / EXPIRED` roast wording |
| `-j`, `--json` | Output full report as JSON |
| `-n`, `--no-color` | Disable ANSI colors |
| `-h`, `--help` | Print help information |
| `-V`, `--version` | Print version information |

---

## How estimates work

`lifefetch` produces a **heuristic estimate** of useful hardware life—not a manufacturer warranty date or a SMART failure prediction.

- **Platform Birth Date**: Matches your CPU model string against a built-in generation launch-date table (AMD Ryzen/EPYC/Threadripper, Intel Core/Ultra, Apple M1–M5) and cross-checks it against your SMBIOS/DMI `bios_date` (taking the earlier date so BIOS updates don't make older hardware look brand new).
- **Date confidence** — CPU family dates have medium confidence because model launches and purchase dates differ. A BIOS date or an assumed age of two years has low confidence. The HUD flags these fallbacks. JSON includes `platform_date_source` and `platform_date_confidence`.
- **Chassis detection** — Linux checks the SMBIOS enclosure type and falls back to battery presence. macOS checks the model and battery. Ambiguous machines show `Unknown` and use the generic nine-year baseline.
- **Rated Lifespan Baselines**: Applies typical useful-life baselines by chassis type — **9 years** (Desktop), **6 years** (Laptop), **9 years** (Server), **5 years** (VM). Machines running past their typical lifecycle window are celebrated as **Veteran** (`+overtime`), not marked broken.
- **Storage**: Rated at **6 years** (NVMe/SSD) or **5 years** (HDD), anchored to platform birth because rootless probing does not invoke `smartctl` for drive power-on hours.
- **Battery** *(laptops)*: Uses live `sysfs` / `ioreg` capacity (`full / design`), treating **70% design capacity** as battery EOL. When capacity counters are missing or invalid, lifefetch shows `health unknown` and skips the battery lifespan estimate. Charge and cycle readings remain visible when available. JSON reports `battery_health_pct` as `null` when health is unavailable.
- **Gaming & Local AI (`--caps`)**: Detects each GPU separately via `lspci -D`, `nvidia-smi`, and `/sys/class/drm/card*` (or `system_profiler` / 70% of unified RAM by default on Apple Silicon). Gaming scores are rough tiers, not FPS benchmarks. Local AI pools VRAM within the largest same-vendor discrete GPU pool (+0.5 GiB overhead per extra card), estimates `Q4_K_M` / `Q8` fit, and reports bandwidth-based token/s ranges—not measured benchmarks. Intel Arc VRAM probing is best-effort.

> **Missing hardware, wrong CPU launch date, or running a multi-GPU rig?** Multi-GPU detection and VRAM pooling (2×/4×/8× NVIDIA, multi-AMD, mixed-vendor, Intel Arc) are new in `v0.2.3` and need real-world feedback—please [open an issue](https://github.com/bhanuprassad/lifefetch/issues/new) with your `lifefetch --caps --json` output after removing the `host` field.

---

## Installation

**Homebrew (macOS & Linuxbrew):**
```bash
brew install --build-from-source https://raw.githubusercontent.com/bhanuprassad/lifefetch/main/Formula/lifefetch.rb
```

**Prebuilt Linux `x86_64` Binary (`v0.2.6`):**
```bash
mkdir -p ~/.local/bin && curl -fsSL https://github.com/bhanuprassad/lifefetch/releases/download/v0.2.6/lifefetch-v0.2.6-x86_64-unknown-linux-gnu.tar.gz | tar -xz -C ~/.local/bin
```

**Arch Linux / Omarchy (`lifefetch-bin` — prebuilt `x86_64`, no Rust toolchain required):**
```bash
mkdir -p /tmp/lifefetch-bin && cd /tmp/lifefetch-bin && curl -fsSL https://raw.githubusercontent.com/bhanuprassad/lifefetch/main/packaging/aur-bin/PKGBUILD -o PKGBUILD && makepkg -si
```

**Arch Linux / Omarchy (`lifefetch` — build from source):**
```bash
mkdir -p /tmp/lifefetch-aur && cd /tmp/lifefetch-aur && curl -fsSL https://raw.githubusercontent.com/bhanuprassad/lifefetch/main/packaging/aur/PKGBUILD -o PKGBUILD && makepkg -si
```
*(If `makepkg -si` hits mirror 404s while fetching `cargo`/`rust`, sync your system packages first with `omarchy update` on Omarchy or `sudo pacman -Syu` on Arch.)*

**Debian / Ubuntu (`.deb`, `x86_64` and `arm64`):**
```bash
# Set VER to the latest release that lists .deb/.rpm files under Assets
VER=0.2.6
curl -fsSLO https://github.com/bhanuprassad/lifefetch/releases/download/v${VER}/lifefetch_${VER}-1_amd64.deb   # arm64: ..._arm64.deb
sudo apt install ./lifefetch_${VER}-1_amd64.deb
```

**Fedora / RHEL / openSUSE (`.rpm`, `x86_64` and `aarch64`):**
```bash
VER=0.2.6
sudo dnf install https://github.com/bhanuprassad/lifefetch/releases/download/v${VER}/lifefetch-${VER}-1.x86_64.rpm   # aarch64: ...-1.aarch64.rpm
```
Each release also lists `SHA256SUMS-x86_64.txt` and `SHA256SUMS-aarch64.txt`; verify with `sha256sum -c`.

**Fedora COPR** *(coming soon — available once the COPR project is published; see [packaging/COPR.md](packaging/COPR.md))*:
```bash
sudo dnf copr enable bhanuprassad/lifefetch
sudo dnf install lifefetch
```

### Build from Source (Linux & macOS)

```bash
git clone https://github.com/bhanuprassad/lifefetch.git
cd lifefetch
cargo build --release
./target/release/lifefetch --caps
```

Or install onto your `PATH` with Cargo:

```bash
cargo install --path .
```
