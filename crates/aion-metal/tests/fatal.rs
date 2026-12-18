#![cfg(target_os = "macos")]

mod common;

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};

const LOGS: &str = "Library/Logs/Die";
const KEPT: usize = 5;
const MISSING: &str = "Error: could not load assets/missing.png\n\nCaused by:\n    No such file or directory (os error 2)\n";

struct Ended {
    mode: &'static str,
    signal: Option<&'static str>,
    ending: &'static str,
    code: Option<i32>,
    holds: &'static [&'static str],
}

const ENDINGS: &[Ended] = &[
    Ended {
        mode: "clean",
        signal: None,
        ending: "exit 0",
        code: Some(0),
        holds: &[],
    },
    Ended {
        mode: "error",
        signal: None,
        ending: "exit 1",
        code: Some(1),
        holds: &[MISSING],
    },
    Ended {
        mode: "panic",
        signal: None,
        ending: "exit 101",
        code: Some(101),
        holds: &["the game panicked", "die_armed::main"],
    },
    Ended {
        mode: "caught",
        signal: None,
        ending: "exit 0",
        code: Some(0),
        holds: &["a panic caught on main"],
    },
    Ended {
        mode: "joined",
        signal: None,
        ending: "exit 0",
        code: Some(0),
        holds: &["a panic on a joined worker"],
    },
    Ended {
        mode: "resumed",
        signal: None,
        ending: "exit 101",
        code: Some(101),
        holds: &["a panic resumed from a worker"],
    },
    Ended {
        mode: "printed",
        signal: None,
        ending: "exit 0",
        code: Some(0),
        holds: &["Error: printed by a game that then returns Ok\n"],
    },
    Ended {
        mode: "exit",
        signal: None,
        ending: "exit 3",
        code: Some(3),
        holds: &[],
    },
    Ended {
        mode: "wait",
        signal: Some("TERM"),
        ending: "signal 15",
        code: None,
        holds: &[],
    },
    Ended {
        mode: "wait",
        signal: Some("KILL"),
        ending: "signal 9",
        code: None,
        holds: &[],
    },
];

struct Run {
    pid: u32,
    status: ExitStatus,
    stderr: Vec<u8>,
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("fatal")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn bundled(binary: &Path, home: &Path) -> PathBuf {
    let macos = home.join("Die.app/Contents/MacOS");
    fs::create_dir_all(&macos).unwrap();
    let exe = macos.join("die");
    fs::copy(binary, &exe).unwrap();
    exe
}

fn spawn(exe: &Path, home: &Path, mode: &str, stderr: Stdio, env: &[(&str, OsString)]) -> Child {
    Command::new(exe)
        .arg(mode)
        .env_clear()
        .env("HOME", home)
        .envs(env.iter().cloned())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(stderr)
        .spawn()
        .unwrap()
}

fn waiting(child: &mut Child) -> BufReader<ChildStdout> {
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    stdout.read_line(&mut line).unwrap();
    assert!(line.starts_with("waiting at "), "{line:?}");
    stdout
}

fn kill(child: &Child, signal: &str) {
    let sent = Command::new("kill")
        .arg(format!("-{signal}"))
        .arg(child.id().to_string())
        .status()
        .unwrap();
    assert!(sent.success(), "kill -{signal}");
}

fn finish(mut child: Child, mut stdout: BufReader<ChildStdout>) -> Run {
    let mut rest = Vec::new();
    stdout.read_to_end(&mut rest).unwrap();
    let mut stderr = Vec::new();
    if let Some(mut piped) = child.stderr.take() {
        piped.read_to_end(&mut stderr).unwrap();
    }
    drop(child.stdin.take());
    Run {
        pid: child.id(),
        status: child.wait().unwrap(),
        stderr,
    }
}

fn run(
    exe: &Path,
    home: &Path,
    mode: &str,
    signal: Option<&str>,
    stderr: Stdio,
    env: &[(&str, OsString)],
) -> Run {
    let mut child = spawn(exe, home, mode, stderr, env);
    let stdout = match signal {
        Some(signal) => {
            let stdout = waiting(&mut child);
            kill(&child, signal);
            stdout
        }
        None => BufReader::new(child.stdout.take().unwrap()),
    };
    finish(child, stdout)
}

fn runs(home: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(home.join(LOGS))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn log_of(home: &Path, pid: u32) -> Option<String> {
    let own = format!("-{pid}.log");
    let names: Vec<String> = runs(home)
        .into_iter()
        .filter(|name| name.starts_with("run-") && name.ends_with(&own))
        .collect();
    assert!(names.len() <= 1, "{names:?}");
    names
        .first()
        .map(|name| fs::read_to_string(home.join(LOGS).join(name)).unwrap())
}

fn revision() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(&root)
        .output()
        .ok()
        .filter(|out| out.status.success() && root.join(".git").exists())
        .map_or("unknown".into(), |out| {
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        })
}

fn kinds(test: &str) -> [(&'static str, PathBuf); 2] {
    [
        ("dev", common::client(true, test).bin("die")),
        ("production", common::client(false, test).bin("die")),
    ]
}

#[test]
fn an_armed_bundle_logs_every_ending_with_its_exit_status() {
    let engine = format!("engine: {}", revision());
    for (kind, binary) in kinds("armed") {
        let home = scratch(&format!("armed-{kind}"));
        let exe = bundled(&binary, &home);
        for want in ENDINGS {
            let name = format!("{kind} {} {:?}", want.mode, want.signal);
            let ran = run(&exe, &home, want.mode, want.signal, Stdio::null(), &[]);
            assert_eq!(ran.status.code(), want.code, "{name}");
            assert_eq!(
                ran.status.signal(),
                want.signal.map(|s| if s == "TERM" { 15 } else { 9 }),
                "{name}"
            );
            let log = log_of(&home, ran.pid).unwrap_or_else(|| panic!("{name}: no log"));
            let (header, body) = log.split_once("\n\n").unwrap();
            let lines: Vec<&str> = header.lines().collect();
            assert_eq!(
                lines[..5],
                [
                    "aionios-fatal 1",
                    "app: Die",
                    "executable: ~/Die.app/Contents/MacOS/die",
                    &format!("build: {kind}"),
                    &engine,
                ],
                "{name}: {log}"
            );
            assert!(
                lines[5]
                    .strip_prefix("machine: ")
                    .is_some_and(|model| model.contains("Mac")),
                "{name}: {log}"
            );
            assert!(
                lines[6]
                    .strip_prefix("macos: ")
                    .is_some_and(|v| v.chars().next().is_some_and(|c| c.is_ascii_digit())),
                "{name}: {log}"
            );
            assert!(
                lines[7]
                    .strip_prefix("started: ")
                    .is_some_and(|t| t.len() == 20 && t.ends_with('Z')),
                "{name}: {log}"
            );
            assert_eq!(lines.len(), 8, "{name}: {log}");
            let ended = format!("ended: {}\n", want.ending);
            assert!(body.ends_with(&ended), "{name}: {log}");
            if want.holds.is_empty() {
                assert_eq!(body, ended, "{name}");
            }
            for text in want.holds {
                assert!(body.contains(text), "{name} lacks {text:?}: {log}");
            }
        }
        let left = runs(&home);
        assert!(left.len() <= KEPT + 1, "{left:?}");
        fs::remove_dir_all(&home).unwrap();
    }
}

#[test]
fn a_launch_that_keeps_stderr_or_is_driven_arms_nothing() {
    for (kind, binary) in kinds("unarmed") {
        let home = scratch(&format!("unarmed-{kind}"));
        let exe = bundled(&binary, &home);
        let bare = run(&binary, &home, "error", None, Stdio::piped(), &[]);
        assert_eq!(
            (bare.status.code(), String::from_utf8_lossy(&bare.stderr)),
            (Some(1), MISSING.into()),
            "{kind}"
        );
        let inside = run(&exe, &home, "error", None, Stdio::piped(), &[]);
        assert_eq!(
            (inside.status, inside.stderr),
            (bare.status, bare.stderr),
            "{kind}"
        );
        let silent = run(&binary, &home, "error", None, Stdio::null(), &[]);
        assert_eq!(silent.status.code(), Some(1), "{kind}");
        assert!(!home.join("Library").exists(), "{kind}");
        let named = [("CARGO_BIN_EXE_die", exe.clone().into_os_string())];
        let driven = run(&exe, &home, "error", None, Stdio::null(), &named);
        assert_eq!(driven.status.code(), Some(1), "{kind}");
        match kind {
            "dev" => assert!(!home.join("Library").exists(), "{kind}"),
            _ => assert!(
                log_of(&home, driven.pid)
                    .unwrap()
                    .ends_with(&format!("{MISSING}ended: exit 1\n")),
                "a production build has no Cargo selector, so it arms"
            ),
        }
        fs::remove_dir_all(&home).unwrap();
    }
}

#[test]
fn runs_at_once_keep_their_own_logs_and_a_live_run_is_never_pruned() {
    let binary = common::client(false, "concurrent").bin("die");
    let home = scratch("concurrent");
    let exe = bundled(&binary, &home);
    let dir = home.join(LOGS);
    fs::create_dir_all(&dir).unwrap();
    let newest: Vec<String> = (0..KEPT)
        .map(|n| format!("run-9999-12-31T235959Z-{n}.log"))
        .collect();
    for name in &newest {
        fs::write(dir.join(name), "aionios-fatal 1\n\nended: exit 0\n").unwrap();
    }
    let mut first = spawn(&exe, &home, "wait", Stdio::null(), &[]);
    let first_out = waiting(&mut first);
    let first_pid = first.id();
    assert!(log_of(&home, first_pid).is_some(), "{:?}", runs(&home));
    let second = run(&exe, &home, "error", None, Stdio::null(), &[]);
    assert_eq!(second.status.code(), Some(1));
    let second_log = log_of(&home, second.pid).expect("the second run keeps its own log");
    assert!(
        second_log.ends_with(&format!("{MISSING}ended: exit 1\n")),
        "{second_log}"
    );
    assert!(
        log_of(&home, first_pid).is_some(),
        "the live first run keeps its log: {:?}",
        runs(&home)
    );
    let third = run(&exe, &home, "exit", None, Stdio::null(), &[]);
    assert_eq!(third.status.code(), Some(3));
    assert_eq!(
        log_of(&home, second.pid),
        None,
        "a dead run past the newest is pruned"
    );
    assert!(
        log_of(&home, third.pid)
            .unwrap()
            .ends_with("ended: exit 3\n")
    );
    kill(&first, "TERM");
    let ended = finish(first, first_out);
    assert_eq!(ended.status.signal(), Some(15));
    let first_log = log_of(&home, first_pid).expect("the first run kept its log");
    assert!(
        first_log.starts_with("aionios-fatal 1\napp: Die\n"),
        "{first_log}"
    );
    assert!(first_log.ends_with("\n\nended: signal 15\n"), "{first_log}");
    let left = runs(&home);
    for name in &newest {
        assert!(left.contains(name), "{left:?}");
    }
    assert_eq!(left.len(), KEPT + 2, "{left:?}");
    fs::remove_dir_all(&home).unwrap();
}
