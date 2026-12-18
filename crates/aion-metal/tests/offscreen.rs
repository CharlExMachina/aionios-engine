#![cfg(target_os = "macos")]

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr::NonNull;

const EVERY_WINDOW: u32 = 0;
const NAMED_BY_CARGO: &str = "CARGO_BIN_EXE_offscreen";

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
            "--target-dir",
        ])
        .arg(&target)
        .status()
        .expect("cargo runs");
    assert!(built.success(), "the offscreen example must build");
    target.join("debug/examples/offscreen")
}

#[test]
fn a_cargo_test_run_owns_no_window_through_a_whole_run() {
    let example = build_offscreen_example();
    let mut run = Command::new(&example)
        .env(NAMED_BY_CARGO, &example)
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

#[test]
fn an_offscreen_run_ends_when_its_driver_is_killed() {
    let example = build_offscreen_example();
    let mut driver = Command::new(&example)
        .arg("drive")
        .env(NAMED_BY_CARGO, &example)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _held = driver.stdin.take().unwrap();
    let mut lines = BufReader::new(driver.stdout.take().unwrap()).lines();
    let mut first: Vec<String> = (0..2).map(|_| lines.next().unwrap().unwrap()).collect();
    first.sort();
    assert_eq!(first[1], "opened", "{first:?}");
    let run: u32 = first[0]
        .strip_prefix("driving ")
        .and_then(|pid| pid.parse().ok())
        .unwrap_or_else(|| panic!("{first:?}"));
    assert_eq!(windows_of(run), [] as [i64; 0]);
    driver.kill().unwrap();
    driver.wait().unwrap();
    let after: Vec<String> = lines.map(Result::unwrap).collect();
    assert_eq!(after, [] as [String; 0]);
    let mut stderr = String::new();
    driver
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(
        stderr.contains(&format!("its driver, pid {}, exited", driver.id())),
        "{stderr}"
    );
}

#[test]
fn a_signal_wakes_a_run_blocked_in_the_run_loop_as_one_quit() {
    let example = build_offscreen_example();
    for signal in ["INT", "TERM"] {
        let mut run = Command::new(&example)
            .arg("quit")
            .env(NAMED_BY_CARGO, &example)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(run.stdout.take().unwrap()).lines();
        assert_eq!(lines.next().unwrap().unwrap(), "waiting", "SIG{signal}");
        let sent = Command::new("kill")
            .arg(format!("-{signal}"))
            .arg(run.id().to_string())
            .status()
            .unwrap();
        assert!(sent.success(), "kill -{signal}");
        let after: Vec<String> = lines.map(Result::unwrap).collect();
        assert_eq!(after, ["quit 1"], "SIG{signal}");
        assert!(run.wait().unwrap().success(), "SIG{signal}");
    }
}
