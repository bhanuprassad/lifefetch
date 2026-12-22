mod capabilities;
mod date;
mod display;
mod gpu;
mod lifecycle;
mod probe;

use std::env;
use std::path::PathBuf;
use std::process;

use capabilities::{
    evaluate_capabilities_with_catalog, load_catalog, update_models_catalog,
};
use date::SimpleDate;
use display::{render_classic_with_options, render_gaming_with_options, render_json};
use lifecycle::evaluate_lifecycle;
use probe::probe_system;

fn print_help() {
    println!(
        "lifefetch {} - Gaming-HUD & neofetch-style hardware lifecycle estimator\n\n\
         USAGE:\n    lifefetch [OPTIONS]\n\n\
         OPTIONS:\n    \
             -v, --verbose             Show per-component lifecycle estimates\n    \
             -C, --caps                Show gaming & local AI/LLM hardware capabilities\n    \
             --all-models              Show every model tier in the HUD (default shows featured tiers)\n    \
             -x, --context <TOKENS>    Context length for LLM fit estimates (e.g. 8k, 32k, 16384) [default: 8k]. Enables --caps\n    \
             --unified-memory-pct <N>  Apple Silicon AI memory budget (1-100, default 70). Enables --caps\n    \
             --models <PATH>           Load a custom models.json catalog\n    \
             --update-models           Fetch the latest models.json catalog from GitHub (network access)\n    \
             -c, --classic             Use classic neofetch layout instead of gaming HUD\n    \
             --roast                   Use cheeky EOL/EXPIRED roast wording\n    \
             -j, --json                Output lifecycle report as JSON\n    \
             -n, --no-color            Disable ANSI colors\n    \
             -h, --help                Print help information\n    \
             -V, --version             Print version information",
        env!("CARGO_PKG_VERSION")
    );
}

fn parse_context_len(raw: &str) -> Result<u32, String> {
    let s = raw.trim().to_lowercase();
    let val = if let Some(num) = s.strip_suffix('k') {
        let base: u32 = num
            .parse()
            .map_err(|_| format!("Invalid context length '{}'", raw))?;
        base.saturating_mul(1024)
    } else {
        s.parse::<u32>()
            .map_err(|_| format!("Invalid context length '{}'", raw))?
    };
    if !(512..=1_048_576).contains(&val) {
        return Err(format!(
            "Context length '{}' out of range (expected 512..=1048576)",
            raw
        ));
    }
    Ok(val)
}

fn parse_memory_pct(raw: &str) -> Result<u8, &'static str> {
    raw.parse::<u8>()
        .ok()
        .filter(|p| (1..=100).contains(p))
        .ok_or("--unified-memory-pct requires an integer from 1 to 100")
}

fn main() {
    let mut json = false;
    let mut no_color = false;
    let mut verbose = false;
    let mut classic = false;
    let mut roast = false;
    let mut caps_flag = false;
    let mut all_models = false;
    let mut context_len: u32 = 8192;
    let mut memory_pct = None;
    let mut models_path: Option<PathBuf> = None;
    let mut update_models = false;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-j" | "--json" => json = true,
            "-n" | "--no-color" => no_color = true,
            "-v" | "--verbose" => verbose = true,
            "-c" | "--classic" => classic = true,
            "--roast" => roast = true,
            "-C" | "--caps" | "--capabilities" => caps_flag = true,
            "--all-models" => all_models = true,
            "--update-models" => update_models = true,
            "--models" => {
                let Some(val) = args.next() else {
                    eprintln!("Missing value for {}\nRun 'lifefetch --help' for usage.", arg);
                    process::exit(2);
                };
                models_path = Some(PathBuf::from(val));
            }
            s if s.starts_with("--models=") => {
                models_path = Some(PathBuf::from(&s["--models=".len()..]));
            }
            s if s == "--unified-memory-pct" || s.starts_with("--unified-memory-pct=") => {
                let val = s.split_once('=').map(|(_, v)| v.to_string()).or_else(|| args.next());
                match parse_memory_pct(val.as_deref().unwrap_or_default()) {
                    Ok(pct) => memory_pct = Some(pct),
                    Err(e) => {
                        eprintln!("{}", e);
                        process::exit(2);
                    }
                }
                caps_flag = true;
            }
            "-x" | "--context" => {
                let Some(val) = args.next() else {
                    eprintln!("Missing value for {}\nRun 'lifefetch --help' for usage.", arg);
                    process::exit(2);
                };
                match parse_context_len(&val) {
                    Ok(v) => {
                        context_len = v;
                        caps_flag = true;
                    }
                    Err(e) => {
                        eprintln!("{}", e);
                        process::exit(2);
                    }
                }
            }
            s if s.starts_with("--context=") => {
                let val = &s["--context=".len()..];
                match parse_context_len(val) {
                    Ok(v) => {
                        context_len = v;
                        caps_flag = true;
                    }
                    Err(e) => {
                        eprintln!("{}", e);
                        process::exit(2);
                    }
                }
            }
            "-h" | "--help" => {
                print_help();
                process::exit(0);
            }
            "-V" | "--version" => {
                println!("lifefetch {}", env!("CARGO_PKG_VERSION"));
                process::exit(0);
            }
            other => {
                eprintln!("Unknown option: {}\nRun 'lifefetch --help' for usage.", other);
                process::exit(2);
            }
        }
    }

    if update_models {
        match update_models_catalog() {
            Ok(path) => {
                println!("Updated model catalog: {}", path.display());
                process::exit(0);
            }
            Err(e) => {
                eprintln!("{}", e);
                process::exit(1);
            }
        }
    }

    let loaded_catalog = if caps_flag || models_path.is_some() {
        match load_catalog(models_path.as_deref()) {
            Ok(loaded) => {
                if let Some(warning) = loaded.warning {
                    eprintln!("warning: {}", warning);
                }
                Some(loaded.catalog)
            }
            Err(e) => {
                eprintln!("{}", e);
                process::exit(2);
            }
        }
    } else {
        None
    };

    let mut hw = probe_system();
    if let Some(pct) = memory_pct {
        if !hw.set_unified_memory_pct(pct) {
            eprintln!("--unified-memory-pct requires detected Apple Silicon unified memory");
            process::exit(2);
        }
    }
    let today = SimpleDate::today();
    let report = evaluate_lifecycle(&hw, today);
    let caps = if caps_flag {
        let catalog = loaded_catalog
            .as_ref()
            .expect("catalog is loaded whenever --caps is enabled");
        Some(evaluate_capabilities_with_catalog(&hw, context_len, catalog))
    } else {
        None
    };

    if json {
        println!("{}", render_json(&hw, &report, caps.as_ref()));
    } else if classic {
        print!(
            "{}",
            render_classic_with_options(
                &hw,
                &report,
                caps.as_ref(),
                no_color,
                verbose,
                roast,
                all_models
            )
        );
    } else {
        print!(
            "{}",
            render_gaming_with_options(
                &hw,
                &report,
                caps.as_ref(),
                no_color,
                verbose,
                roast,
                all_models
            )
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_context_len, parse_memory_pct};

    #[test]
    fn unified_memory_pct_bounds() {
        for pct in [1, 70, 85, 100] {
            assert_eq!(parse_memory_pct(&pct.to_string()), Ok(pct));
        }
        for invalid in ["", "0", "-1", "101", "256", "50.5", "85%"] {
            assert!(parse_memory_pct(invalid).is_err());
        }
    }

    #[test]
    fn parses_context_values() {
        assert_eq!(parse_context_len("8k"), Ok(8192));
        assert_eq!(parse_context_len("32K"), Ok(32768));
        assert_eq!(parse_context_len("16384"), Ok(16384));
        assert!(parse_context_len("0").is_err());
        assert!(parse_context_len("abc").is_err());
    }
}
