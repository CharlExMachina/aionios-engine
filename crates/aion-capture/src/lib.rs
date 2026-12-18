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
    ffi::OsString,
    fs::{File, TryLockError},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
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
    let workers = Arc::new(process::Workers::default());
    if action != "wait" {
        let handler = Arc::clone(&workers);
        ctrlc::set_handler(move || handler.cancel()).context("cannot register cancellation")?;
    }
    let mut args = project::parsed(argv);
    let dir = args
        .opt_value_from_str::<_, PathBuf>("--project")?
        .unwrap_or_else(|| PathBuf::from("."));
    let p = Project::discover(&dir, build)?;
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
            record::capture(&workers, &p, req)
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
            review::review(&workers, &p, &id, &event, occurrence, around)
        }
        "verify" | "status" | "wait" | "cancel" => {
            let id = args.free_from_str::<String>()?;
            finish(args)?;
            let job = p.job(&id)?;
            if action == "verify" {
                return review::verify(&workers, &p, &id);
            }
            let status: Value = read_json(&job.join("status.json"))?;
            if status["state"] != "running" || action == "status" {
                return Ok(status);
            }
            let owner = File::open(job.join(record::OWNER))?;
            if action == "cancel" {
                match owner.try_lock_shared() {
                    Err(TryLockError::WouldBlock) => {
                        let pid = status["pid"].as_u64().context("status has no owner pid")?;
                        if process::interrupt(pid)? {
                            return Ok(json!({"id":id,"state":"cancelling"}));
                        }
                        eprintln!("capture owner {pid} has exited. Reading its final status");
                        owner.lock_shared()?;
                    }
                    Err(TryLockError::Error(error)) => return Err(error.into()),
                    Ok(()) => {}
                }
            } else {
                owner.lock_shared()?;
            }
            let status: Value = read_json(&job.join("status.json"))?;
            ensure!(
                status["state"] != "running",
                "capture owner stopped before it finished. Check its process and preserved tape"
            );
            Ok(status)
        }
        _ => bail!("unknown capture action {action}. Use aionios capture --help"),
    }
}
pub fn run(args: Vec<OsString>, build: &'static str) -> ExitCode {
    if args.iter().any(|s| s == "--help" || s == "-h") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match dispatch(args, build) {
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
