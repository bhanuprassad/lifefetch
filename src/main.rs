mod capabilities;
mod date;
mod display;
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
             -v, --verbose       Show per-component HP & EOL breakdown\n    \
             -C, --caps          Show gaming & local AI/LLM hardware capabilities\n    \
             -c, --classic       Use classic neofetch layout instead of gaming HUD\n    \
             -j, --json          Output lifecycle report as JSON\n    \
             -n, --no-color      Disable ANSI colors\n    \
             -h, --help          Print help information\n    \
             -V, --version       Print version information",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() {
    let mut json = false;
    let mut no_color = false;
    let mut verbose = false;
    let mut classic = false;
    let mut caps_flag = false;

    for arg in env::args().skip(1) {
        match arg.as_str() {
            "-j" | "--json" => json = true,
            "-n" | "--no-color" => no_color = true,
            "-v" | "--verbose" => verbose = true,
            "-c" | "--classic" => classic = true,
            "-C" | "--caps" | "--capabilities" => caps_flag = true,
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
        Some(evaluate_capabilities(&hw))
    } else {
        None
    };

    if json {
        println!("{}", render_json(&hw, &report, caps.as_ref()));
    } else if classic {
        print!("{}", render_classic(&hw, &report, caps.as_ref(), no_color, verbose));
    } else {
        print!("{}", render_gaming(&hw, &report, caps.as_ref(), no_color, verbose));
    }
}
