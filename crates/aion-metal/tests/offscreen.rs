#![cfg(target_os = "macos")]

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr::NonNull;

const EVERY_WINDOW: u32 = 0;

fn copy_window_list() -> CFRetained<CFArray<CFDictionary<CFString, CFType>>> {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGWindowListCopyWindowInfo(
            option: u32,
            relative_to_window: u32,
        ) -> Option<NonNull<CFArray>>;
    }
    unsafe {
        let raw = CGWindowListCopyWindowInfo(EVERY_WINDOW, 0)
            .expect("the window server lists every window");
        CFRetained::cast_unchecked(CFRetained::from_raw(raw))
    }
}

fn number(window: &CFDictionary<CFString, CFType>, key: &'static str) -> Option<i64> {
    window
        .get(&CFString::from_static_str(key))
        .and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64))
}

fn windows_of(pid: u32) -> Vec<i64> {
    copy_window_list()
        .iter()
        .filter(|w| number(w, "kCGWindowOwnerPID") == Some(i64::from(pid)))
        .map(|w| number(&w, "kCGWindowNumber").unwrap_or(-1))
        .collect()
}

fn build_offscreen_example() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("offscreen");
    let toolchain = [
        "PATH",
        "HOME",
        "RUSTUP_HOME",
        "CARGO_HOME",
        "RUSTUP_TOOLCHAIN",
    ]
    .into_iter()
    .filter_map(|k| std::env::var_os(k).map(|v| (k, v)));
    let built = Command::new(env!("CARGO"))
        .env_clear()
        .envs(toolchain)
        .current_dir(&root)
        .args([
            "build",
            "--locked",
            "--offline",
            "-p",
            "aion-metal",
            "--example",
            "offscreen",
            "--features",
            "offscreen",
            "--target-dir",
        ])
        .arg(&target)
        .status()
        .expect("cargo runs");
    assert!(built.success(), "the offscreen example must build");
    target.join("debug/examples/offscreen")
}

#[test]
fn an_offscreen_build_owns_no_window_through_a_whole_run() {
    let mut run = Command::new(build_offscreen_example())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = run.id();
    let mut resume = run.stdin.take().unwrap();
    let mut steps = Vec::new();
    for step in BufReader::new(run.stdout.take().unwrap()).lines() {
        let step = step.unwrap();
        assert_eq!(windows_of(pid), [] as [i64; 0], "windows after {step}");
        steps.push(step);
        resume.write_all(b"\n").unwrap();
    }
    assert!(run.wait().unwrap().success(), "after {steps:?}");
    assert_eq!(steps, ["opened", "edr", "sdr", "closed"]);
}
