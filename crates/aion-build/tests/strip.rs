use aion_check::{Build, scan_build};
use std::path::{Path, PathBuf};
use std::process::Command;

const WASM: &str = "wasm32-unknown-unknown";

fn build(target: Option<&str>, dev: bool, dir: &Path) -> PathBuf {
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
    cargo
        .env_clear()
        .envs(toolchain)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args([
            "build",
            "--locked",
            "--offline",
            "--release",
            "-p",
            "aion-build",
            "--example",
            "title",
            "--target-dir",
        ])
        .arg(dir);
    if dev {
        cargo.args(["--features", "dev"]);
    }
    if let Some(target) = target {
        cargo.args(["--target", target]);
    }
    let status = cargo.status().expect("cargo runs");
    assert!(
        status.success(),
        "the title example must build for {}; Wasm needs the {WASM} Rust target",
        target.unwrap_or("the host")
    );
    match target {
        Some(target) => dir.join(target).join("release/examples/title.wasm"),
        None => dir.join("release/examples/title"),
    }
}

#[test]
fn dev_builds_carry_every_dev_string_and_production_builds_none() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("strip");
    for target in [None, Some(WASM)] {
        for (dev, kind) in [(true, Build::Dev), (false, Build::Production)] {
            let dir = root.join(if dev { "dev" } else { "production" });
            let artifact = build(target, dev, &dir);
            assert_eq!(
                scan_build(&artifact, kind).unwrap(),
                [],
                "{}",
                artifact.display()
            );
        }
    }
}
