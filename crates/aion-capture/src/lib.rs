//! Optional development host for fixed-tick games. Only trusted project
//! adapters supply game images and audio. No desktop capture or editor.
mod hdr;
mod media;
mod process;
mod project;
mod record;
mod review;
pub mod timeline;

use anyhow::{Context, Result, bail, ensure};
use project::{Project, Request, Settings, finish, read_json};
use serde_json::{Value, json};
use std::{
    ffi::OsString, fs, path::PathBuf, process::ExitCode, sync::atomic::Ordering, time::Duration,
};

const HELP: &str = r#"aionios capture [--project DIR] [--scene NAME] [--quality NAME]
                [--profile draft|review|master] [--size WIDTHxHEIGHT]
                [--color auto|hdr|sdr] [--fps N] [--fit pad|reframe] [--replay FILE]
                [--from-tick T] [--frames COUNT | --duration 3.5s]
aionios capture list
aionios capture --mode live [--scene NAME] [--overlay fps]
aionios capture render ID [--size WIDTHxHEIGHT] [--fps N] [other output options]
aionios capture review ID --event NAME [--occurrence 1] [--around 250ms]
aionios capture verify ID
aionios capture status|wait|cancel ID

Run in a trusted game directory with aionios.json. The default is offline
1080p60, HDR preferred. Auto reports any SDR fallback. Use --color hdr to
require a 10-bit PQ movie. Choose a rate that divides the simulation rate. Ticks
and source frame ranges end exclusively. Output indices start at zero.
The CLI prints one JSON result. Progress and diagnostics go to stderr."#;

fn dispatch(mut argv: Vec<OsString>, build: &'static str) -> Result<Value> {
    let action = if argv
        .first()
        .is_some_and(|s| !s.to_string_lossy().starts_with('-'))
    {
        argv.remove(0)
            .into_string()
            .map_err(|_| anyhow::anyhow!("invalid action"))?
    } else {
        "capture".into()
    };
    let mut args = project::parsed(argv);
    let dir = args
        .opt_value_from_str::<_, PathBuf>("--project")?
        .unwrap_or_else(|| PathBuf::from("."));
    let p = Project::discover(&dir, build)?;
    if let Some(pin) = &p.revision
        && pin != build
    {
        // A single PATH entry can serve games on different revisions. Never
        // download or build code implicitly when opening a project.
        ensure!(
            std::env::var_os("AIONIOS_DISPATCHED").is_none(),
            "installed Aionios revision mismatch. Run the project's tool setup"
        );
        let home = std::env::home_dir().context("cannot locate the installed toolchain")?;
        let program = home
            .join(".local/share/aionios/toolchains")
            .join(pin)
            .join("bin/aionios");
        ensure!(
            program.is_file(),
            "project requires Aionios {pin}. This host is {build}. Run the project's tool setup"
        );
        let mut cmd = std::process::Command::new(program);
        cmd.args(std::env::args_os().skip(1))
            .env("AIONIOS_DISPATCHED", "1");
        #[cfg(unix)]
        return Err(std::os::unix::process::CommandExt::exec(&mut cmd))
            .context("cannot start the installed Aionios revision");
        #[cfg(not(unix))]
        std::process::exit(cmd.status()?.code().unwrap_or(1));
    }
    match action.as_str() {
        "list" => {
            finish(args)?;
            Ok(project::list(&p))
        }
        "capture" | "render" => {
            let parent = if action == "render" {
                Some(
                    args.free_from_str::<String>()
                        .context("render requires a capture ID")?,
                )
            } else {
                None
            };
            let req = Request::parse(&p, parent, args)?;
            record::capture(&p, req)
        }
        "review" => {
            let event: String = args
                .value_from_str("--event")
                .context("provide --event NAME")?;
            let occurrence = args.opt_value_from_str("--occurrence")?.unwrap_or(1);
            let around = project::milliseconds(
                &args
                    .opt_value_from_str::<_, String>("--around")?
                    .unwrap_or_else(|| "250ms".into()),
            )?;
            let id = args.free_from_str::<String>()?;
            finish(args)?;
            review::review(&p, &id, &event, occurrence, around)
        }
        "verify" | "status" | "wait" | "cancel" => {
            let id = args.free_from_str::<String>()?;
            finish(args)?;
            let job = p.job(&id)?;
            if action == "verify" {
                return review::verify(&p, &id);
            }
            loop {
                let status: Value = read_json(&job.join("status.json"))?;
                if status["state"] != "running" || action == "status" {
                    return Ok(status);
                }
                if action == "cancel" {
                    fs::write(job.join("cancel"), b"cancel\n")?;
                    return Ok(json!({"id":id,"state":"cancelling"}));
                }
                ensure!(
                    !process::INTERRUPT.load(Ordering::Relaxed),
                    "wait interrupted"
                );
                ensure!(
                    fs::metadata(job.join("status.json"))?
                        .modified()?
                        .elapsed()
                        .unwrap_or_default()
                        < Duration::from_secs(300),
                    "capture owner stopped updating status. Check its process and preserved tape"
                );
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        _ => bail!("unknown capture action {action}. Use aionios capture --help"),
    }
}
/// Entrypoint for the optional CLI module. Integrations can use the public
/// timeline separately without installing a process signal handler.
pub fn run(args: Vec<OsString>, build: &'static str) -> ExitCode {
    if args.iter().any(|s| s == "--help" || s == "-h") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let result = ctrlc::set_handler(|| process::INTERRUPT.store(true, Ordering::Relaxed))
        .context("cannot register cancellation")
        .and_then(|_| dispatch(args, build));
    match result {
        Ok(value) => {
            println!("{value}");
            if value["ok"] == false {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            println!(
                "{}",
                json!({"ok":false,"error":format!("{error:#}").chars().take(640).collect::<String>()})
            );
            ExitCode::from(2)
        }
    }
}
