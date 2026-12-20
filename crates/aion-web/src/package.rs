use aion_check::{Build, Finding, scan_build, scan_built, scan_wasm};
use aion_present::display::Settings;
use aion_project::{Project, REPOSITORY};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
#[cfg(test)]
mod tests;
use std::{
    env,
    ffi::OsString,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const USAGE: &str = "aionios web build [--dev] [--project DIR] [--out DIR]";
const TARGET: &str = "wasm32-unknown-unknown";
const INDEX: &str = include_str!("../web/index.html");
const ASSETS: &[(&str, &[u8])] = &[
    ("style.css", include_bytes!("../web/style.css")),
    (
        "aion-web/web/player.mjs",
        include_bytes!("../web/player.mjs"),
    ),
    ("aion-web/web/scene.mjs", include_bytes!("../web/scene.mjs")),
    (
        "aion-web/web/render.mjs",
        include_bytes!("../web/render.mjs"),
    ),
    (
        "aion-web/web/display.mjs",
        include_bytes!("../web/display.mjs"),
    ),
    ("aion-web/web/color.mjs", include_bytes!("../web/color.mjs")),
    (
        "aion-web/web/controls.mjs",
        include_bytes!("../web/controls.mjs"),
    ),
    (
        "aion-input/web/input.mjs",
        include_bytes!("../../aion-input/web/input.mjs"),
    ),
    (
        "aion-color/web/output.mjs",
        include_bytes!("../../aion-color/web/output.mjs"),
    ),
];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Player {
    app_id: String,
    title: String,
    manifest: PathBuf,
    package: String,
    feature: String,
    entry: String,
}

fn name(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

impl Player {
    fn source(&self) -> Result<String> {
        ensure!(
            !self.title.trim().is_empty() && Settings::valid_app_id(&self.app_id),
            "invalid web title or appId"
        );
        ensure!(
            name(&self.package) && name(&self.feature),
            "invalid package or feature"
        );
        let (package, entry) = self
            .entry
            .split_once("::")
            .context("expected a Rust player type including the crate name")?;
        ensure!(
            self.package.replace('-', "_") == package
                && entry.split("::").all(|s| {
                    s.as_bytes()
                        .first()
                        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
                        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                }),
            "invalid web entry for {}",
            self.package
        );
        Ok(format!(
            "#![forbid(unsafe_code)]\naion_web::export!(aion_web::Browser<game::{entry}>);\n"
        ))
    }

    fn html(&self) -> String {
        let title = self
            .title
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        INDEX
            .replace("__AION_APP_ID__", &self.app_id)
            .replace("__AION_TITLE__", &title)
    }

    fn wrapper(&self, root: &Path, work: &Path, pin: &str, build: Build) -> Result<()> {
        let source = self.source()?;
        let manifest = root
            .join(&self.manifest)
            .canonicalize()
            .context("cannot find the scene package manifest")?;
        ensure!(
            manifest.starts_with(root) && manifest.ends_with("Cargo.toml") && manifest.is_file(),
            "web manifest must be a Cargo.toml inside the project"
        );
        let path = manifest.parent().unwrap();
        let lock = path
            .ancestors()
            .take_while(|p| p.starts_with(root))
            .map(|p| p.join("Cargo.lock"))
            .find(|p| p.is_file())
            .context("the scene package needs a Cargo.lock")?;
        let path = serde_json::to_string(path)?;
        let package = &self.package;
        let feature = &self.feature;
        let tools = if build == Build::Dev { ", \"dev\"" } else { "" };
        let cargo = format!(
            r#"[workspace]
[package]
name = "aion-web-game"
version = "0.1.0"
edition = "2024"
publish = false

[lib]
path = "player.rs"
crate-type = ["cdylib"]

[dependencies]
aion-web = {{ git = "{REPOSITORY}", rev = "{pin}" }}
game = {{ package = "{package}", path = {path}, default-features = false, features = ["{feature}"{tools}] }}

[profile.release]
strip = "debuginfo"
"#
        );
        update(&work.join("Cargo.toml"), cargo.as_bytes())?;
        update(&work.join("player.rs"), source.as_bytes())?;
        let base = fs::read(&lock)?;
        let basis = work.join("game.lock");
        if !work.join("Cargo.lock").is_file()
            || fs::read(&basis).ok().as_deref() != Some(base.as_slice())
        {
            fs::write(work.join("Cargo.lock"), &base)?;
            fs::write(basis, &base)?;
        }
        Ok(())
    }
}

fn update(file: &Path, content: &[u8]) -> Result<()> {
    if fs::read(file).ok().as_deref() != Some(content) {
        fs::write(file, content)?;
    }
    Ok(())
}

fn cache(root: &Path, app_id: &str) -> Result<PathBuf> {
    let mut hasher = DefaultHasher::new();
    root.hash(&mut hasher);
    let base = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::home_dir().map(|p| p.join(".cache")))
        .context("cannot find a cache directory")?;
    Ok(base
        .join("aionios/web")
        .join(format!("{app_id}-{:016x}", hasher.finish())))
}

fn compile(work: &Path) -> Result<PathBuf> {
    let target = work.join("target");
    let status = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["build", "--release", "--target", TARGET, "--target-dir"])
        .arg(&target)
        .current_dir(work)
        .status()
        .context("cannot run Cargo to build the web player")?;
    ensure!(
        status.success(),
        "web build failed. The Rust target is installed with `rustup target add {TARGET}`"
    );
    Ok(target.join(TARGET).join("release/aion_web_game.wasm"))
}

fn validate(findings: Vec<Finding>) -> Result<()> {
    if let Some(first) = findings.first() {
        bail!("web player rejected by aion-check. {first}");
    }
    Ok(())
}

fn assemble(player: &Player, module: &Path, dir: &Path, build: Build) -> Result<()> {
    let wasm = dir.join("game.wasm");
    fs::copy(module, &wasm)?;
    validate(scan_wasm(&wasm)?)?;
    validate(scan_build(&wasm, build)?)?;
    for (name, bytes) in ASSETS {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, bytes)?;
    }
    if build == Build::Dev {
        let path = dir.join("aion-web/web/record.mjs");
        fs::write(path, include_bytes!("../web/record.mjs"))?;
    }
    fs::write(dir.join("index.html"), player.html())?;
    validate(scan_built(dir)?)
}

fn owned(dir: &Path, root: &Path) -> Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let path = item.path();
        let relative = path.strip_prefix(root)?;
        let kind = item.file_type()?;
        if kind.is_dir()
            && ASSETS
                .iter()
                .any(|(p, _)| Path::new(p).starts_with(relative))
        {
            owned(&path, root)?;
        } else {
            ensure!(
                kind.is_file()
                    && (relative == Path::new("index.html")
                        || relative == Path::new("game.wasm")
                        || relative == Path::new("aion-web/web/record.mjs")
                        || ASSETS.iter().any(|(p, _)| Path::new(p) == relative)),
                "refusing to replace {}",
                path.display()
            );
        }
    }
    Ok(())
}

fn publish(player: &Player, module: &Path, out: &Path, build: Build) -> Result<()> {
    let parent = out.parent().context("expected a player directory")?;
    let staging = parent.join(format!(".aionios-stage-{}", std::process::id()));
    let previous = parent.join(format!(".aionios-backup-{}", std::process::id()));
    fs::create_dir(&staging)?;
    let result = (|| {
        assemble(player, module, &staging, build)?;
        let replace = out.try_exists()?;
        if replace {
            ensure!(
                !out.is_symlink() && out.is_dir(),
                "output must be a directory"
            );
            if fs::read_dir(out)?.next().is_some() {
                owned(out, out)?;
                ensure!(
                    fs::read_to_string(out.join("index.html"))?
                        .contains(&format!("data-app=\"{}\"", player.app_id))
                        && out.join("game.wasm").is_file(),
                    "output contains a different project"
                );
            }
            ensure!(!previous.try_exists()?, "backup directory already exists");
            fs::rename(out, &previous)?;
        }
        if let Err(error) = fs::rename(&staging, out) {
            if replace {
                fs::rename(&previous, out)?;
            }
            return Err(error.into());
        }
        if replace {
            fs::remove_dir_all(previous)?;
        }
        Ok(())
    })();
    if staging.is_dir() {
        fs::remove_dir_all(staging)?;
    }
    result
}

fn destination(root: &Path, work: &Path, out: &Path) -> Result<PathBuf> {
    let name = out.file_name().context("expected a player directory")?;
    let parent = out.parent().context("expected an output parent")?;
    let existing = parent
        .ancestors()
        .find(|p| p.exists())
        .context("cannot find output parent")?;
    let suffix = parent.strip_prefix(existing)?;
    ensure!(
        suffix
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_))),
        "use an existing directory before navigating to its parent"
    );
    let parent = existing.canonicalize()?.join(suffix);
    let out = parent.join(name);
    ensure!(
        !out.starts_with(root) && !work.starts_with(&out) && !root.starts_with(&out),
        "web output must be outside the game project and distinct from the build directory"
    );
    ensure!(!out.is_symlink(), "output cannot be a symbolic link");
    fs::create_dir_all(&parent)?;
    Ok(out)
}

fn build(start: &Path, out: Option<PathBuf>, pin: &str, kind: Build) -> Result<PathBuf> {
    let project = Project::discover(start, pin)?;
    ensure!(
        pin.len() == 40 && pin.bytes().all(|b| b.is_ascii_hexdigit()),
        "use a pinned Aionios toolchain"
    );
    let player: Player = project.module("web")?;
    let root = project.root.canonicalize()?;
    ensure!(Settings::valid_app_id(&player.app_id), "invalid web appId");
    let work = cache(&root, &player.app_id)?;
    ensure!(
        !work.starts_with(&root),
        "the browser cache must be outside the game project"
    );
    fs::create_dir_all(&work)?;
    let work = work.canonicalize()?;
    ensure!(
        !work.starts_with(&root),
        "the browser cache must be outside the game project"
    );
    let lock = fs::File::create(work.join("build.lock"))?;
    lock.lock()?;
    let out = out.unwrap_or_else(|| work.join(if kind == Build::Dev { "dev" } else { "player" }));
    let out = destination(&root, &work, &env::current_dir()?.join(out))?;
    player.wrapper(&root, &work, pin, kind)?;
    let module = compile(&work)?;
    publish(&player, &module, &out, kind)?;
    Ok(out)
}

fn command(args: Vec<OsString>, pin: &str) -> Result<()> {
    let mut args = args.into_iter();
    let mut start = PathBuf::from(".");
    let mut out = None;
    let mut kind = Build::Production;
    ensure!(args.next().is_some_and(|a| a == "build"), "Usage: {USAGE}");
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--dev") => kind = Build::Dev,
            Some("--project") => start = args.next().context("expected project directory")?.into(),
            Some("--out") => {
                out = Some(PathBuf::from(
                    args.next().context("expected output directory")?,
                ))
            }
            Some(a) if a.starts_with("--project=") => start = a["--project=".len()..].into(),
            Some(a) if a.starts_with("--out=") => out = Some(a["--out=".len()..].into()),
            _ => bail!("Usage: {USAGE}"),
        }
    }
    let dir = build(&start, out, pin, kind)?;
    println!("{}", dir.display());
    Ok(())
}

pub fn run(args: Vec<OsString>, build: &str) -> ExitCode {
    if args.iter().any(|s| s == "-h" || s == "--help") {
        println!(
            "{USAGE}\nPackage the project's portable scene as a static website outside the game repository."
        );
        return ExitCode::SUCCESS;
    }
    match command(args, build) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("aionios web: {error:#}");
            ExitCode::FAILURE
        }
    }
}
