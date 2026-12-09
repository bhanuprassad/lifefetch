# lifefetch

A fast, zero-dependency, gaming-HUD & neofetch-style CLI binary written in Rust that inspects your system's hardware (Linux & macOS), estimates its End-of-Life (EOL), calculates remaining hardware lifespan, and evaluates **Gaming** & **Local AI/LLM** capabilities.

---

## Demo

### macOS Gaming HUD + Capabilities (`lifefetch -C`)

Captured on an Apple M4 Pro Mac with the username and hostname redacted.

![Lifefetch on macOS showing the color gaming HUD, hardware lifecycle, and local AI capabilities](docs/macos-demo.png)

<details>
<summary>Text output</summary>

```text
       ╔═══════════════╗         user@mac  [LVL 2 • Field Runner]
     ╔═╝  ▄▄▄▄▄▄▄▄▄▄▄  ╚═╗       ══════════════════════════════════════════════
    ╔╝   █  ▄▄   ▄▄  █   ╚╗      OS: macOS 26.7.3 (aarch64)
    ║    █  ▀▀   ▀▀  █    ║      Rig: Apple Mac16,8 (Laptop)
    ║  ╔═╩═══════════╩═╗  ║      CPU: Apple M4 Pro (14C/14T)
    ║  ║  ♥  LIFE  ♥   ║  ║      GPU: Apple M4 Pro
    ║  ║  ▄█▄ ▄█▄ ▄█▄  ║  ║      RAM: [██████░░░░] 15.4/24.0 GiB
    ║  ║   ▀   ▀   ▀   ║  ║      Storage: APPLE SSD AP1024Z (1000 GB)
    ║  ╚═╦═══════════╦═╝  ║      Power: 83% Discharging • 2h 21m left • 2% health • 40 cycles • profile: automatic
    ║   ╔╩═══════════╩╗   ║      Uptime: 4h 19m
    ╚╗  ║  ◄►  ▲▼  ●  ║  ╔╝
     ╚═╗╚═════════════╝╔═╝       ══[ HARDWARE HP & EOL ]═══════════════════════
       ╚═══════════════╝         HP: [♥♥♥♥♥♥♡♡♡♡] 41/72 MOS (57%) [HEALTHY]
        [ HARDWARE HUD ]         Timeline: Born May 2024 (2y 7m old) → EOL May 2030 (3y 5m left)
                                 Limiter: Battery (BAT0) (expired < 1 month ago)
                                 Buffs: + Multi-Core Titan (14C/14T)  + All-Flash NVMe/SSD
                                 Debuffs: ! Battery Wear (2% Max HP)  ! Battery (BAT0) Past Rated EOL

                                 ══[ CAPABILITIES: GAMING & LOCAL AI ]═════════
                                 Gaming: [█████████░] 1440p Ultra / 120+ FPS (85/100)
                                 Rig Specs: 17 GiB VRAM • 14C/14T • 24 GiB RAM • All-Flash SSD
                                 AI Tier: Mid-Range AI (17 GiB VRAM) [Metal Unified (Apple Silicon)]
                                 GPU LLM: Up to 14B (Q4_K_M)
                                 Hybrid: Up to 32B (Q4 w/ CPU offload)
                                 Models: Qwen 2.5 14B • Llama 3.1 8B • Gemma 2 9B • SDXL
```

</details>

### Linux Gaming HUD + Component HP + Capabilities (`lifefetch --verbose --caps`)

![Lifefetch on Linux showing the color gaming HUD, component HP, and gaming/AI capabilities](assets/demo.png)

<details>
<summary>Text output</summary>

```text
       ╔═══════════════╗         bhanu@bheem  [LVL 6 • Heavy Battlestation]
     ╔═╝  ▄▄▄▄▄▄▄▄▄▄▄  ╚═╗       ══════════════════════════════════════════════
    ╔╝   █  ▄▄   ▄▄  █   ╚╗      OS: Pop!_OS 24.04 LTS (x86_64)
    ║    █  ▀▀   ▀▀  █    ║      Rig: Alienware Aurora Ryzen Edition (Desktop)
    ║  ╔═╩═══════════╩═╗  ║      CPU: AMD Ryzen 9 5950X 16-Core Processor (16C/32T)
    ║  ║  ♥  LIFE  ♥   ║  ║      GPU: NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)
    ║  ║  ▄█▄ ▄█▄ ▄█▄  ║  ║      RAM: [████░░░░░░] 13.2/30.2 GiB
    ║  ║   ▀   ▀   ▀   ║  ║      Storage: 2 drives (5024 GB total)
    ║  ╚═╦═══════════╦═╝  ║      Uptime: 5d 4h 53m
    ║   ╔╩═══════════╩╗   ║
    ╚╗  ║  ◄►  ▲▼  ●  ║  ╔╝      ══[ HARDWARE HP & EOL ]═══════════════════════
     ╚═╗╚═════════════╝╔═╝       HP: [♥♡♡♡♡♡♡♡♡♡] 11/84 MOS (13%) [CRITICAL]
       ╚═══════════════╝         Timeline: Born Nov 2020 (6y 1m old) → EOL Nov 2027 (11m left)
        [ HARDWARE HUD ]         Limiter: Storage (expired 1m ago)
                                 Buffs: + Multi-Core Titan (16C/32T)  + High-RAM (30 GiB)  + All-Flash NVMe/SSD  + Fresh Firmware
                                 Debuffs: ! Storage Past Rated EOL  ! Low Platform HP (<1y)

                                 ══[ COMPONENT HP ]════════════════════════════
                                 CPU / Platform: [█░░░░░░░░░]  13% | EOL Nov 2027 | 11m left
                                 Storage: [░░░░░░░░░░]   0% | EOL Nov 2026 | expired 1m ago

                                 ══[ CAPABILITIES: GAMING & LOCAL AI ]═════════
                                 Gaming: [██████████] 4K Ultra / Ray Tracing (95/100)
                                 Rig Specs: 24 GiB VRAM • 16C/32T • 30 GiB RAM • All-Flash SSD
                                 AI Tier: Enthusiast GPU (24 GiB VRAM) [CUDA (NVIDIA)]
                                 GPU LLM: Up to 32B (Q4_K_M) / 14B (Q8)
                                 Hybrid: Up to 70B (Q4 w/ CPU offload)
                                 Models: Qwen 2.5 32B • DeepSeek-R1 32B • Llama 3.1 8B • SDXL / Flux
```

</details>

### Classic Neofetch Mode (`lifefetch --classic`)

```text
        .-------------.          bhanu@bheem
       /  .--.   .--.  \         -----------
      |  |    \_/    |  |        OS: Pop!_OS 24.04 LTS (x86_64)
    .-+--+-----------+--+-.      Kernel: 7.2.15-76070215-generic
   |  |  _  _  _  _  _  |  |     Host: Alienware Aurora Ryzen Edition (Desktop)
   |  | | || || || || | |  |     BIOS: 2.8.0 (2024-03-27)
   |  | |_||_||_||_||_| |  |     CPU: AMD Ryzen 9 5950X 16-Core Processor (16C/32T)
   |  |   LIFE  FETCH   |  |     GPU: NVIDIA Corporation GA102 [GeForce RTX 3090] (rev a1)
   |  |  /\    /\    /\ |  |     Memory: 13.2 GiB / 30.2 GiB
   |  | /  \__/  \__/  \|  |     Storage: 2 drives (5024 GB total)
    '-+--+-----------+--+-'      Uptime: 5d 5h 5m
      |  |  o  o  o  |  |
       \  '--'   '--'  /         Hardware Lifecycle
        '-------------'          Est. Born: Nov 2020 (6y 1m old)
          HARDWARE EOL           System EOL: Nov 2027
                                 Remaining: 11m remaining (Near EOL)
                                 Life Left: [██░░░░░░░░░░░░░░░░] 13%
                                 Bottleneck: Storage (expired 1m ago)
```

### JSON Output (`lifefetch --json --caps`)

```json
{
  "host": "bhanu@bheem",
  "os": "Pop!_OS 24.04 LTS",
  "chassis": "Desktop",
  "rpg_class": "Heavy Battlestation",
  "level": 6,
  "cpu": "AMD Ryzen 9 5950X 16-Core Processor",
  "power_profile": null,
  "platform_born": "2020-11-01",
  "platform_age_months": 73,
  "system_eol": "2027-11-01",
  "remaining_months": 11,
  "remaining_pct": 13.1,
  "status": "Near EOL",
  "bottleneck": "Storage (expired 1m ago)",
  "components": [
    { "name": "CPU / Platform", "born": "2020-11-01", "eol": "2027-11-01", "remaining_months": 11, "remaining_pct": 13.1, "note": "AMD Ryzen database (7y rated)" },
    { "name": "Storage", "born": "2020-11-01", "eol": "2026-11-01", "remaining_months": -1, "remaining_pct": 0.0, "note": "NVMe/SSD (6y rated)" }
  ],
  "capabilities": {
    "gaming_tier": "4K Ultra / Ray Tracing",
    "gaming_score": 95,
    "gaming_summary": "24 GiB VRAM • 16C/32T • 30 GiB RAM • All-Flash SSD",
    "ai_tier": "Enthusiast GPU (24 GiB VRAM)",
    "ai_backend": "CUDA (NVIDIA)",
    "vram_gb": 24.0,
    "max_gpu_llm": "Up to 32B (Q4_K_M) / 14B (Q8)",
    "max_hybrid_llm": "Up to 70B (Q4 w/ CPU offload)",
    "recommended_models": "Qwen 2.5 32B • DeepSeek-R1 32B • Llama 3.1 8B • SDXL / Flux"
  }
}
```

---

## Features

- **Zero-Dependency Native Binary**: Pure Rust `std` — compiles in ~3s with no external crates.
- **Cross-Platform Probing (Linux & macOS)**:
  - **Linux**: Reads DMI/SMBIOS (`sys_vendor`, `product_name`, `bios_date`), CPU (`/proc/cpuinfo`), Memory (`/proc/meminfo`), Storage (`/sys/block`), GPU (`lspci` / `/sys/class/drm` + `nvidia-smi` VRAM), Battery (`/sys/class/power_supply`), and power profile without `sudo`.
  - **macOS**: Reads `sysctl`, `vm_stat`, `system_profiler`, `diskutil`, `pmset`, and `ioreg` (`AppleSmartBattery` health %, cycle count, time remaining).
- **Hardware Lifecycle & EOL Engine**:
  - Matches CPU launch dates across AMD Ryzen/EPYC/Threadripper, Intel Core/Ultra, and Apple Silicon (`M1`–`M5`) with BIOS-date cross-checking.
  - Surfaces RPG **HP**, **Class**, **Level**, **Buffs**, **Debuffs**, and earliest **Limiter/Bottleneck**.
- **Omarchy-Inspired Power & Battery Telemetry**: Live wattage draw, battery health %, cycle count, firmware charge cap, and active power profile.
- **Gaming & Local AI/LLM Capabilities (`--caps`)**: Scores gaming resolution/FPS tier and recommends max quantized (`Q4_K_M` / `Q8`) local LLM sizes for GPU and CPU-offload hybrid inference.

---

## CLI Options

| Flag | Description |
| :--- | :--- |
| *(default)* | Gaming HUD with RPG HP, Buffs/Debuffs, and EOL timeline |
| `-v`, `--verbose` | Show per-component HP & EOL breakdown |
| `-C`, `--caps` | Show Gaming & Local AI/LLM hardware capabilities |
| `-c`, `--classic` | Use classic neofetch-style layout |
| `-j`, `--json` | Output full report as JSON |
| `-n`, `--no-color` | Disable ANSI colors |
| `-h`, `--help` | Print help information |
| `-V`, `--version` | Print version information |

---

## Installation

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

### Homebrew (macOS & Linuxbrew)

```bash
brew install --build-from-source ./Formula/lifefetch.rb
```
