#![cfg(target_os = "macos")]

use aion_check::{Build, scan_build};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const LABEL_CODE: &[&str] = &[
    "10aion_metal5label",
    "LabelState",
    "CATextLayer",
    "preferredFrameSize",
    "removeFromSuperlayer",
];

const OFFSCREEN_CODE: &[&str] = &[
    "CARGO_BIN_EXE_",
    "the Cargo test that started",
    "aion-metal: offscreen run ends",
    "_kqueue",
    "_kevent",
    "the last offscreen frame is still live",
];

fn held(bytes: &[u8], marks: &[&'static str]) -> Vec<&'static str> {
    marks
        .iter()
        .copied()
        .filter(|mark| bytes.windows(mark.len()).any(|w| w == mark.as_bytes()))
        .collect()
}

fn build(dir: &Path, dev: bool) -> PathBuf {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let root = crates.join("..");
    let workspace = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let profile = &workspace[workspace.find("[profile.release]").unwrap()..];
    let profile = profile.split("\n\n").next().unwrap();
    let path = |p: PathBuf| format!("{:?}", p.canonicalize().unwrap());
    fs::create_dir_all(dir).unwrap();
    fs::copy(root.join("Cargo.lock"), dir.join("Cargo.lock")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"label-client\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n\n[features]\ndev = [\"aion-build/dev\"]\n\n[dependencies]\naion-build = {{ path = {} }}\naion-metal = {{ path = {} }}\naion-present = {{ path = {} }}\nanyhow = \"1\"\n\n[[bin]]\nname = \"label\"\npath = {}\n\n{profile}\n",
            path(crates.join("aion-build")),
            path(crates.join("aion-metal")),
            path(crates.join("aion-present")),
            path(crates.join("aion-metal/examples/label.rs")),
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
    cargo.env_clear().envs(toolchain).current_dir(dir).args([
        "build",
        "--offline",
        "--release",
        "--target-dir",
        "target",
    ]);
    if dev {
        cargo.args(["--features", "dev"]);
    }
    assert!(
        cargo.status().expect("cargo runs").success(),
        "the label example must build as an outside client in {}",
        dir.display()
    );
    dir.join("target/release/label")
}

#[test]
fn a_production_window_client_holds_no_label_or_offscreen_code() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("label-client");
    let dev = build(&root.join("dev"), true);
    let bytes = fs::read(&dev).unwrap();
    assert_eq!(
        held(&bytes, LABEL_CODE),
        LABEL_CODE,
        "the dev client shows the label"
    );
    assert_eq!(
        held(&bytes, OFFSCREEN_CODE),
        OFFSCREEN_CODE,
        "the dev client opens offscreen for a Cargo test"
    );
    assert_eq!(scan_build(&dev, Build::Dev).unwrap(), []);
    let production = build(&root.join("production"), false);
    let bytes = fs::read(&production).unwrap();
    assert_eq!(held(&bytes, LABEL_CODE), [] as [&str; 0]);
    assert_eq!(held(&bytes, OFFSCREEN_CODE), [] as [&str; 0]);
    assert_eq!(scan_build(&production, Build::Production).unwrap(), []);
}
