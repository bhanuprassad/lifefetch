# lifefetch

A fast, zero-dependency, gaming-HUD & neofetch-style CLI binary written in Rust that inspects your system's hardware (Linux & macOS), tracks silicon era & measurable physical wear, celebrates veteran machines, and evaluates **Gaming** & **Local AI/LLM** capabilities.

![Lifefetch Gaming HUD & Capabilities Demo on Desktop GPU](assets/demo.png)

---

## One-Line Install

**Cargo (Linux & macOS):**
```bash
cargo install --git https://github.com/bhanuprassad/lifefetch
```

**Homebrew (macOS & Linuxbrew):**
```bash
brew install --build-from-source https://raw.githubusercontent.com/bhanuprassad/lifefetch/main/Formula/lifefetch.rb
```

**Prebuilt Linux `x86_64` Binary (`v0.2.3`):**
```bash
mkdir -p ~/.local/bin && curl -fsSL https://github.com/bhanuprassad/lifefetch/releases/download/v0.2.3/lifefetch-v0.2.3-x86_64-unknown-linux-gnu.tar.gz | tar -xz -C ~/.local/bin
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
VER=0.2.3
curl -fsSLO https://github.com/bhanuprassad/lifefetch/releases/download/v${VER}/lifefetch_${VER}-1_amd64.deb   # arm64: ..._arm64.deb
sudo apt install ./lifefetch_${VER}-1_amd64.deb
```

**Fedora / RHEL / openSUSE (`.rpm`, `x86_64` and `aarch64`):**
```bash
VER=0.2.3
sudo dnf install https://github.com/bhanuprassad/lifefetch/releases/download/v${VER}/lifefetch-${VER}-1.x86_64.rpm   # aarch64: ...-1.aarch64.rpm
```
Each release also lists `SHA256SUMS-x86_64.txt` and `SHA256SUMS-aarch64.txt`; verify with `sha256sum -c`.

**Fedora COPR** *(coming soon — available once the COPR project is published; see [packaging/COPR.md](packaging/COPR.md))*:
```bash
sudo dnf copr enable bhanuprassad/lifefetch
sudo dnf install lifefetch
```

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

### Omarchy Linux Gaming HUD + Component HP + Capabilities (`lifefetch --verbose --caps`)

Captured in Alacritty on a Dell XPS 13 9380 running Omarchy Linux (Hyprland, `x86_64`) with battery telemetry, firmware charge-cap & power-profile detection, and per-model LLM KV-cache fit verdicts.

![Lifefetch running in Alacritty on Omarchy Linux (Hyprland) showing the gaming HUD, battery telemetry, component HP, and per-model LLM fit verdicts](docs/omarchy-demo.png)

<details>
<summary>Text output</summary>

```text
       ╔═══════════════╗         bhanu@yash  [LVL 8 • Field Runner]
     ╔═╝  ▄▄▄▄▄▄▄▄▄▄▄  ╚═╗       ══════════════════════════════════════════════
    ╔╝   █  ▄▄   ▄▄  █   ╚╗      OS: Omarchy (x86_64)
    ║    █  ▀▀   ▀▀  █    ║      Rig: Dell Inc. XPS 13 9380 (Laptop)
    ║  ╔═╩═══════════╩═╗  ║      CPU: Intel(R) Core(TM) i7-8565U CPU @ 1.80GHz (4C/8T)
    ║  ║  ♥  LIFE  ♥   ║  ║      GPU: Intel Corporation WhiskeyLake-U GT2 [UHD Graphics 620]
    ║  ║  ▄█▄ ▄█▄ ▄█▄  ║  ║      RAM: [███░░░░░░░] 5.2/15.3 GiB
    ║  ║   ▀   ▀   ▀   ║  ║      Storage: SSDPEKKF010T8 NVMe INTEL 1024GB (1024 GB)
    ║  ╚═╦═══════════╦═╝  ║      Power: 100% Full • 0.0W • 44% health • 90% cap • profile: quiet
    ║   ╔╩═══════════╩╗   ║      Uptime: 13h 9m
    ╚╗  ║  ◄►  ▲▼  ●  ║  ╔╝
     ╚═╗╚═════════════╝╔═╝       ══[ HARDWARE HP & EOL ]═══════════════════════
       ╚═══════════════╝         HP: [♡♡♡♡♡♡♡♡♡♡] 0/72 MOS (0%) [EXPIRED]
        [ HARDWARE HUD ]         Timeline: Born Aug 2018 (8y 4m old) → EOL Aug 2024 (expired 2y 4m ago)
                                 Limiter: CPU / Platform (expired 2y 4m ago)
                                 Buffs: + All-Flash NVMe/SSD
                                 Debuffs: ! Battery Wear (44% Max HP)  ! CPU / Platform Past Rated EOL  ! Storage Past Rated EOL  ! Battery (BAT0) Past Rated EOL

                                 ══[ COMPONENT HP ]════════════════════════════
                                 CPU / Platform: [░░░░░░░░░░]   0% | EOL Aug 2024 | expired 2y 4m ago
                                 Storage: [░░░░░░░░░░]   0% | EOL Aug 2024 | expired 2y 4m ago
                                 Battery (BAT0): [░░░░░░░░░░]   0% | EOL Dec 2026 | expired < 1 month ago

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
    ║  ║  ♥  LIFE  ♥   ║  ║      GPU: NVIDIA GeForce RTX 3090 (24 GiB)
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
   |  |   LIFE  FETCH   |  |     GPU: NVIDIA GeForce RTX 3090 (24 GiB)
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
  "gpus": [
    { "name": "NVIDIA GeForce RTX 3090", "vendor": "nvidia", "discrete": true, "vram_gb": 24.0, "unified_memory": false, "bus_id": "0000:01:00.0" }
  ],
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
    "vram_pooled_gb": 24.0,
    "vram_best_gb": 24.0,
    "gpu_count": 1,
    "unpooled_gpus": [],
    "context_length": 8192,
    "max_gpu_llm": "Up to 32B (Q4_K_M) / 14B (Q8)",
    "max_hybrid_llm": "Up to 70B (Q4 w/ CPU offload)",
    "recommended_models": "Mistral 7B • Llama 3.1 8B • Qwen 2.5 14B • Qwen 2.5 32B • Llama 3.1 70B"
  }
}
```

---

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
  - **Multi-GPU**: Gaming tier uses the best single GPU's VRAM (since games do not pool VRAM across cards). Local AI pools VRAM only across discrete GPUs of the **same vendor** (CUDA across NVIDIA, ROCm/Vulkan across AMD; one llama.cpp/vLLM build typically targets one backend, so mixed-vendor rigs use the largest same-vendor pool and report other discrete cards as not pooled). iGPUs and AMD APU carve-outs are not counted as VRAM. Splitting across `k` cards adds `~0.5 GiB` of runtime/compute overhead per extra GPU (`0.8 + 0.5 * (k - 1)` GiB); verdict thresholds remain `GPU` ≤ 90% of pooled VRAM, `GPU (Tight)` ≤ 100%, `Hybrid` ≤ VRAM + 85% RAM. These are fit estimates only—real layer splits are uneven and throughput depends on PCIe/NVLink bandwidth. Intel Arc VRAM detection is best-effort.

---

## CLI Options

| Flag | Description |
| :--- | :--- |
| *(default)* | Gaming HUD with RPG HP, Buffs/Debuffs, and EOL timeline |
| `-v`, `--verbose` | Show per-component HP & EOL breakdown |
| `-C`, `--caps` | Show Gaming & Local AI/LLM hardware capabilities |
| `-x`, `--context <TOKENS>` | Context length for per-model LLM fit (`8k`, `32k`, `16384`) [default: `8k`] |
| `-c`, `--classic` | Use classic neofetch-style layout |
| `--roast` | Use cheeky `HARDWARE EOL / EXPIRED` roast wording |
| `-j`, `--json` | Output full report as JSON |
| `-n`, `--no-color` | Disable ANSI colors |
| `-h`, `--help` | Print help information |
| `-V`, `--version` | Print version information |

---

## How the EOL Estimate Works

`lifefetch` produces a **heuristic estimate** of useful hardware life—not a manufacturer warranty date or a SMART failure prediction.

- **Platform Birth Date**: Matches your CPU model string against a built-in generation launch-date table (AMD Ryzen/EPYC/Threadripper, Intel Core/Ultra, Apple M1–M5) and cross-checks it against your SMBIOS/DMI `bios_date` (taking the earlier date so BIOS updates don't make older hardware look brand new).
- **Rated Lifespan Baselines**: Applies typical useful-life baselines by chassis type — **9 years** (Desktop), **6 years** (Laptop), **9 years** (Server), **5 years** (VM). Machines running past their typical lifecycle window are celebrated as **Veteran** (`+overtime`), not marked broken.
- **Storage**: Rated at **6 years** (NVMe/SSD) or **5 years** (HDD), anchored to platform birth because rootless probing does not invoke `smartctl` for drive power-on hours.
- **Battery** *(laptops)*: Uses live `sysfs` / `ioreg` capacity (`full / design`), treating **70% design capacity** as battery EOL.
- **Gaming & Local AI (`--caps`)**: Detects each GPU separately via `lspci -D`, `nvidia-smi`, and `/sys/class/drm/card*` (or `system_profiler` / ~70% of unified RAM on Apple Silicon). Gaming scores use the single strongest GPU; Local AI pools VRAM within the largest same-vendor discrete GPU pool (+0.5 GiB overhead per extra card) and estimates `Q4_K_M` / `Q8` fit—not token/s speed. Intel Arc VRAM probing is best-effort.

> **Missing hardware, wrong CPU launch date, or running a multi-GPU rig?** Multi-GPU detection and VRAM pooling (2×/4×/8× NVIDIA, multi-AMD, mixed-vendor, Intel Arc) are new in `v0.2.3` and need real-world feedback—please [open an issue](https://github.com/bhanuprassad/lifefetch/issues/new) with your `lifefetch --caps --json` output!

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
