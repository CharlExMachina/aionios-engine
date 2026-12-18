#![cfg(target_os = "macos")]

mod common;

use aion_check::{Build, scan_build};
use std::fs;
use std::path::{Path, PathBuf};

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
    "the last offscreen frame is still live",
];

const FATAL_CODE: &[&str] = &[
    "aionios-fatal 1",
    "AIONIOS_FATAL_WATCHER",
    "AIONIOS_FATAL_LOG",
    "_kqueue",
    "_kevent",
];

fn held(bytes: &[u8], marks: &[&'static str]) -> Vec<&'static str> {
    marks
        .iter()
        .copied()
        .filter(|mark| bytes.windows(mark.len()).any(|w| w == mark.as_bytes()))
        .collect()
}

fn bundled(binary: &Path, app: &Path, name: &str) -> PathBuf {
    let macos = app.join("Contents/MacOS");
    fs::create_dir_all(&macos).unwrap();
    let exe = macos.join(name);
    fs::copy(binary, &exe).unwrap();
    exe
}

#[test]
fn a_production_window_client_holds_no_label_or_offscreen_code() {
    let dev = common::client(true, "label-code").bin("label");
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
    let production = common::client(false, "label-code").bin("label");
    let bytes = fs::read(&production).unwrap();
    assert_eq!(held(&bytes, LABEL_CODE), [] as [&str; 0]);
    assert_eq!(held(&bytes, OFFSCREEN_CODE), [] as [&str; 0]);
    assert_eq!(scan_build(&production, Build::Production).unwrap(), []);
}

#[test]
fn every_client_carries_the_fatal_path_and_passes_the_player_scan_in_a_bundle() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("client-bundles");
    for (dev, build, names) in [
        (true, Build::Dev, &["label"][..]),
        (false, Build::Production, &["label", "die"][..]),
    ] {
        let built = common::client(dev, "fatal-marks");
        for binary in [built.bin("label"), built.bin("die")] {
            assert_eq!(
                held(&fs::read(&binary).unwrap(), FATAL_CODE),
                FATAL_CODE,
                "{}",
                binary.display()
            );
        }
        for name in names {
            let app = root.join(format!("{build:?}")).join(format!("{name}.app"));
            let exe = bundled(&built.bin(name), &app, name);
            assert_eq!(scan_build(&exe, build).unwrap(), [], "{}", exe.display());
        }
    }
}
