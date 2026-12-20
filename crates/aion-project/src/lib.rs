use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const REPOSITORY: &str = "https://github.com/CharlExMachina/aionios-engine.git";
const CLI: &str = "aionios";
const CHECKER: &str = "aion-check";
const CLI_FEATURES: &str = "profile,experiments";
const PACKAGES: [(&str, Option<&str>); 2] =
    [("aionios-cli", Some(CLI_FEATURES)), ("aion-check", None)];
const RUSTUP: &str = "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh";
const NO_PROJECT: &str = "no aionios.json in this directory or its parents. Use --project DIR";

#[derive(Deserialize)]
struct Manifest {
    schema: u32,
    project: String,
    modules: Map<String, Value>,
    toolchain: Option<Toolchain>,
}

#[derive(Deserialize)]
struct Toolchain {
    revision: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Player {
    command: Vec<String>,
}

impl Player {
    pub fn command(&self, root: &Path, action: &str) -> Command {
        let mut child = Command::new(&self.command[0]);
        child.current_dir(root).args(&self.command[1..]).arg(action);
        child
    }
}

pub struct Project {
    pub root: PathBuf,
    pub name: String,
    modules: Map<String, Value>,
}

impl Project {
    pub fn discover(start: &Path, build: &str) -> Result<Self> {
        let root = root(start)?.context(NO_PROJECT)?;
        let manifest = manifest(&root)?;
        if let Some(pin) = &manifest.toolchain {
            select_toolchain(revision(pin)?, build)?;
        }
        Ok(Self {
            root,
            name: manifest.project,
            modules: manifest.modules,
        })
    }

    pub fn player(&self) -> Result<Player> {
        let player: Player = self.module("player")?;
        ensure!(
            player
                .command
                .first()
                .is_some_and(|name| !name.trim().is_empty()),
            "modules.player needs a command"
        );
        Ok(player)
    }

    pub fn module<M: DeserializeOwned>(&self, name: &str) -> Result<M> {
        let module = self
            .modules
            .get(name)
            .filter(|v| !v.is_null())
            .with_context(|| {
                format!(
                    "{name} is disabled in this project. Register modules.{name} in aionios.json"
                )
            })?;
        serde_json::from_value(module.clone()).with_context(|| format!("invalid modules.{name}"))
    }
}

pub fn toolchain_bin(start: &Path) -> Result<PathBuf> {
    let root = root(start)?.context(NO_PROJECT)?;
    let pin = manifest(&root)?.toolchain.with_context(|| {
        format!(
            "{} pins no Aionios revision. Add \"toolchain\": {{\"revision\": \"<40 hex digits>\"}}",
            root.join("aionios.json").display()
        )
    })?;
    Ok(installed(revision(&pin)?, &[CLI, CHECKER])?.join("bin"))
}

pub fn forward(build: &str) -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut start = PathBuf::from(".");
    while let Some(arg) = args.next() {
        if arg == "--project" {
            start = args.next().map_or(start, PathBuf::from);
            break;
        }
        if let Some(dir) = arg.to_str().and_then(|a| a.strip_prefix("--project=")) {
            start = PathBuf::from(dir);
            break;
        }
    }
    let Some(root) = root(&start)? else {
        return Ok(());
    };
    if let Some(pin) = &manifest(&root)?.toolchain {
        select_toolchain(revision(pin)?, build)?;
    }
    Ok(())
}

fn root(start: &Path) -> Result<Option<PathBuf>> {
    let cwd = fs::canonicalize(start).context("project directory does not exist")?;
    Ok(cwd
        .ancestors()
        .find(|dir| dir.join("aionios.json").is_file())
        .map(Path::to_owned))
}

fn manifest(root: &Path) -> Result<Manifest> {
    let path = root.join("aionios.json");
    let file = fs::File::open(&path)?;
    ensure!(
        file.metadata()?.len() <= 32 * 1024 * 1024,
        "oversize project manifest"
    );
    let manifest: Manifest =
        serde_json::from_reader(file).with_context(|| format!("invalid {}", path.display()))?;
    ensure!(
        manifest.schema == 1 && !manifest.project.trim().is_empty(),
        "unsupported aionios.json. Expected schema 1 and a project name"
    );
    Ok(manifest)
}

fn revision(toolchain: &Toolchain) -> Result<&str> {
    let pin = toolchain.revision.as_str();
    ensure!(
        pin.len() == 40 && pin.bytes().all(|c| c.is_ascii_hexdigit()),
        "expected full toolchain git revision"
    );
    Ok(pin)
}

fn select_toolchain(pin: &str, build: &str) -> Result<()> {
    if pin == build {
        return Ok(());
    }
    let dir = installed(pin, &[CLI])?;
    let program = dir.join("bin").join(executable(CLI));
    let current = std::env::current_exe()
        .and_then(fs::canonicalize)
        .context("cannot locate this Aionios executable")?;
    ensure!(
        current != fs::canonicalize(&program)?,
        "{} is Aionios {build}, not the pinned {pin}. Remove {} and run the command again to reinstall the pin",
        program.display(),
        dir.display()
    );
    let mut cmd = Command::new(program);
    cmd.args(std::env::args_os().skip(1));
    #[cfg(unix)]
    return Err(std::os::unix::process::CommandExt::exec(&mut cmd))
        .context("cannot start the installed Aionios revision");
    #[cfg(not(unix))]
    std::process::exit(cmd.status()?.code().unwrap_or(1));
}

fn installed(pin: &str, needed: &[&str]) -> Result<PathBuf> {
    let toolchains = std::env::home_dir()
        .context("cannot locate the home directory that holds the installed toolchains")?
        .join(".local/share/aionios/toolchains");
    let dir = toolchains.join(pin);
    let present = || {
        needed
            .iter()
            .all(|bin| dir.join("bin").join(executable(bin)).is_file())
    };
    if present() {
        return Ok(dir);
    }
    eprintln!(
        "aionios: installing the pinned Aionios {pin} into {}",
        dir.display()
    );
    fs::create_dir_all(&toolchains)
        .with_context(|| format!("cannot create {}", toolchains.display()))?;
    let lock = fs::File::create(toolchains.join(format!("{pin}.lock")))
        .context("cannot create the toolchain install lock")?;
    lock.lock()
        .context("cannot take the toolchain install lock")?;
    if present() {
        return Ok(dir);
    }
    let partial = toolchains.join(format!("{pin}.partial"));
    remove(&partial)?;
    let finished = install(pin, &toolchains, &partial).and_then(|()| {
        remove(&partial.join("target"))?;
        remove(&dir)?;
        fs::rename(&partial, &dir).with_context(|| format!("cannot create {}", dir.display()))
    });
    if finished.is_err() {
        remove(&partial)?;
    }
    finished.map(|()| dir)
}

fn cargo(pin: &str) -> Result<(OsString, Option<PathBuf>)> {
    if let Some(cargo) = std::env::var_os("CARGO") {
        return Ok((cargo, None));
    }
    let search = std::env::var_os("PATH").unwrap_or_default();
    if std::env::split_paths(&search).any(|dir| dir.join(executable("cargo")).is_file()) {
        return Ok(("cargo".into(), None));
    }
    let asked = Command::new("rustup")
        .args(["which", "cargo"])
        .stdin(Stdio::null())
        .output();
    let out = match asked {
        Err(e) if e.kind() == io::ErrorKind::NotFound => bail!(
            "installing Aionios {pin} needs Cargo, which is neither on PATH nor installed through rustup. Install Rust with `{RUSTUP}`, then run this command again"
        ),
        asked => asked.context("cannot run `rustup which cargo`")?,
    };
    ensure!(
        out.status.success(),
        "installing Aionios {pin} needs Cargo, which is not on PATH, and `rustup which cargo` exited with {}. Run `rustup default stable`, then run this command again",
        out.status
    );
    let program = PathBuf::from(
        String::from_utf8(out.stdout)
            .context("rustup printed a cargo path that is not UTF-8")?
            .trim(),
    );
    let dir = program.parent().map(Path::to_owned);
    Ok((program.into(), dir))
}

fn install(pin: &str, toolchains: &Path, root: &Path) -> Result<()> {
    let (cargo, home) = cargo(pin)?;
    let search = std::env::var_os("PATH").unwrap_or_default();
    let search = std::env::join_paths(
        [root.join("bin")]
            .into_iter()
            .chain(home)
            .chain(std::env::split_paths(&search)),
    )
    .context("cannot extend PATH for the toolchain install")?;
    for (package, features) in PACKAGES {
        let mut args: Vec<OsString> = ["install", "--locked", "--git", REPOSITORY, "--rev", pin]
            .into_iter()
            .map(OsString::from)
            .collect();
        args.extend([
            "--root".into(),
            root.into(),
            "--target-dir".into(),
            root.join("target").into(),
        ]);
        if let Some(features) = features {
            args.extend(["--features".into(), features.into()]);
        }
        args.push(package.into());
        let shown = std::iter::once(&cargo)
            .chain(&args)
            .map(|a| a.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ");
        let status = match Command::new(&cargo)
            .args(&args)
            .current_dir(toolchains)
            .env("PATH", &search)
            .stdin(Stdio::null())
            .stdout(io::stderr())
            .status()
        {
            Err(e) if e.kind() == io::ErrorKind::NotFound => bail!(
                "installing Aionios {pin} needs Cargo, and {} was not found. Install Rust with `{RUSTUP}`, then run this command again",
                cargo.to_string_lossy()
            ),
            started => started.with_context(|| format!("cannot run `{shown}`"))?,
        };
        ensure!(
            status.success(),
            "installing Aionios {pin} failed: `{shown}` exited with {status}"
        );
    }
    Ok(())
}

fn remove(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("cannot remove {}", path.display()))
        }
        _ => Ok(()),
    }
}

fn executable(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}
