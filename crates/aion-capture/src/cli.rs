use crate::project::{Project, Request, finish, read_json};
use crate::{media, process, project, record, review};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    fs::{File, TryLockError},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
};

const HELP: &str = r#"aionios capture [--project DIR] [--scene ID] [--input FILE]
                [--profile draft|share|master] [--size WIDTHxHEIGHT]
                [--color hdr|sdr] [--fps N|P/Q] [--fit pad|reframe]
                [--from-tick T] [--frames COUNT | --duration 3.5s]
                [--quality NAME] [--hud on|off] [--exact]
aionios capture list [--json]
aionios capture record [--scene ID] [--input FILE | --drive | --ticks N] [--out FILE.aion] [--preview-fps N]
aionios capture start|stop [--session ID]
aionios capture render TAKE_OR_ID [--timing fixed|observed] [--restyle] [output options]
aionios capture review TAKE_OR_ID --event NAME [--occurrence 1] [--around 250ms]
aionios capture verify TAKE.aion [--tick N]
aionios capture verify MOVIE_OR_ID [--color hdr|sdr]
aionios capture status|wait|cancel ID

Every profile defaults to HDR10. Only --color sdr selects SDR.
Share makes 1080p60 with HUD, draft makes 540p30 and master makes 2160p60 without HUD.
Use even dimensions from 16 to 8192, up to 8192x4320 pixels in either orientation.
The result reports audio.hasSignal and audio.decodedPeak for the decoded track.
Open a window with aionios play --scene ID. Press F9 to start or stop a take.
Record reads a demo by default. Use --ticks N for idle play in a scene without a demo.
Use --input FILE with {"ticks":120,"batches":[{"tick":1,"commands":[1]}]} and your game's commands.
Use --drive with one JSON request per line. Try {"op":"advance","ticks":30} then {"op":"seal"}.
Advance to an event with {"op":"advance","event":"Jump","maxTicks":240}.
Use state, still, switch, restart, camera, hud or speed to direct a take between ticks.
A take is portable. Render it at several rates without changing gameplay.
Frame zero starts at --from-tick (default 1). The selected end is exclusive.
--preview-fps draws a preview and saves its last still. Run the returned next command to make a preview movie.
To check a standalone movie, use aionios capture verify delivery.mp4 --color hdr > measurement.json.
Check signalValid, rangeDemonstrated and luminance.peakYNits. Source matching needs the capture folder.
The CLI prints JSON and sends progress to stderr."#;

pub fn player(action: &str, args: Vec<OsString>, build: &str) -> ExitCode {
    if args.iter().any(|s| s == "--help" || s == "-h") {
        println!(
            "aionios scenes [--json] [--project DIR]\naionios play [--scene ID] [--demo | --input FILE | --ticks N | --drive] [--project DIR]\nOpen a native window without a script. Press F9 in a development build to start or stop a take."
        );
        return ExitCode::SUCCESS;
    }
    let execute = || -> Result<ExitCode> {
        let mut args = project::parsed(args);
        let dir = args
            .opt_value_from_str::<_, PathBuf>("--project")?
            .unwrap_or_else(|| PathBuf::from("."));
        let project = aion_project::Project::discover(&dir, build)?;
        let status = project
            .player()?
            .command(&project.root, action)
            .args(args.finish())
            .status()
            .context("cannot launch project player")?;
        Ok(if status.success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        })
    };
    execute().unwrap_or_else(|e| {
        println!("{}", json!({"ok":false,"error":format!("{e:#}")}));
        ExitCode::from(2)
    })
}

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
    if action == "verify" {
        let mut copy = args.clone();
        let color = copy.opt_value_from_str::<_, String>("--color")?;
        let file = copy.free_from_str::<PathBuf>()?;
        if file.is_file()
            && (file.file_name().is_none_or(|name| name != "movie.mp4")
                || !file.with_file_name("manifest.json").is_file())
        {
            finish(copy)?;
            return media::inspect::movie(&workers, &file, color.as_deref());
        }
    }
    let p = Project::discover(&dir, build)?;
    match action.as_str() {
        "list" => {
            args.contains("--json");
            finish(args)?;
            let mut list = project::list(&p, &p.inventory(&workers)?, &workers);
            let catalog =
                workers.output(&mut p.player.command(&p.root, "sessions"), 1024 * 1024)?;
            list["sessions"] = serde_json::from_slice(&catalog)?;
            let takes = p.root.join("artifacts/takes");
            let mut saved = Vec::new();
            if takes.is_dir() {
                for path in std::fs::read_dir(takes)? {
                    let file = path?.path();
                    if file.extension().is_some_and(|ext| ext == "aion") {
                        saved.push(file);
                    }
                }
                saved.sort();
            }
            list["takes"] = Value::Array(saved.iter().map(|file|match project::take_file(file) {
                Ok(take)=>json!({"path":file,"events":take.events().len(),"ticks":take.end()-1,"hz":take.hz(),
                    "scenes":take.segments().iter().map(|s|s.identity().scene.as_str()).collect::<Vec<_>>()}),
                Err(error)=>json!({"path":file,"error":format!("{error:#}")}),
            }).collect());
            Ok(list)
        }
        "capture" | "render" => {
            let parent = if action == "render" {
                Some(
                    args.free_from_str::<String>()
                        .context("render requires a saved take path or capture ID")?,
                )
            } else {
                None
            };
            let req = Request::parse(&p, &p.inventory(&workers)?, parent, args)?;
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
            let color = args.opt_value_from_str::<_, String>("--color")?;
            let id = args.free_from_str::<String>()?;
            finish(args)?;
            if action == "verify" {
                return review::verify(&workers, &p, &id, color.as_deref());
            }
            ensure!(color.is_none(), "--color applies to verify");
            let job = p.job(&id)?;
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
    if let Some(action) = args.first().and_then(|a| a.to_str())
        && (matches!(action, "record" | "start" | "stop")
            || (matches!(action, "verify" | "review")
                && args.get(1).is_some_and(|p| {
                    std::path::Path::new(p)
                        .extension()
                        .is_some_and(|e| e == "aion")
                })))
    {
        return player(action, args[1..].to_vec(), build);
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
