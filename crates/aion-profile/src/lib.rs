mod budget;
use aion_project::Project;
use anyhow::{Context, Result, bail, ensure};
use budget::Measurement;
use pico_args::Arguments;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

const HELP: &str = r#"aionios profile list [--project DIR]
aionios profile gpu [--target NAME] [--scene ID] [--project DIR] [--fps 60]
                    [--require-gpu] [--require-budget] [-- ADAPTER-OPTIONS]
aionios profile inspect ID [--project DIR] [--fps 60] [--require-gpu] [--require-budget]

Runs the trusted project's selected adapter. No automatic target substitution.
--fps changes the GPU budget, never the simulation or the observed frame rate.
--require-gpu requires at least 30 valid hardware GPU queries with 95% query
coverage in each section. --require-budget also requires full GPU frame scope
and p95 within budget in every section. A failed gate exits 3 with evidence.
Inspect re-analyzes the original device measurements without opening the game."#;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Module {
    default_target: String,
    #[serde(default)]
    platforms: BTreeMap<String, String>,
    targets: BTreeMap<String, Target>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    adapter: Vec<String>,
    description: String,
}

fn read(p: &Path) -> Result<Vec<u8>> {
    use std::io::Read;
    let file = fs::File::open(p).with_context(|| format!("missing {}", p.display()))?;
    ensure!(
        file.metadata()?.len() <= 32 * 1024 * 1024,
        "profile evidence exceeds 32 MiB"
    );
    let mut bytes = Vec::new();
    file.take(32 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 32 * 1024 * 1024,
        "profile evidence exceeds 32 MiB"
    );
    Ok(bytes)
}
fn save(p: &Path, v: &Value) -> Result<()> {
    let tmp = p.with_extension("json.partial");
    fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
    fs::rename(tmp, p)?;
    Ok(())
}

fn dispatch(mut argv: Vec<OsString>, build: &str) -> Result<Value> {
    let Some(action) = argv.first().and_then(|a| a.to_str()).map(String::from) else {
        bail!("expected gpu, inspect or list")
    };
    argv.remove(0);
    let extra = if let Some(i) = argv.iter().position(|x| x == "--") {
        argv.split_off(i).into_iter().skip(1).collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    ensure!(
        action == "gpu" || extra.is_empty(),
        "adapter arguments require profile gpu"
    );
    let mut args = Arguments::from_vec(argv);
    let start = args
        .opt_value_from_str::<_, PathBuf>("--project")?
        .unwrap_or_else(|| PathBuf::from("."));
    let p = Project::discover(&start, build)?;
    let project = &p.name;
    let folder = p.root.join("artifacts/profiles");
    let need_gpu = args.contains("--require-gpu");
    let need_budget = args.contains("--require-budget");
    let requested_fps: Option<u32> = args.opt_value_from_str("--fps")?;
    if let Some(n) = requested_fps {
        ensure!((1..=1000).contains(&n), "fps must be between 1 and 1000");
    }
    let (id, dir, target, original_build, fps, digest) = if action == "inspect" {
        let id: String = args
            .free_from_str()
            .context("inspect requires a profile ID")?;
        ensure!(
            id.starts_with('p')
                && id.len() < 100
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
            "invalid profile ID"
        );
        let dir = folder.join(&id);
        let original: Value = serde_json::from_slice(&read(&dir.join("summary.json"))?)?;
        ensure!(
            original["id"] == id && original["project"] == *project && original["schema"] == 1,
            "mismatched profile"
        );
        let fps = requested_fps.unwrap_or(serde_json::from_value(original["fps"].clone())?);
        ensure!(args.finish().is_empty(), "unexpected inspect argument");
        (
            id,
            dir,
            serde_json::from_value::<String>(original["target"].clone())?,
            serde_json::from_value::<String>(original["engine"].clone())?,
            fps,
            Some(serde_json::from_value::<String>(
                original["measurementBlake3"].clone(),
            )?),
        )
    } else {
        let module: Module = p.module("profile")?;
        let default = module
            .platforms
            .get(std::env::consts::OS)
            .unwrap_or(&module.default_target);
        ensure!(
            module.targets.contains_key(default),
            "invalid default target in modules.profile"
        );
        if action == "list" {
            ensure!(
                args.finish().is_empty() && !need_gpu && !need_budget && requested_fps.is_none(),
                "unexpected list argument"
            );
            let targets: BTreeMap<_, _> = module
                .targets
                .iter()
                .map(|(k, t)| (k, &t.description))
                .collect();
            return Ok(
                json!({"schema":1,"project":project,"engine":build,"defaultTarget":default,"targets":targets}),
            );
        }
        ensure!(action == "gpu", "expected gpu, inspect or list");
        let target: String = args
            .opt_value_from_str("--target")?
            .unwrap_or_else(|| default.clone());
        let scene: Option<String> = args.opt_value_from_str("--scene")?;
        let fps = requested_fps.unwrap_or(60);
        ensure!(
            args.finish().is_empty(),
            "unexpected option. Put game-specific options after --"
        );
        let adapter = &module
            .targets
            .get(&target)
            .context("unknown target. Run aionios profile list")?
            .adapter;
        let program = adapter
            .first()
            .filter(|s| !s.is_empty())
            .context("empty profile adapter")?;
        let id = format!(
            "p{:x}-{:x}",
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
            std::process::id()
        );
        let dir = folder.join(&id);
        fs::create_dir_all(&folder)?;
        fs::create_dir(&dir)?;
        let log = fs::File::create(dir.join("adapter.log"))?;
        let mut command = Command::new(program);
        if let Some(scene) = scene {
            command.env("AIONIOS_PROFILE_SCENE", scene);
        } else {
            command.env_remove("AIONIOS_PROFILE_SCENE");
        }
        let status = command
            .args(&adapter[1..])
            .args(extra)
            .current_dir(&p.root)
            .env("AIONIOS_PROFILE_DIR", &dir)
            .env("AIONIOS_PROFILE_TARGET", &target)
            .env("AIONIOS_PROFILE_FPS", fps.to_string())
            .stdout(log)
            .stdin(Stdio::null())
            .status()
            .with_context(|| format!("cannot run {program}"))?;
        ensure!(
            status.success(),
            "{target} adapter failed ({status}). Evidence at {}",
            dir.display()
        );
        (id, dir, target, build.to_owned(), fps, None)
    };
    let bytes = read(&dir.join("measurement.json"))?;
    let measured_hash = blake3::hash(&bytes).to_hex().to_string();
    ensure!(
        digest.is_none_or(|d| d == measured_hash),
        "measurement.json changed since the profile was recorded"
    );
    let m: Measurement = serde_json::from_slice(&bytes).context("invalid measurement.json")?;
    ensure!(m.target == target, "renderer reported a different target");
    let mut report = m.analyze(fps)?;
    report["schema"] = json!(1);
    report["measurementBlake3"] = json!(measured_hash);
    report["engine"] = json!(original_build);
    report["project"] = json!(project);
    report["id"] = json!(id);
    report["artifacts"] = json!(dir);
    let ok = (!need_budget || report["verdict"] == "within-budget")
        && (!need_gpu || report["hardwareMeasured"] == true);
    report["ok"] = json!(ok);
    report["required"] = json!(if need_budget {
        "budget"
    } else if need_gpu {
        "gpu"
    } else {
        "report"
    });
    if action == "gpu" {
        save(&dir.join("summary.json"), &report)?;
    }
    Ok(report)
}

pub fn run(argv: Vec<OsString>, build: &str) -> ExitCode {
    if argv.is_empty()
        || argv
            .first()
            .is_some_and(|a| a == "help" || a == "--help" || a == "-h")
    {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match dispatch(argv, build) {
        Ok(v) => {
            println!("{v}");
            if v["ok"] == false {
                ExitCode::from(3)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(e) => {
            println!("{}", json!({"ok":false,"error":format!("{e:#}")}));
            ExitCode::from(2)
        }
    }
}
