use crate::{
    process::Workers,
    protocol::{Inventory, Output, Settings},
    take::Take,
    timeline::{Range, Rate, Schedule, Source},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Project {
    pub root: PathBuf,
    pub name: String,
    pub player: aion_project::Player,
    pub build: &'static str,
}
impl Project {
    pub fn discover(start: &Path, build: &'static str) -> Result<Self> {
        let project = aion_project::Project::discover(start, build)?;
        let player = project.player()?;
        Ok(Self {
            root: project.root,
            name: project.name,
            player,
            build,
        })
    }
    pub fn inventory(&self, workers: &Workers) -> Result<Inventory> {
        let mut cmd = self.player.command(&self.root, "scenes");
        let data = workers.output(cmd.args(["--json", "--probe"]), 4 * 1024 * 1024)?;
        let inventory: Inventory =
            serde_json::from_slice(&data).context("player did not return a scene catalog")?;
        inventory.catalog()?;
        Ok(inventory)
    }

    fn folder(&self) -> PathBuf {
        self.root.join("artifacts/captures")
    }
    pub fn job(&self, id: &str) -> Result<PathBuf> {
        ensure!(
            !id.is_empty()
                && id.len() < 100
                && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
            "invalid capture ID"
        );
        let job = self.folder().join(id);
        ensure!(job.is_dir(), "capture {id} does not exist in this project");
        Ok(job)
    }
    pub fn new_job(&self) -> Result<(String, PathBuf)> {
        let id = format!(
            "c{:x}-{:x}",
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
            std::process::id()
        );
        let job = self.folder().join(&id);
        fs::create_dir_all(self.folder())?;
        fs::create_dir(&job)?;
        Ok((id, job))
    }
}
pub fn read_json<T: for<'a> Deserialize<'a>>(p: &Path) -> Result<T> {
    ensure!(
        fs::metadata(p)
            .with_context(|| format!("missing {}", p.display()))?
            .len()
            <= 32 * 1024 * 1024,
        "oversize JSON file"
    );
    serde_json::from_reader(fs::File::open(p)?).with_context(|| format!("invalid {}", p.display()))
}
pub fn write_json(p: &Path, data: &impl Serialize) -> Result<()> {
    let tmp = p.with_extension(format!("tmp.{}", std::process::id()));
    let mut file = fs::File::create(&tmp)?;
    serde_json::to_writer(&mut file, data)?;
    file.sync_all()?;
    fs::rename(tmp, p)?;
    Ok(())
}
pub fn digest(path: &Path) -> Result<String> {
    let mut hash = blake3::Hasher::new();
    std::io::copy(
        &mut fs::File::open(path).with_context(|| format!("missing {}", path.display()))?,
        &mut hash,
    )?;
    Ok(hash.finalize().to_hex().to_string())
}

#[derive(Debug)]
pub struct Request {
    pub settings: Settings,
    pub range: Range,
    pub take: Option<PathBuf>,
    pub input: Option<PathBuf>,
    pub parent: Option<String>,
    pub expected_end_digest: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestOut {
    pub schema: u32,
    pub id: String,
    pub project: String,
    pub engine: String,
    pub parent: Option<String>,
    pub source: Source,
    pub schedule: Schedule,
    pub settings: Settings,
    pub checks: Value,
    pub files: std::collections::BTreeMap<String, String>,
    pub result: Value,
}
pub fn milliseconds(value: &str) -> Result<u64> {
    if let Some(ms) = value.strip_suffix("ms") {
        return Ok(ms.parse()?);
    }
    let sec = value.strip_suffix('s').unwrap_or(value);
    let (whole, fraction) = sec.split_once('.').unwrap_or((sec, ""));
    ensure!(
        fraction.len() <= 3 && fraction.bytes().all(|b| b.is_ascii_digit()) && !whole.is_empty(),
        "use seconds or integer milliseconds, e.g. 3.25s or 250ms"
    );
    let f = format!("{fraction:0<3}").parse::<u64>()?;
    whole
        .parse::<u64>()?
        .checked_mul(1000)
        .and_then(|n| n.checked_add(f))
        .context("duration too large")
}
pub fn finish(args: pico_args::Arguments) -> Result<()> {
    let rest = args.finish();
    ensure!(
        rest.is_empty(),
        "unexpected or duplicate arguments {rest:?}"
    );
    Ok(())
}
pub fn parsed(args: Vec<OsString>) -> pico_args::Arguments {
    pico_args::Arguments::from_vec(args)
}

pub fn take_file(path: &Path) -> Result<Take> {
    ensure!(
        fs::metadata(path)?.len() <= crate::take::MAX_BYTES as u64,
        "take exceeds byte limit"
    );
    Take::decode(&fs::read(path)?)
}

impl Request {
    pub fn parse(
        project: &Project,
        inventory: &Inventory,
        render: Option<String>,
        mut args: pico_args::Arguments,
    ) -> Result<Self> {
        let (parent, mut take) = match render {
            Some(path) if Path::new(&path).is_file() => {
                (None, Some(Path::new(&path).canonicalize()?))
            }
            Some(id) => (Some(id), None),
            None => (None, None),
        };
        let previous = parent
            .as_ref()
            .map(|id| read_json::<ManifestOut>(&project.job(id)?.join("manifest.json")))
            .transpose()?;
        let prior = previous.as_ref().map(|m| &m.settings);
        if let Some(m) = &previous {
            ensure!(
                m.project == project.name && m.schema == 1 && Some(&m.id) == parent.as_ref(),
                "incompatible parent capture"
            );
            let path = project.job(&m.id)?.join("take.aion");
            ensure!(
                m.files.get("take.aion") == Some(&digest(&path)?),
                "parent take changed"
            );
            take = Some(path);
        }
        let input = args
            .opt_value_from_str::<_, PathBuf>("--input")?
            .map(|p| p.canonicalize().context("cannot open command stream"))
            .transpose()?;
        let requested = args.opt_value_from_str::<_, String>("--scene")?;
        ensure!(
            take.is_none() || (input.is_none() && requested.is_none()),
            "render inherits scenes and input from the take"
        );
        let recorded = take.as_deref().map(take_file).transpose()?;
        let catalog = inventory.catalog()?;
        let selected = if let Some(take) = &recorded {
            for segment in take.segments() {
                ensure!(
                    &segment.identity().target == catalog.target(),
                    "wrong player target"
                );
                catalog.resolve(Some(segment.identity().scene.as_str()))?;
            }
            take.segments()[0].identity().scene.as_str().to_owned()
        } else {
            let entry = catalog.resolve(requested.as_deref())?;
            let id = &entry.identity.scene;
            ensure!(
                input.is_some() || entry.demo_ticks.is_some(),
                "scene {id} has no demo. Use aionios play --scene {id} or aionios capture record --scene {id} --drive"
            );
            id.as_str().to_owned()
        };
        let color = args
            .opt_value_from_str::<_, String>("--color")?
            .unwrap_or_else(|| "hdr".into());
        let output = Output::requested(&color)?;
        ensure!(
            inventory.hdr || color == "sdr",
            "HDR unavailable on {}. {}. Keep the take for an HDR renderer or use --color sdr",
            inventory.renderer,
            inventory.reason.as_deref().unwrap_or("no linear readback")
        );
        let explicit_profile = args.opt_value_from_str::<_, String>("--profile")?;
        let inherit = prior.filter(|_| explicit_profile.is_none());
        let profile = explicit_profile
            .or_else(|| prior.map(|p| p.profile.clone()))
            .unwrap_or_else(|| "share".into());
        let (w, h, fps, crf, hud) = match profile.as_str() {
            "draft" => (960, 540, 30, 21, true),
            "share" => (1920, 1080, 60, 16, true),
            "master" => (3840, 2160, 60, 12, false),
            _ => bail!("use --profile draft, share or master"),
        };
        let (width, height) = match args.opt_value_from_str::<_, String>("--size")? {
            Some(s) => {
                let (w, h) = s.split_once('x').context("use --size WIDTHxHEIGHT")?;
                (w.parse()?, h.parse()?)
            }
            None => inherit.map_or((w, h), |p| (p.width, p.height)),
        };
        let hud = match args.opt_value_from_str::<_, String>("--hud")?.as_deref() {
            None => inherit.map_or(hud, |s| s.hud),
            Some("on") => true,
            Some("off") => false,
            _ => bail!("use --hud on or off"),
        };
        let quality = args
            .opt_value_from_str::<_, String>("--quality")?
            .or_else(|| inherit.map(|s| s.quality.clone()))
            .unwrap_or_else(|| inventory.qualities[0].clone());
        ensure!(
            inventory.qualities.contains(&quality),
            "unsupported quality. Choose from {:?}",
            inventory.qualities
        );
        let timing = args
            .opt_value_from_str::<_, String>("--timing")?
            .unwrap_or_else(|| "fixed".into());
        let requested_fps = args.opt_value_from_str::<_, Rate>("--fps")?;
        let fps = match timing.as_str() {
            "fixed" => Some(
                requested_fps
                    .or_else(|| inherit.and_then(|p| p.fps))
                    .unwrap_or(Rate::new(fps, 1)?),
            ),
            "observed" => {
                ensure!(
                    take.is_some() && requested_fps.is_none(),
                    "observed timing requires a take with a draw log and no --fps"
                );
                None
            }
            _ => bail!("use --timing fixed or observed"),
        };
        let fit = args
            .opt_value_from_str::<_, String>("--fit")?
            .or_else(|| inherit.map(|s| s.fit.clone()))
            .unwrap_or_else(|| "pad".into());
        let range = Range {
            first: args
                .opt_value_from_str("--from-tick")?
                .or_else(|| previous.as_ref().map(|m| m.schedule.first)),
            frames: args.opt_value_from_str("--frames")?,
            duration_ms: args
                .opt_value_from_str::<_, String>("--duration")?
                .as_deref()
                .map(milliseconds)
                .transpose()?,
            end: previous.as_ref().map(|m| m.schedule.end),
        };
        ensure!(
            fps.is_some()
                || (range.frames.is_none() && range.first.is_none() && range.duration_ms.is_none()),
            "observed timing uses the full draw log"
        );
        let settings = Settings {
            renderer: inventory.renderer.clone(),
            scene: selected,
            quality,
            profile,
            width,
            height,
            fit,
            crf,
            fps,
            hud,
            exact: args.contains("--exact"),
            restyle: args.contains("--restyle"),
            output,
        };
        settings.validate()?;
        finish(args)?;
        let expected_end_digest = previous
            .as_ref()
            .map(|m| {
                m.checks["digest"]
                    .as_str()
                    .map(str::to_owned)
                    .context("missing parent gameplay digest")
            })
            .transpose()?;
        Ok(Self {
            settings,
            range,
            take,
            input,
            parent,
            expected_end_digest,
        })
    }
}

pub fn list(project: &Project, inventory: &Inventory, workers: &Workers) -> Value {
    let entries = inventory
        .scenes
        .iter()
        .map(|scene| {
            json!({
                "id":scene.identity.scene, "title":scene.title, "hz":scene.identity.hz,
                "demoTicks":scene.demo_ticks, "input":["live","commands","drive","take"]
            })
        })
        .collect::<Vec<_>>();
    let hdr = crate::hdr::available(workers, inventory);
    let (encoder, reason) = match hdr {
        Ok(name) => (Some(name), None),
        Err(error) => (None, Some(format!("{error:#}"))),
    };
    json!({"project":project.name, "engine":project.build, "target":inventory.target,
        "renderer":inventory.renderer, "scenes":entries,"defaultScene":inventory.default_scene,
        "quality":inventory.qualities,"profiles":["draft","share","master"],
        "color":{"default":"hdr","choices":["hdr","sdr"],"hdr":encoder.is_some(),"encoder":encoder,"reason":reason},
        "actions":["record","start","stop","render","review","verify","status","wait","cancel"]})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_duration() {
        assert_eq!(milliseconds("3.1").unwrap(), 3100);
        assert_eq!(milliseconds("3.005s").unwrap(), 3005);
        assert_eq!(milliseconds("0001ms").unwrap(), 1);
        assert!(milliseconds("0.00001s").is_err());
        assert!(milliseconds("9999999999999999999").is_err());
    }
}
