mod capabilities;
mod date;
mod display;
mod gpu;
mod lifecycle;
mod probe;

use std::env;
use std::process;

use capabilities::evaluate_capabilities;
use date::SimpleDate;
use display::{render_classic, render_gaming, render_json};
use lifecycle::evaluate_lifecycle;
use probe::probe_system;

fn print_help() {
    println!(
        "lifefetch {} - Gaming-HUD & neofetch-style hardware lifecycle estimator\n\n\
         USAGE:\n    lifefetch [OPTIONS]\n\n\
         OPTIONS:\n    \
             -v, --verbose             Show per-component HP & EOL breakdown\n    \
             -C, --caps                Show gaming & local AI/LLM hardware capabilities\n    \
             -x, --context <TOKENS>    Context length for LLM fit estimates (e.g. 8k, 32k, 16384) [default: 8k]\n    \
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

fn main() {
    let mut json = false;
    let mut no_color = false;
    let mut verbose = false;
    let mut classic = false;
    let mut roast = false;
    let mut caps_flag = false;
    let mut context_len: u32 = 8192;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-j" | "--json" => json = true,
            "-n" | "--no-color" => no_color = true,
            "-v" | "--verbose" => verbose = true,
            "-c" | "--classic" => classic = true,
            "--roast" => roast = true,
            "-C" | "--caps" | "--capabilities" => caps_flag = true,
            "-x" | "--context" => {
                let Some(val) = args.next() else {
                    eprintln!("Missing value for {}\nRun 'lifefetch --help' for usage.", arg);
                    process::exit(2);
                };
                match parse_context_len(&val) {
                    Ok(v) => context_len = v,
                    Err(e) => {
                        eprintln!("{}", e);
                        process::exit(2);
                    }
                }
            }
            s if s.starts_with("--context=") => {
                let val = &s["--context=".len()..];
                match parse_context_len(val) {
                    Ok(v) => context_len = v,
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

    let hw = probe_system();
    let today = SimpleDate::today();
    let report = evaluate_lifecycle(&hw, today);
    let caps = if caps_flag {
        Some(evaluate_capabilities(&hw, context_len))
    } else {
        None
    };

    if json {
        println!("{}", render_json(&hw, &report, caps.as_ref()));
    } else if classic {
        print!("{}", render_classic(&hw, &report, caps.as_ref(), no_color, verbose, roast));
    } else {
        print!("{}", render_gaming(&hw, &report, caps.as_ref(), no_color, verbose, roast));
    }
}

#[cfg(test)]
mod tests {
    use super::parse_context_len;

    #[test]
    fn parses_context_values() {
        assert_eq!(parse_context_len("8k"), Ok(8192));
        assert_eq!(parse_context_len("32K"), Ok(32768));
        assert_eq!(parse_context_len("16384"), Ok(16384));
        assert!(parse_context_len("0").is_err());
        assert!(parse_context_len("abc").is_err());
    }
}
