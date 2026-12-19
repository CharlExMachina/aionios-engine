use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

pub struct Client {
    built: PathBuf,
}

impl Client {
    pub fn bin(&self, name: &str) -> PathBuf {
        self.built.join(name)
    }
}

pub fn client(dev: bool) -> &'static Client {
    static BUILT: [OnceLock<Client>; 2] = [OnceLock::new(), OnceLock::new()];
    BUILT[usize::from(dev)].get_or_init(|| build(dev))
}

fn build(dev: bool) -> Client {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let root = crates.join("..");
    let kind = if dev { "dev" } else { "production" };
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("client");
    let dir = base.join(kind);
    let target = base.join("target").join(kind);
    let workspace = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let profile = &workspace[workspace.find("[profile.release]").unwrap()..];
    let profile = profile.split("\n\n").next().unwrap();
    let path = |p: PathBuf| format!("{:?}", p.canonicalize().unwrap());
    let bin = |name: &str| {
        format!(
            "[[bin]]\nname = \"{name}\"\npath = {}\n",
            path(crates.join(format!("aion-metal/examples/{name}.rs")))
        )
    };
    fs::create_dir_all(&dir).unwrap();
    fs::copy(root.join("Cargo.lock"), dir.join("Cargo.lock")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"window-client\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n\n[features]\ndev = [\"aion-build/dev\"]\n\n[dependencies]\naion-build = {{ path = {} }}\naion-metal = {{ path = {} }}\naion-present = {{ path = {} }}\nanyhow = \"1\"\nlibc = \"0.2\"\n\n{}\n{}\n{profile}\n",
            path(crates.join("aion-build")),
            path(crates.join("aion-metal")),
            path(crates.join("aion-present")),
            bin("label"),
            bin("die"),
        ),
    )
    .unwrap();
    let toolchain = [
        "PATH",
        "HOME",
        "RUSTUP_HOME",
        "CARGO_HOME",
        "RUSTUP_TOOLCHAIN",
    ]
    .into_iter()
    .filter_map(|k| std::env::var_os(k).map(|v| (k, v)));
    let mut cargo = Command::new(env!("CARGO"));
    cargo.env_clear().envs(toolchain).current_dir(&dir).args([
        "build",
        "--offline",
        "--release",
        "--target-dir",
    ]);
    cargo.arg(&target);
    if dev {
        cargo.args(["--features", "dev"]);
    }
    assert!(
        cargo.status().expect("cargo runs").success(),
        "the label and die examples must build as an outside client in {}",
        dir.display()
    );
    Client {
        built: target.join("release"),
    }
}
