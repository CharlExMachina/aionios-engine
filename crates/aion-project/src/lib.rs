//! Trusted local project discovery shared by development commands. A game can
//! use its previously installed toolchain without modifying PATH for other games.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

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

pub struct Project {
    pub root: PathBuf,
    pub name: String,
    modules: Map<String, Value>,
}

impl Project {
    pub fn discover(start: &Path, build: &str) -> Result<Self> {
        let cwd = fs::canonicalize(start).context("project directory does not exist")?;
        let root = cwd
            .ancestors()
            .find(|dir| dir.join("aionios.json").is_file())
            .context("no aionios.json in this directory or its parents. Use --project DIR")?;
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
        if let Some(pin) = manifest.toolchain {
            select_toolchain(&pin.revision, build)?;
        }
        Ok(Self {
            root: root.to_owned(),
            name: manifest.project,
            modules: manifest.modules,
        })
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

// No implicit download or build. Check the pin before parsing module-specific
// options so an older host can launch a newer project (and vice versa).
fn select_toolchain(pin: &str, build: &str) -> Result<()> {
    ensure!(
        pin.len() == 40 && pin.bytes().all(|c| c.is_ascii_hexdigit()),
        "expected full toolchain git revision"
    );
    if pin == build {
        return Ok(());
    }
    ensure!(
        std::env::var_os("AIONIOS_DISPATCHED").is_none(),
        "installed Aionios revision mismatch. Run the project's tool setup"
    );
    let home = std::env::home_dir().context("cannot locate the installed toolchain")?;
    let program = home
        .join(".local/share/aionios/toolchains")
        .join(pin)
        .join("bin")
        .join(format!("aionios{}", std::env::consts::EXE_SUFFIX));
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
