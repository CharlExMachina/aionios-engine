use crate::timeline::{Range, Schedule, Source};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SceneHost {
    pub adapter: Vec<String>,
    pub qualities: Vec<String>,
    pub hdr: bool,
    #[serde(default)]
    pub live: bool,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub description: String,
}
impl SceneHost {
    fn available(&self) -> bool {
        self.platforms.is_empty() || self.platforms.iter().any(|s| s == std::env::consts::OS)
    }
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Module {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scene_adapters: BTreeMap<String, SceneHost>,
    pub adapter: Vec<String>,
    pub scenes: Vec<String>,
    pub default_scene: String,
    pub qualities: Vec<String>,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default)]
    pub live: bool,
    pub hdr: bool,
}
impl Module {
    pub fn host(&self, scene: &str) -> Option<&SceneHost> {
        self.scene_adapters.get(scene)
    }
    fn validate(&self) -> Result<()> {
        let usable = |args: &Vec<String>, tiers: &Vec<String>| {
            args.first().is_some_and(|s| !s.trim().is_empty())
                && !tiers.is_empty()
                && tiers.iter().all(|q| !q.is_empty())
        };
        ensure!(
            usable(&self.adapter, &self.qualities) && self.scenes.contains(&self.default_scene),
            "invalid capture adapter, qualities or default scene"
        );
        for (scene, host) in &self.scene_adapters {
            ensure!(
                self.scenes.contains(scene) && usable(&host.adapter, &host.qualities),
                "invalid capture adapter or qualities for scene {scene}"
            );
        }
        Ok(())
    }
}
pub struct Project {
    pub root: PathBuf,
    pub name: String,
    pub module: Module,
    pub build: &'static str,
}
impl Project {
    pub fn discover(start: &Path, build: &'static str) -> Result<Self> {
        let project = aion_project::Project::discover(start, build)?;
        let module: Module = project.module("capture")?;
        module.validate()?;
        Ok(Self {
            root: project.root,
            name: project.name,
            module,
            build,
        })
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

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub scene: String,
    pub quality: String,
    pub profile: String,
    pub width: u32,
    pub height: u32,
    pub fit: String,
    pub crf: u32,
    pub fps: Option<u64>,
    pub mode: String,
    pub overlay: Option<String>,
    pub output: crate::hdr::Output,
}
impl Settings {
    pub fn hdr(&self) -> bool {
        self.output.signal == "pq2020"
    }
    pub fn frame_bytes(&self) -> usize {
        (self.width * self.height * if self.hdr() { 3 } else { 4 }) as usize
    }
}
#[derive(Debug)]
pub struct Request {
    pub settings: Settings,
    pub range: Range,
    pub replay: Option<PathBuf>,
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
impl Request {
    pub fn parse(
        project: &Project,
        parent: Option<String>,
        mut args: pico_args::Arguments,
    ) -> Result<Self> {
        let previous = parent
            .as_ref()
            .map(|id| read_json::<ManifestOut>(&project.job(id)?.join("manifest.json")))
            .transpose()?;
        let prior = previous.as_ref().map(|m| &m.settings);
        let mut replay = args
            .opt_value_from_str::<_, PathBuf>("--replay")?
            .map(|p| p.canonicalize().context("cannot open replay"))
            .transpose()?;
        let scene = args.opt_value_from_str::<_, String>("--scene")?;
        if let Some(m) = &previous {
            ensure!(
                m.project == project.name && m.schema == 1 && Some(&m.id) == parent.as_ref(),
                "incompatible parent capture"
            );
            ensure!(
                replay.is_none() && scene.is_none(),
                "a linked render inherits the source scene and tape"
            );
            let path = project.job(&m.id)?.join("replay.aion");
            ensure!(
                m.files.get("replay.aion") == Some(&digest(&path)?),
                "parent replay changed"
            );
            replay = Some(path);
        }
        let scene = scene
            .or_else(|| prior.map(|s| s.scene.clone()))
            .unwrap_or_else(|| project.module.default_scene.clone());
        ensure!(
            project.module.scenes.contains(&scene),
            "unknown scene. Available scenes {:?}",
            project.module.scenes
        );
        let host = project.module.host(&scene);
        if let Some(host) = host {
            ensure!(
                host.available(),
                "scene {scene} requires one of {:?}, running on {}",
                host.platforms,
                std::env::consts::OS
            );
        }
        let qualities = host.map_or(&project.module.qualities, |h| &h.qualities);
        let mode = args
            .opt_value_from_str::<_, String>("--mode")?
            .unwrap_or_else(|| "offline".into());
        ensure!(
            mode == "offline" || (mode == "live" && host.map_or(project.module.live, |h| h.live)),
            "unsupported mode. See aionios capture list"
        );
        let color = args
            .opt_value_from_str::<_, String>("--color")?
            .unwrap_or_else(|| "auto".into());
        ensure!(
            matches!(color.as_str(), "auto" | "hdr" | "sdr"),
            "use --color auto, hdr or sdr"
        );
        let overlay = args.opt_value_from_str::<_, String>("--overlay")?;
        ensure!(
            overlay.is_none() || (mode == "live" && overlay.as_deref() == Some("fps")),
            "--overlay fps is available only in live mode"
        );
        let profile = args.opt_value_from_str::<_, String>("--profile")?;
        let custom_profile = profile.is_some();
        let profile = profile
            .or_else(|| prior.map(|s| s.profile.clone()))
            .unwrap_or_else(|| "review".into());
        let (mut size, crf) = match profile.as_str() {
            "review" => ((1920, 1080), 16),
            "draft" => ((960, 540), 21),
            "master" => ((3840, 2160), 12),
            _ => bail!("use --profile draft, review or master"),
        };
        if let Some(s) = prior
            && !custom_profile
        {
            size = (s.width, s.height)
        }
        if let Some(custom) = args.opt_value_from_str::<_, String>("--size")? {
            let (w, h) = custom.split_once('x').context("use --size WIDTHxHEIGHT")?;
            size = (w.parse()?, h.parse()?);
        }
        let (width, height): (u32, u32) = size;
        ensure!(
            [width, height]
                .into_iter()
                .all(|n| (16..=4096).contains(&n) && n.is_multiple_of(2))
                && width * height <= 4096 * 2160,
            "use even dimensions between 16 and 4096, up to 4096 × 2160 pixels"
        );
        let quality = args
            .opt_value_from_str::<_, String>("--quality")?
            .or_else(|| prior.map(|s| s.quality.clone()))
            .unwrap_or_else(|| qualities[0].clone());
        ensure!(
            qualities.contains(&quality),
            "unsupported quality for scene {scene}. Available {qualities:?}"
        );
        let requested_fps = args.opt_value_from_str::<_, u64>("--fps")?;
        let fps = if mode == "live" {
            None
        } else {
            Some(
                requested_fps
                    .or_else(|| prior.and_then(|s| s.fps))
                    .unwrap_or(60),
            )
        };
        let fit = args
            .opt_value_from_str::<_, String>("--fit")?
            .or_else(|| prior.map(|s| s.fit.clone()))
            .unwrap_or_else(|| "pad".into());
        ensure!(
            matches!(fit.as_str(), "pad" | "reframe"),
            "use --fit pad or reframe"
        );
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
        if mode == "live" {
            ensure!(
                requested_fps.is_none()
                    && replay.is_none()
                    && parent.is_none()
                    && range.first.is_none()
                    && range.frames.is_none()
                    && range.duration_ms.is_none(),
                "live observes the game's clock. Choose a scene. Use offline for a replay, rate, or custom range"
            );
        }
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
            expected_end_digest,
            settings: Settings {
                scene,
                quality,
                profile,
                width,
                height,
                fit,
                crf,
                fps,
                mode,
                overlay,
                output: crate::hdr::Output::requested(color),
            },
            range,
            replay,
            parent,
        })
    }
}
pub fn list(project: &Project) -> Value {
    let overrides=project.module.scene_adapters.iter().map(|(name,h)|{
        (name,json!({"available":h.available(),"description":h.description,"platforms":h.platforms,"quality":h.qualities,
          "modes":if h.live{vec!["offline","live"]}else{vec!["offline"]},"hdr":h.hdr}))
    }).collect::<BTreeMap<_,_>>();
    json!({"sceneOverrides":overrides,"schema":1,"project":project.name,"engine":project.build,"scenes":project.module.scenes,
        "defaultScene":project.module.default_scene,"quality":project.module.qualities,
        "profiles":["draft","review","master"],"modes":if project.module.live{vec!["offline","live"]}else{vec!["offline"]},"color":{"default":"auto","choices":["auto","hdr","sdr"],"prefer":"pq2020","fallback":"srgb","adapterHdr":project.module.hdr},
        "events":project.module.events,"input":"named scene or --replay PATH",
        "actions":["render","review","verify","status","wait","cancel"]})
}
pub fn parsed(args: Vec<OsString>) -> pico_args::Arguments {
    pico_args::Arguments::from_vec(args)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scene_adapters_are_opt_in_and_enforce_their_own_capabilities() {
        let default = json!({"adapter":["render"],"scenes":["first","next"],"defaultScene":"first","qualities":["low","max"],"live":true,"hdr":false});
        let mut module: Module = serde_json::from_value(default).unwrap();
        module.validate().unwrap();
        let h: SceneHost =
            serde_json::from_value(json!({"adapter":["native"],"qualities":["max"],"hdr":true}))
                .unwrap();
        module.scene_adapters.insert("next".to_owned(), h);
        module.validate().unwrap();
        let mut p = Project {
            module,
            name: "demo".into(),
            root: ".".into(),
            build: "1",
        };
        let parse = |p: &Project, args: &[&str]| {
            Request::parse(p, None, parsed(args.iter().map(OsString::from).collect()))
        };
        assert_eq!(parse(&p, &[]).unwrap().settings.quality, "low");
        assert_eq!(
            parse(&p, &["--scene", "next"]).unwrap().settings.quality,
            "max"
        );
        assert!(parse(&p, &["--scene", "next", "--quality", "low"]).is_err());
        assert!(parse(&p, &["--scene", "next", "--mode", "live"]).is_err());
        assert!(parse(&p, &["--mode", "live"]).is_ok());
        assert_eq!(list(&p)["sceneOverrides"]["next"]["available"], true);
        p.module.scene_adapters.get_mut("next").unwrap().platforms = vec!["missing".into()];
        assert!(parse(&p, &["--scene", "next"]).is_err());
        assert_eq!(list(&p)["sceneOverrides"]["next"]["available"], false);
        p.module.scenes.pop();
        assert!(p.module.validate().is_err());
    }
    #[test]
    fn adapters_declare_hdr_explicitly() {
        let sdr: Module = serde_json::from_value(json!({"adapter":["render"],"scenes":["first"],"defaultScene":"first","qualities":["low"],"hdr":false})).unwrap();
        assert!(!sdr.hdr);
        let error = serde_json::from_value::<Module>(
            json!({"adapter":["render"],"scenes":["first"],"defaultScene":"first","qualities":["low"]}),
        )
        .unwrap_err();
        assert!(error.to_string().contains("missing field `hdr`"));
        let error =
            serde_json::from_value::<SceneHost>(json!({"adapter":["native"],"qualities":["max"]}))
                .unwrap_err();
        assert!(error.to_string().contains("missing field `hdr`"));
    }
    #[test]
    fn settings_without_an_output_are_rejected() {
        let settings = json!({"scene":"first","quality":"low","profile":"draft","width":16,"height":16,
            "fit":"pad","crf":21,"fps":60,"mode":"offline","overlay":null});
        let error = serde_json::from_value::<Settings>(settings).unwrap_err();
        assert!(error.to_string().contains("missing field `output`"));
    }
    #[test]
    fn exact_duration() {
        assert_eq!(milliseconds("3.1").unwrap(), 3100);
        assert_eq!(milliseconds("3.005s").unwrap(), 3005);
        assert_eq!(milliseconds("0001ms").unwrap(), 1);
        assert!(milliseconds("0.00001s").is_err());
        assert!(milliseconds("9999999999999999999").is_err());
    }
}
