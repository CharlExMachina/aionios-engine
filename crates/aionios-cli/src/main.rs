use std::ffi::OsString;
use std::path::PathBuf;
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
        Some("toolchain") => return toolchain(args.collect()),
        Some("web") => return aion_web::run(args.collect(), env!("AIONIOS_BUILD")),
        #[cfg(feature = "experiments")]
        Some("experiments") => return aion_experiments::run(args.collect(), env!("AIONIOS_BUILD")),
        Some(action @ ("scenes" | "play")) => {
            return aion_capture::cli::player(action, args.collect(), env!("AIONIOS_BUILD"));
        }
        Some("capture") => return aion_capture::cli::run(args.collect(), env!("AIONIOS_BUILD")),
        #[cfg(feature = "profile")]
        Some("profile") => return aion_profile::run(args.collect(), env!("AIONIOS_BUILD")),
        None | Some("help" | "--help" | "-h") => {
            println!("Aionios Engine · development tools");
            println!("  aionios web build [--project DIR] [--out DIR]    Package a browser player");
            println!(
                "  aionios toolchain path [--project DIR]    Print the bin directory of this project's pinned tools, installing them first"
            );
            if cfg!(feature = "experiments") {
                println!(
                    "  aionios experiments --help    Preserve, compare and select game variants"
                );
            }
            println!("  aionios scenes --json     Show playable scenes and available demos");
            println!("  aionios play --scene ID   Open a scene in the game player");
            println!("  aionios capture --help    Record gameplay, render HDR and inspect events");
            if cfg!(feature = "profile") {
                println!(
                    "  aionios profile --help    Measure GPU budgets and inspect saved evidence"
                );
            }
        }
        _ => {
            if let Err(e) = aion_project::forward(env!("AIONIOS_BUILD")) {
                eprintln!("{e:#}");
                return ExitCode::FAILURE;
            }
            eprintln!("Unknown or disabled module. Run aionios --help.");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

fn toolchain(args: Vec<OsString>) -> ExitCode {
    let project = match args.as_slice() {
        [path] if path == "path" => Some(PathBuf::from(".")),
        [path, flag, dir] if path == "path" && flag == "--project" => Some(PathBuf::from(dir)),
        [path, flag] if path == "path" => flag
            .to_str()
            .and_then(|f| f.strip_prefix("--project="))
            .map(PathBuf::from),
        _ => None,
    };
    let Some(project) = project else {
        eprintln!("Usage: aionios toolchain path [--project DIR]");
        return ExitCode::from(2);
    };
    match aion_project::toolchain_bin(&project) {
        Ok(bin) => {
            println!("{}", bin.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}
