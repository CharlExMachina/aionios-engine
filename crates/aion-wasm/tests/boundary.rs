use aion_wasm::Args;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn args_read_little_endian_fields_in_order() {
    let mut bytes = vec![7u8];
    bytes.extend_from_slice(&40_000u32.to_le_bytes());
    bytes.extend_from_slice(&(-3i32).to_le_bytes());
    bytes.extend_from_slice(&u64::MAX.to_le_bytes());
    bytes.extend_from_slice(&1.5f32.to_le_bytes());
    bytes.extend_from_slice(&(-0.25f64).to_le_bytes());
    bytes.extend_from_slice(b"tail");
    let mut args = Args::new(&bytes);
    assert_eq!(args.u8(), Some(7));
    assert_eq!(args.u32(), Some(40_000));
    assert_eq!(args.i32(), Some(-3));
    assert_eq!(args.u64(), Some(u64::MAX));
    assert_eq!(args.f32(), Some(1.5));
    assert_eq!(args.f64(), Some(-0.25));
    assert_eq!(args.bytes(2), Some(&b"ta"[..]));
    assert_eq!(args.rest(), b"il");
    assert_eq!(args.u32(), None);
    assert_eq!(args.rest(), b"il");
    assert_eq!(args.bytes(2), Some(&b"il"[..]));
    assert_eq!(args.u8(), None);
}

fn build(target: &Path) {
    let toolchain = [
        "PATH",
        "HOME",
        "RUSTUP_HOME",
        "CARGO_HOME",
        "RUSTUP_TOOLCHAIN",
    ]
    .into_iter()
    .filter_map(|k| std::env::var_os(k).map(|v| (k, v)));
    let status = Command::new(env!("CARGO"))
        .env_clear()
        .envs(toolchain)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args([
            "build",
            "--locked",
            "--offline",
            "--target",
            "wasm32-unknown-unknown",
            "-p",
            "aion-session",
            "-p",
            "aion-wasm",
            "--lib",
            "--example",
            "echo",
            "--target-dir",
        ])
        .arg(target)
        .status()
        .expect("cargo runs");
    assert!(
        status.success(),
        "aion-session and aion-wasm must build for wasm32-unknown-unknown; the build needs that Rust target installed"
    );
}

#[test]
fn a_wasm_module_exports_only_the_boundary_and_answers_from_node() {
    let target = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("wasm");
    build(&target);
    let module = target.join("wasm32-unknown-unknown/debug/examples/echo.wasm");
    assert_eq!(aion_check::scan_wasm(&module).unwrap(), []);
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/echo.test.mjs");
    let out = Command::new("node")
        .arg("--test")
        .arg(script)
        .env("AION_WASM_ECHO", &module)
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
