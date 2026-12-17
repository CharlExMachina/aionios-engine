use super::*;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Prepared {
    player: String,
    session: String,
    path: PathBuf,
    inline: Option<PathBuf>,
}

fn local_entry(project: &Project, path: &Path) -> Result<PathBuf> {
    let resolved = project
        .root
        .join(path)
        .canonicalize()
        .with_context(|| format!("player is missing: {}", path.display()))?;
    ensure!(
        resolved.starts_with(&project.root),
        "player must be inside this project"
    );
    ensure!(
        resolved.is_file()
            || (resolved.is_dir() && resolved.extension().is_some_and(|s| s == "app")),
        "expected a player file or application"
    );
    #[cfg(windows)]
    let resolved = without_verbatim_prefix(&resolved).unwrap_or(resolved);
    Ok(resolved)
}

#[cfg(windows)]
fn without_verbatim_prefix(resolved: &Path) -> Option<PathBuf> {
    let path = resolved.to_str()?.strip_prefix(r"\\?\")?;
    let plain = match path.strip_prefix(r"UNC\") {
        Some(unc) => PathBuf::from(format!(r"\\{unc}")),
        None => PathBuf::from(path),
    };
    plain
        .canonicalize()
        .is_ok_and(|p| p == resolved)
        .then_some(plain)
}

fn launch(entry: &Path) -> Result<()> {
    let mut cmd = match std::env::consts::OS {
        "macos" => {
            let mut cmd = Command::new("open");
            if entry.is_dir() {
                cmd.arg("-n");
            }
            cmd
        }
        "linux" => Command::new("xdg-open"),
        "windows" => {
            let mut cmd = Command::new("rundll32.exe");
            cmd.arg("url.dll,FileProtocolHandler");
            cmd
        }
        _ => bail!("no default opener on this platform. Use --prepare"),
    };
    let status = cmd
        .arg(entry)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()
        .context("starting the system opener. Use --prepare to get the player path")?;
    ensure!(
        status.success(),
        "system opener failed. Use --prepare to get the player path"
    );
    Ok(())
}

fn reviews(exp: &Experiment, engine: &str) -> Result<(String, Vec<Evaluation>)> {
    let id = &exp.catalog().identity;
    let active = exp
        .evaluations()?
        .into_iter()
        .filter(|r| r.identity == *id)
        .collect::<Vec<_>>();
    let keys = active.iter().map(|r| &r.id).collect::<Vec<_>>();
    let session = digest("open", &(engine, id, exp.head()?, keys))?;
    Ok((session, active))
}

pub(super) fn prepare(
    p: &Project,
    target: &Target,
    exp: &Experiment,
    engine: &str,
    mut args: Arguments,
) -> Result<Value> {
    let player: Option<String> = args.opt_value_from_str("--player")?;
    let prepare_only = args.contains("--prepare");
    ensure!(args.finish().is_empty(), "unexpected open argument");
    ensure!(
        !target.players.is_empty(),
        "no player for this experiment. Use experiments run for headless results"
    );
    if let Some(id) = &player {
        ensure!(
            target.players.contains(id),
            "unknown player. Available players: {}",
            target.players.join(", ")
        );
    }
    let catalog = exp.catalog();
    let report = target.invoke(p, &["report"])?;
    let changes = catalog.compare(&report)?;
    if !changes.matches() {
        return Ok(json!({"ok":false,"launched":false,"changes":changes}));
    }
    let (session, evaluations) = reviews(exp, engine)?;
    let request = serde_json::to_vec(&json!({
        "schema":1,"identity":catalog.identity,"engine":engine,"head":exp.head()?,
        "session":session,"selected":exp.selection().map(|v| &v.id),
        "evaluations":evaluations
    }))?;
    ensure!(
        request.len() <= store::MAX_FILE,
        "active feedback exceeds the 16 MiB player limit"
    );
    let built: Prepared = target.invoke_with_input(
        p,
        &["prepare", player.as_deref().unwrap_or("auto")],
        Some(&request),
    )?;
    ensure!(
        target.players.contains(&built.player) && player.is_none_or(|id| id == built.player),
        "adapter prepared an unexpected player"
    );
    ensure!(built.session == session, "adapter returned a stale session");
    let entry = local_entry(p, &built.path)?;
    let inline = built.inline.map(|path| local_entry(p, &path)).transpose()?;

    let id = &catalog.identity;
    let current = Project::discover(&p.root, engine)?;
    let m: Module = current.module("experiments")?;
    ensure!(
        current.name == p.name && m.targets.get(&id.experiment) == Some(target),
        "project changed while preparing"
    );
    let fresh = Experiment::open(&p.root, &p.name, &id.experiment, &id.edition)?;
    ensure!(
        reviews(&fresh, engine)?.0 == session,
        "experiment or feedback changed while preparing. Open it again"
    );
    if !prepare_only {
        launch(&entry)?;
    }
    Ok(
        json!({"player":built.player,"launched":!prepare_only,"path":entry,"inline":inline,
        "reproduced":report.variants.len(),"evaluations":evaluations.len(),"session":session}),
    )
}
