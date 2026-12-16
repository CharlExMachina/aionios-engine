//! A game opts in twice. The host includes a command at build time and the
//! project registers its implementations in aionios.json.
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("--version" | "-V") => {
            println!(
                "aionios {} {}",
                env!("CARGO_PKG_VERSION"),
                env!("AIONIOS_BUILD")
            );
        }
        #[cfg(feature = "experiments")]
        Some("experiments") => return aion_experiments::run(args.collect(), env!("AIONIOS_BUILD")),
        #[cfg(feature = "capture")]
        Some("capture") => return aion_capture::run(args.collect(), env!("AIONIOS_BUILD")),
        #[cfg(feature = "profile")]
        Some("profile") => return aion_profile::run(args.collect(), env!("AIONIOS_BUILD")),
        None | Some("help" | "--help" | "-h") => {
            println!("Aionios Engine · development tools");
            if cfg!(feature = "experiments") {
                println!(
                    "  aionios experiments --help    Preserve, compare and select game variants"
                );
            }
            if cfg!(feature = "capture") {
                println!("  aionios capture --help    Record, inspect and review a game replay");
            }
            if cfg!(feature = "profile") {
                println!(
                    "  aionios profile --help    Measure GPU budgets and inspect saved evidence"
                );
            }
            if !cfg!(any(
                feature = "capture",
                feature = "profile",
                feature = "experiments"
            )) {
                println!(
                    "  No optional modules enabled. Build with --features capture,profile,experiments or select individual features."
                );
            }
        }
        _ => {
            eprintln!("Unknown or disabled module. Run aionios --help.");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
