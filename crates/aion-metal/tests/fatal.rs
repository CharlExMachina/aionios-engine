#![cfg(target_os = "macos")]

mod common;

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};

const LOGS: &str = "Library/Logs/Die";
const KEPT: usize = 5;
const CAP: usize = 256 * 1024;
const WATCHER: &str = "AIONIOS_FATAL_WATCHER";
const ALERT: &str = "AIONIOS_FATAL_ALERT";
const MISSING: &str = "Error: could not load assets/missing.png\n\nCaused by:\n    No such file or directory (os error 2)\n";
const EMPTIED_AFTER: usize = 192 * 1024;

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
    stdout: Vec<u8>,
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
        .args(mode.split(' '))
        .env_clear()
        .env("HOME", home)
        .env("TMPDIR", home.join("tmp"))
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
    send(child.id(), signal);
}

fn send(pid: u32, signal: &str) {
    let sent = Command::new("kill")
        .arg(format!("-{signal}"))
        .arg(pid.to_string())
        .status()
        .unwrap();
    assert!(sent.success(), "kill -{signal} {pid}");
}

#[derive(Debug)]
struct Process {
    pid: u32,
    ppid: u32,
    stat: String,
    command: String,
}

fn processes() -> Vec<Process> {
    let listed = Command::new("ps")
        .args(["-axww", "-o", "pid=,ppid=,stat=,command="])
        .output()
        .unwrap();
    assert!(listed.status.success(), "{listed:?}");
    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter_map(|line| {
            let (pid, rest) = line.trim_start().split_once(' ')?;
            let (ppid, rest) = rest.trim_start().split_once(' ')?;
            let (stat, command) = rest.trim_start().split_once(' ').unwrap_or((rest, ""));
            Some(Process {
                pid: pid.parse().ok()?,
                ppid: ppid.parse().ok()?,
                stat: stat.to_string(),
                command: command.trim().to_string(),
            })
        })
        .collect()
}

fn children(pid: u32) -> Vec<Process> {
    processes()
        .into_iter()
        .filter(|process| process.ppid == pid)
        .collect()
}

fn watchers(exe: &Path) -> Vec<Process> {
    let exe = exe.display().to_string();
    processes()
        .into_iter()
        .filter(|process| process.command == exe)
        .collect()
}

fn the_watcher(exe: &Path) -> Process {
    let mut found = watchers(exe);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn descriptor(pid: u32, fd: u32) -> String {
    let listed = Command::new("lsof")
        .args(["-a", "-p", &pid.to_string(), "-d", &fd.to_string(), "-Fn"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .find_map(|line| line.strip_prefix('n'))
        .unwrap_or_default()
        .to_string()
}

fn watch_for_exit(pid: u32) -> Option<OwnedFd> {
    let change = libc::kevent {
        ident: pid as libc::uintptr_t,
        filter: libc::EVFILT_PROC,
        flags: libc::EV_ADD | libc::EV_ONESHOT,
        fflags: libc::NOTE_EXIT,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    let (queue, added) = unsafe {
        let raw = libc::kqueue();
        assert!(raw >= 0, "{}", io::Error::last_os_error());
        let queue = OwnedFd::from_raw_fd(raw);
        let added = libc::kevent(
            queue.as_raw_fd(),
            &change,
            1,
            std::ptr::null_mut(),
            0,
            std::ptr::null(),
        );
        (queue, added)
    };
    if added == 0 {
        return Some(queue);
    }
    assert_eq!(
        io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH),
        "{pid}"
    );
    None
}

fn block_until_exit(queue: Option<OwnedFd>) {
    let Some(queue) = queue else {
        return;
    };
    let mut event = libc::kevent {
        ident: 0,
        filter: 0,
        flags: 0,
        fflags: 0,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    loop {
        let got = unsafe {
            libc::kevent(
                queue.as_raw_fd(),
                std::ptr::null(),
                0,
                &mut event,
                1,
                std::ptr::null(),
            )
        };
        if got == 1 {
            return;
        }
        assert_eq!(
            io::Error::last_os_error().kind(),
            io::ErrorKind::Interrupted
        );
    }
}

fn without_thread_ids(text: &[u8]) -> String {
    let text = String::from_utf8_lossy(text);
    let mut out = String::new();
    let mut rest = text.as_ref();
    while let Some(at) = rest.find("' (") {
        out.push_str(&rest[..at + 1]);
        rest = &rest[at + 1..];
        let digits = rest[2..].bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && rest[2 + digits..].starts_with(')') {
            rest = &rest[3 + digits..];
        }
    }
    out.push_str(rest);
    out
}

struct Unfinished(Option<Child>);

impl Unfinished {
    fn child(&mut self) -> &mut Child {
        self.0.as_mut().unwrap()
    }

    fn finished(mut self) -> Child {
        self.0.take().unwrap()
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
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
        stdout: rest,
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
fn a_bundle_launched_through_an_alias_logs_its_run() {
    let binary = common::client(false, "aliased").bin("die");
    let home = scratch("aliased");
    let exe = bundled(&binary, &home);
    let link = home.join("link");
    std::os::unix::fs::symlink(exe.parent().unwrap(), &link).unwrap();
    let shortcut = home.join("shortcut");
    std::os::unix::fs::symlink(&exe, &shortcut).unwrap();
    let cased = home.join("die.app/contents/macos/die");
    assert_eq!(cased.exists(), home.join("DIE.APP").exists());
    let aliases = [link.join("die"), shortcut, cased];
    for alias in aliases.iter().filter(|alias| alias.exists()) {
        let name = alias.display();
        let ran = run(alias, &home, "error", None, Stdio::null(), &[]);
        assert_eq!(ran.status.code(), Some(1), "{name}");
        let log = log_of(&home, ran.pid).unwrap_or_else(|| panic!("{name}: no log"));
        let (header, body) = log.split_once("\n\n").unwrap();
        assert!(
            header.starts_with(
                "aionios-fatal 1\napp: Die\nexecutable: ~/Die.app/Contents/MacOS/die\n"
            ),
            "{name}: {log}"
        );
        assert_eq!(body, format!("{MISSING}ended: exit 1\n"), "{name}");
    }
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn the_fixture_exits_0_when_its_readers_are_gone() {
    let binary = common::client(false, "unread").bin("die");
    let home = scratch("unread");
    let exe = bundled(&binary, &home);
    let gone = || {
        let (reader, writer) = io::pipe().unwrap();
        drop(reader);
        Stdio::from(writer)
    };
    for mode in [
        "later clean",
        "later caught",
        "later printed",
        "wait",
        "chorus",
        "flood",
    ] {
        let status = Command::new(&exe)
            .args(mode.split(' '))
            .env_clear()
            .env("HOME", &home)
            .stdin(Stdio::null())
            .stdout(gone())
            .stderr(gone())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0), "{mode}");
    }
    let mut unsent = Command::new(&exe)
        .arg("chorus")
        .env_clear()
        .env("HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(gone())
        .spawn()
        .unwrap();
    let ready = waiting(&mut unsent);
    let ended = finish(unsent, ready);
    assert_eq!(
        (ended.status.code(), ended.stdout, ended.stderr),
        (Some(0), Vec::new(), Vec::new()),
        "a chorus whose go never came"
    );
    assert!(!home.join(LOGS).exists());
    fs::remove_dir_all(&home).unwrap();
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
    let foreign = "run-01.log";
    fs::write(dir.join(foreign), "another logger\n").unwrap();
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
    assert_eq!(
        fs::read_to_string(dir.join(foreign)).unwrap(),
        "another logger\n"
    );
    assert_eq!(left.len(), KEPT + 3, "{left:?}");
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_stale_marker_is_cleared_and_a_watcher_whose_game_is_gone_starts_none() {
    let binary = common::client(false, "roles").bin("die");
    let home = scratch("roles");
    let exe = bundled(&binary, &home);
    let own = format!("{}:1:log:instance", std::process::id());
    for stale in ["1", "garbage", "1:1:player:instance", own.as_str()] {
        let marked = [(WATCHER, OsString::from(stale))];
        let armed = run(&exe, &home, "marker", None, Stdio::null(), &marked);
        assert_eq!(
            (armed.status.code(), String::from_utf8_lossy(&armed.stdout)),
            (Some(3), "absent\n".into()),
            "{stale}"
        );
        assert!(
            log_of(&home, armed.pid)
                .unwrap_or_else(|| panic!("{stale}: no log"))
                .ends_with("\n\nended: exit 3\n"),
            "{stale}"
        );
        let bare = run(&binary, &home, "marker", None, Stdio::piped(), &marked);
        assert_eq!(
            (
                bare.status.code(),
                String::from_utf8_lossy(&bare.stdout),
                bare.stderr
            ),
            (Some(3), "absent\n".into(), Vec::new()),
            "{stale}"
        );
    }
    fs::remove_dir_all(&home).unwrap();
    let home = scratch("roles");
    let exe = bundled(&binary, &home);
    let (mut ready, signal) = std::io::pipe().unwrap();
    let pipe = File::from(signal.as_fd().try_clone_to_owned().unwrap())
        .metadata()
        .unwrap()
        .ino();
    let mut ended = Command::new("/usr/bin/true").spawn().unwrap();
    let gone = ended.id();
    assert!(ended.wait().unwrap().success());
    let orphan = Command::new(&exe)
        .arg("marker")
        .env_clear()
        .env("HOME", &home)
        .env(WATCHER, format!("{gone}:{pipe}:log:instance"))
        .stdin(signal)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .unwrap();
    let mut signalled = Vec::new();
    ready.read_to_end(&mut signalled).unwrap();
    assert_eq!(
        (orphan.status.code(), orphan.stdout, signalled),
        (Some(0), Vec::new(), Vec::new())
    );
    assert!(!home.join("Library").exists());
    fs::remove_dir_all(&home).unwrap();
}

fn addressed(exe: &Path, launched: i64, log: &Path) -> String {
    let found = fs::metadata(exe).unwrap();
    format!(
        "aionios-fatal-alert 1\n{launched:010}\n{}:{}\nDie stopped because of an error\0{}\0{MISSING}",
        found.dev(),
        found.ino(),
        log.display()
    )
}

#[test]
fn a_handed_alert_is_claimed_once_by_its_recipient_and_any_other_value_lets_the_game_run() {
    let binary = common::client(false, "handed").bin("die");
    let home = scratch("handed");
    let exe = bundled(&binary, &home);
    let log = home.join(LOGS).join("run-2026-12-18T180116Z-4821.log");
    let named = |n: u128| home.join(format!("aionios-alert-{n:032x}"));
    let claim = named(u128::from(std::process::id()));
    let engine = addressed(&exe, 4821, &log);
    let left = |claim: &Path| {
        [
            (ALERT, claim.into()),
            (
                WATCHER,
                format!("{}:1:player:instance", std::process::id()).into(),
            ),
            ("AIONIOS_FATAL_LOG", log.clone().into()),
        ]
    };
    for env in [&left(&claim)[..1], &left(&claim)] {
        fs::write(&claim, &engine).unwrap();
        let handed = run(&exe, &home, "marker", None, Stdio::null(), env);
        assert_eq!(
            (
                handed.status.code(),
                String::from_utf8_lossy(&handed.stdout)
            ),
            (Some(0), "".into()),
            "{env:?}"
        );
        assert!(!claim.exists(), "{env:?}");
        assert!(!home.join("Library").exists(), "{env:?}");
    }
    let foreign = named(u128::MAX - u128::from(std::process::id()));
    fs::write(&foreign, "another program's\0file\0with fields").unwrap();
    let elsewhere = named(u128::MAX / 2);
    fs::write(&elsewhere, addressed(&binary, 4821, &log)).unwrap();
    let unaddressed = named(u128::MAX / 3);
    fs::write(
        &unaddressed,
        format!("aionios-fatal-alert 1\nDie stopped because of an error\0\0{MISSING}"),
    )
    .unwrap();
    for stale in [
        &claim,
        &foreign,
        &elsewhere,
        &unaddressed,
        Path::new("garbage"),
        Path::new(""),
    ] {
        let ran = run(
            &exe,
            &home,
            "marker",
            None,
            Stdio::null(),
            &left(stale)[..1],
        );
        assert_eq!(
            (ran.status.code(), String::from_utf8_lossy(&ran.stdout)),
            (Some(3), "absent\n".into()),
            "{stale:?}"
        );
        assert!(
            log_of(&home, ran.pid)
                .unwrap_or_else(|| panic!("{stale:?}: no log"))
                .ends_with("\n\nended: exit 3\n"),
            "{stale:?}"
        );
    }
    fs::write(&claim, &engine).unwrap();
    for stale in [&claim, &foreign, Path::new("garbage"), Path::new("")] {
        let bare = run(
            &binary,
            &home,
            "marker",
            None,
            Stdio::piped(),
            &left(stale)[..1],
        );
        assert_eq!(
            (
                bare.status.code(),
                String::from_utf8_lossy(&bare.stdout),
                bare.stderr
            ),
            (Some(3), "absent\n".into(), Vec::new()),
            "{stale:?}"
        );
    }
    assert_eq!(fs::read_to_string(&claim).unwrap(), engine);
    assert_eq!(
        fs::read_to_string(&elsewhere).unwrap(),
        addressed(&binary, 4821, &log)
    );
    assert_eq!(
        fs::read_to_string(&foreign).unwrap(),
        "another program's\0file\0with fields"
    );
    fs::remove_dir_all(&home).unwrap();
}

fn environment(pid: u32) -> Vec<String> {
    let listed = Command::new("ps")
        .args(["-E", "-ww", "-o", "command=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    assert!(listed.status.success(), "{listed:?}");
    String::from_utf8_lossy(&listed.stdout)
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

#[test]
fn a_run_that_refused_its_claim_starts_a_watcher_that_skips_the_instance() {
    let binary = common::client(false, "refused").bin("die");
    let home = scratch("refused");
    let exe = bundled(&binary, &home);
    let log = home.join(LOGS).join("run-2026-12-18T180116Z-4821.log");
    let named = |n: u128| home.join(format!("aionios-alert-{n:032x}"));
    let elsewhere = named(u128::from(std::process::id()));
    fs::write(&elsewhere, addressed(&binary, 4821, &log)).unwrap();
    let swept = named(u128::MAX / 2);
    let copied = OsString::from(format!("{}:1:player:instance", std::process::id()));
    let cases = [
        (None, "instance"),
        (Some(elsewhere.as_path()), "applet"),
        (Some(swept.as_path()), "applet"),
        (Some(Path::new("garbage")), "applet"),
    ];
    for (inherited, (alert, first)) in [true, false]
        .into_iter()
        .flat_map(|inherited| cases.map(|case| (inherited, case)))
    {
        let mut env: Vec<_> = inherited
            .then(|| (WATCHER, copied.clone()))
            .into_iter()
            .collect();
        env.extend(alert.map(|alert| (ALERT, alert.into())));
        let mut game = Unfinished(Some(spawn(&exe, &home, "later exit", Stdio::null(), &env)));
        let stdout = waiting(game.child());
        let watcher = the_watcher(&exe);
        let marked = format!("{WATCHER}={}:", game.child().id());
        let found: Vec<String> = environment(watcher.pid)
            .into_iter()
            .filter(|variable| variable.starts_with(&marked))
            .collect();
        assert_eq!(found.len(), 1, "{alert:?}: {found:?}");
        assert!(
            found[0].ends_with(&format!(":log:{first}")),
            "{alert:?}: {found:?}"
        );
        drop(game.child().stdin.take());
        let ran = finish(game.finished(), stdout);
        assert_eq!(ran.status.code(), Some(3), "{alert:?}");
        assert!(
            log_of(&home, ran.pid)
                .unwrap_or_else(|| panic!("{alert:?}: no log"))
                .ends_with("\n\nended: exit 3\n"),
            "{alert:?}"
        );
    }
    assert_eq!(
        fs::read_to_string(&elsewhere).unwrap(),
        addressed(&binary, 4821, &log)
    );
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_start_sweeps_the_hand_offs_whose_watcher_and_launch_are_gone() {
    let binary = common::client(false, "swept").bin("die");
    let home = scratch("swept");
    let exe = bundled(&binary, &home);
    let log = home.join(LOGS).join("run-2026-12-18T180116Z-4821.log");
    let tmp = home.join("tmp");
    fs::create_dir(&tmp).unwrap();
    let pid = std::process::id();
    let named = |prefix: &str, n: u32| tmp.join(format!("{prefix}{:032x}", u128::from(n)));
    let abandoned = named("aionios-alert-", pid);
    let held = named("aionios-alert-", pid + 1);
    let running = named("aionios-alert-", pid + 2);
    fs::write(&abandoned, addressed(&exe, 0, &log)).unwrap();
    fs::write(&held, addressed(&exe, 0, &log)).unwrap();
    fs::write(&running, addressed(&exe, pid.into(), &log)).unwrap();
    let holder = File::open(&held).unwrap();
    holder.try_lock().unwrap();
    let stage = named("aionios-notice-", pid);
    fs::create_dir_all(stage.join("Die.app/Contents")).unwrap();
    let owner = PathBuf::from(format!("{}.owner", stage.display()));
    fs::write(
        &owner,
        format!("aionios-fatal-notice 1\n{:010}\n", i32::MAX),
    )
    .unwrap();
    let bare = run(&binary, &home, "exit", None, Stdio::piped(), &[]);
    assert_eq!(bare.status.code(), Some(3));
    for kept in [&abandoned, &held, &running, &stage, &owner] {
        assert!(
            kept.exists(),
            "a run that arms nothing sweeps nothing: {kept:?}"
        );
    }
    let ran = run(&exe, &home, "exit", None, Stdio::null(), &[]);
    assert_eq!(ran.status.code(), Some(3));
    for gone in [&abandoned, &stage, &owner] {
        assert!(!gone.exists(), "{gone:?}");
    }
    for kept in [&held, &running] {
        assert_eq!(
            fs::read_to_string(kept).unwrap(),
            addressed(&exe, if kept == &held { 0 } else { pid.into() }, &log),
            "{kept:?}"
        );
    }
    holder.unlock().unwrap();
    let again = run(&exe, &home, "exit", None, Stdio::null(), &[]);
    assert_eq!(again.status.code(), Some(3));
    assert!(!held.exists());
    assert!(running.exists());
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_descendant_that_outlives_the_game_never_changes_its_published_log() {
    let binary = common::client(false, "descendant").bin("die");
    let home = scratch("descendant");
    let exe = bundled(&binary, &home);
    let (mut gate, theirs) = UnixStream::pair().unwrap();
    let mut game = Command::new(&exe)
        .arg("leave")
        .env_clear()
        .env("HOME", &home)
        .env("TMPDIR", home.join("tmp"))
        .stdin(OwnedFd::from(theirs))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = Vec::new();
    game.stdout.take().unwrap().read_to_end(&mut out).unwrap();
    assert_eq!(game.wait().unwrap().code(), Some(3));
    let published = log_of(&home, game.id()).expect("the game left a log");
    assert!(published.len() <= CAP, "{}", published.len());
    let (header, body) = published.split_once("\n\n").unwrap();
    assert!(
        header.starts_with("aionios-fatal 1\napp: Die\n"),
        "{header}"
    );
    let (marker, rest) = body.split_once('\n').unwrap();
    assert!(
        marker.starts_with('[') && marker.ends_with(" bytes cut]"),
        "{marker}"
    );
    let fragment = rest
        .strip_suffix("\nended: exit 3\n")
        .expect("the ending closes the published log");
    assert!(fragment.len() > CAP - 4096 - 64, "{}", fragment.len());
    assert!(
        fragment.bytes().all(|b| b == b'x'),
        "a fragment of the error line"
    );
    gate.write_all(b"\n").unwrap();
    let mut done = String::new();
    gate.read_to_string(&mut done).unwrap();
    assert_eq!(done, "done\n", "the descendant wrote after the ending");
    assert_eq!(log_of(&home, game.id()).unwrap(), published);
    assert_eq!(runs(&home).len(), 1, "{:?}", runs(&home));
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn an_armed_game_has_no_child_and_a_killed_watcher_leaves_none_under_it() {
    let binary = common::client(false, "unparented").bin("die");
    let home = scratch("unparented");
    let exe = bundled(&binary, &home);
    let mut game = spawn(&exe, &home, "wait", Stdio::null(), &[]);
    let stdout = waiting(&mut game);
    let pid = game.id();
    assert!(children(pid).is_empty(), "{:?}", children(pid));
    let watcher = the_watcher(&exe);
    assert_eq!(watcher.ppid, 1, "{watcher:?}");
    let exit = watch_for_exit(watcher.pid);
    assert!(exit.is_some(), "{watcher:?}");
    send(watcher.pid, "KILL");
    block_until_exit(exit);
    assert!(children(pid).is_empty(), "{:?}", children(pid));
    let left: Vec<Process> = processes()
        .into_iter()
        .filter(|process| process.pid == watcher.pid && process.ppid != 1)
        .collect();
    assert!(left.is_empty(), "{left:?}");
    let alive: Vec<Process> = processes()
        .into_iter()
        .filter(|process| process.pid == pid && !process.stat.starts_with('Z'))
        .collect();
    assert_eq!(alive.len(), 1, "the game runs on: {alive:?}");
    drop(game.stdin.take());
    let ended = finish(game, stdout);
    assert_eq!(ended.status.code(), Some(0));
    let log = log_of(&home, pid).unwrap();
    assert!(log.starts_with("aionios-fatal 1\napp: Die\n"), "{log}");
    assert!(!log.contains("ended:"), "{log}");
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_watcher_that_cannot_be_spawned_leaves_the_game_its_own_run() {
    let binary = common::client(false, "unspawned").bin("die");
    let home = scratch("unspawned");
    let exe = bundled(&binary, &home);
    let failed = format!(
        "aionios-fatal 1: no watcher, so no ending follows: {}\n",
        io::Error::from_raw_os_error(libc::EAGAIN)
    );
    let limited = |mode: &str| {
        Command::new("/bin/sh")
            .args(["-c", "ulimit -u 1; exec \"$0\" \"$@\""])
            .arg(&exe)
            .arg(mode)
            .env_clear()
            .env("HOME", &home)
            .env("TMPDIR", home.join("tmp"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    };
    let mut game = limited("wait");
    let stdout = waiting(&mut game);
    let pid = game.id();
    assert!(children(pid).is_empty(), "{:?}", children(pid));
    assert!(watchers(&exe).is_empty(), "{:?}", watchers(&exe));
    drop(game.stdin.take());
    let ended = finish(game, stdout);
    assert_eq!(ended.status.code(), Some(0));
    let log = log_of(&home, pid).unwrap();
    assert_eq!(log.split_once("\n\n").unwrap().1, failed, "{log}");
    for (mode, code, body) in [
        ("exit", 3, failed.clone()),
        ("error", 1, format!("{failed}{MISSING}")),
    ] {
        let mut game = limited(mode);
        let stdout = BufReader::new(game.stdout.take().unwrap());
        let ended = finish(game, stdout);
        assert_eq!(ended.status.code(), Some(code), "{mode}");
        let log = log_of(&home, ended.pid).unwrap();
        assert_eq!(log.split_once("\n\n").unwrap().1, body, "{mode}: {log}");
    }
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_launcher_keeps_its_stream_unchanged_and_the_engine_keeps_a_record() {
    for (kind, binary) in kinds("launcher") {
        let home = scratch(&format!("launcher-{kind}"));
        let exe = bundled(&binary, &home);
        fs::write(home.join("Die.app/Contents/Info.plist"), "<plist/>").unwrap();
        for (mode, signal, ending) in [
            ("clean", None, "exit 0"),
            ("caught", None, "exit 0"),
            ("printed", None, "exit 0"),
            ("wait", Some("KILL"), "signal 9"),
            ("wait", Some("TERM"), "signal 15"),
        ] {
            let name = format!("{kind} {mode} {signal:?}");
            let bare = run(&binary, &home, mode, signal, Stdio::piped(), &[]);
            let args = match signal {
                Some(_) => mode.to_string(),
                None => format!("later {mode}"),
            };
            let mut game = Unfinished(Some(spawn(&exe, &home, &args, Stdio::piped(), &[])));
            let stdout = waiting(game.child());
            let watcher = the_watcher(&exe);
            assert_eq!(watcher.ppid, 1, "{name}: {watcher:?}");
            assert_eq!(descriptor(watcher.pid, 1), "/dev/null", "{name}");
            assert_eq!(descriptor(watcher.pid, 2), "/dev/null", "{name}");
            let exit = watch_for_exit(watcher.pid);
            assert!(exit.is_some(), "{name}");
            match signal {
                Some(signal) => kill(game.child(), signal),
                None => drop(game.child().stdin.take()),
            }
            let ran = finish(game.finished(), stdout);
            block_until_exit(exit);
            assert_eq!(ran.status.code(), bare.status.code(), "{name}");
            assert_eq!(ran.status.signal(), bare.status.signal(), "{name}");
            assert_eq!(
                without_thread_ids(&ran.stderr),
                without_thread_ids(&bare.stderr),
                "{name}: the launcher's bytes"
            );
            let log = log_of(&home, ran.pid).unwrap_or_else(|| panic!("{name}: no log"));
            let (header, body) = log.split_once("\n\n").unwrap();
            assert!(
                header.starts_with("aionios-fatal 1\napp: Die\n"),
                "{name}: {log}"
            );
            assert_eq!(header.lines().count(), 8, "{name}: {log}");
            let ended = format!("ended: {ending}\n");
            let launched = String::from_utf8_lossy(&ran.stderr);
            let rest = body.strip_prefix(launched.as_ref()).unwrap_or_else(|| {
                panic!("{name}: the log starts with the launcher's bytes: {log}")
            });
            match mode {
                "caught" => {
                    assert!(launched.contains("a panic caught on main\n"), "{name}");
                    assert!(
                        !rest.contains("a panic caught on main"),
                        "{name}: the message is kept once: {log}"
                    );
                    assert!(rest.contains("die_launcher::main"), "{name}: {log}");
                    assert!(rest.ends_with(&ended), "{name}: {log}");
                }
                _ => assert_eq!(rest, ended, "{name}: {log}"),
            }
        }
        assert!(runs(&home).len() <= KEPT + 1, "{:?}", runs(&home));
        fs::remove_dir_all(&home).unwrap();
    }
}

#[test]
fn a_launcher_whose_reader_is_gone_still_leaves_the_panic_message_once_in_the_log() {
    for (kind, binary) in kinds("unheard") {
        let home = scratch(&format!("unheard-{kind}"));
        let exe = bundled(&binary, &home);
        fs::write(home.join("Die.app/Contents/Info.plist"), "<plist/>").unwrap();
        let (reader, writer) = io::pipe().unwrap();
        drop(reader);
        let mut game = Unfinished(Some(spawn(
            &exe,
            &home,
            "later caught",
            Stdio::from(writer),
            &[],
        )));
        let stdout = waiting(game.child());
        let exit = watch_for_exit(the_watcher(&exe).pid);
        assert!(exit.is_some(), "{kind}");
        drop(game.child().stdin.take());
        let ran = finish(game.finished(), stdout);
        block_until_exit(exit);
        assert_eq!(ran.status.code(), Some(0), "{kind}");
        let log = log_of(&home, ran.pid).unwrap_or_else(|| panic!("{kind}: no log"));
        let body = log.split_once("\n\n").unwrap().1;
        assert_eq!(
            body.matches("a panic caught on main").count(),
            1,
            "{kind}: the message is kept once: {log}"
        );
        assert!(body.contains("die_unheard::main"), "{kind}: {log}");
        assert!(body.ends_with("ended: exit 0\n"), "{kind}: {log}");
        fs::remove_dir_all(&home).unwrap();
    }
}

fn chorus() -> String {
    let mut sung = String::new();
    for line in 0..25 {
        for voice in 0..4 {
            sung.push_str(&format!("voice {voice} line {line}\n"));
        }
    }
    format!("{sung}a vectored line\na signal handler wrote this line\n{MISSING}")
}

fn drain(game: &mut Unfinished) -> std::thread::JoinHandle<Vec<u8>> {
    let mut stderr = game.child().stderr.take().unwrap();
    std::thread::spawn(move || {
        let mut got = Vec::new();
        stderr.read_to_end(&mut got).unwrap();
        got
    })
}

fn released(mut game: Unfinished, stdout: BufReader<ChildStdout>) -> Run {
    drop(game.child().stdin.take());
    finish(game.finished(), stdout)
}

fn sing(mut game: Unfinished, stdout: BufReader<ChildStdout>) -> Run {
    let mut go = game.child().stdin.take().unwrap();
    go.write_all(b"g").unwrap();
    drop(go);
    finish(game.finished(), stdout)
}

#[test]
fn a_launcher_gets_every_byte_and_the_log_keeps_them_while_the_watcher_is_gone() {
    for (kind, binary) in kinds("chorus") {
        let home = scratch(&format!("chorus-{kind}"));
        let exe = bundled(&binary, &home);
        fs::write(home.join("Die.app/Contents/Info.plist"), "<plist/>").unwrap();
        let mut bare = Unfinished(Some(spawn(&binary, &home, "chorus", Stdio::piped(), &[])));
        let stdout = waiting(bare.child());
        let bare = sing(bare, stdout);
        assert_eq!(
            (bare.status.code(), String::from_utf8_lossy(&bare.stderr)),
            (Some(1), chorus().into()),
            "{kind}"
        );
        let mut game = Unfinished(Some(spawn(&exe, &home, "chorus", Stdio::piped(), &[])));
        let stdout = waiting(game.child());
        let watcher = the_watcher(&exe);
        let exit = watch_for_exit(watcher.pid);
        assert!(exit.is_some(), "{kind}: {watcher:?}");
        send(watcher.pid, "KILL");
        block_until_exit(exit);
        let ran = sing(game, stdout);
        assert_eq!(ran.status.code(), Some(1), "{kind}");
        assert_eq!(ran.stderr, bare.stderr, "{kind}: the launcher's bytes");
        let log = log_of(&home, ran.pid).unwrap_or_else(|| panic!("{kind}: no log"));
        let (header, body) = log.split_once("\n\n").unwrap();
        assert!(
            header.starts_with("aionios-fatal 1\napp: Die\n"),
            "{kind}: {log}"
        );
        assert_eq!(
            body,
            chorus(),
            "{kind}: the log holds what the launcher got"
        );
        fs::remove_dir_all(&home).unwrap();
    }
}

#[test]
fn a_launcher_gets_a_whole_flood_and_the_log_keeps_its_bounded_tail() {
    for (kind, binary) in kinds("flood") {
        let home = scratch(&format!("flood-{kind}"));
        let exe = bundled(&binary, &home);
        fs::write(home.join("Die.app/Contents/Info.plist"), "<plist/>").unwrap();
        let mut bare = Unfinished(Some(spawn(&binary, &home, "flood", Stdio::piped(), &[])));
        let drained = drain(&mut bare);
        let stdout = waiting(bare.child());
        let mut bare = released(bare, stdout);
        bare.stderr = drained.join().unwrap();
        let flooded: String = (0..4500)
            .map(|line| format!("flood {line:06} {}\n", "~".repeat(80)))
            .collect();
        let after = "Error: printed after a flood\n";
        assert_eq!(
            (bare.status.code(), String::from_utf8_lossy(&bare.stderr)),
            (Some(0), format!("{flooded}{after}").into()),
            "{kind}"
        );
        assert!(flooded.len() > 2 * EMPTIED_AFTER);
        let mut game = Unfinished(Some(spawn(&exe, &home, "flood", Stdio::piped(), &[])));
        let drained = drain(&mut game);
        let stdout = waiting(game.child());
        let watcher = the_watcher(&exe);
        let exit = watch_for_exit(watcher.pid);
        assert!(exit.is_some(), "{kind}: {watcher:?}");
        let live = log_of(&home, game.child().id()).expect("a live log");
        assert!(
            live.len() < EMPTIED_AFTER + 4096,
            "{kind}: the live log is bounded: {}",
            live.len()
        );
        let mut ran = released(game, stdout);
        ran.stderr = drained.join().unwrap();
        block_until_exit(exit);
        assert_eq!(ran.status.code(), Some(0), "{kind}");
        assert_eq!(ran.stderr, bare.stderr, "{kind}: the launcher's bytes");
        let log = log_of(&home, ran.pid).unwrap_or_else(|| panic!("{kind}: no log"));
        let (_, body) = log.split_once("\n\n").unwrap();
        let (marker, rest) = body.split_once('\n').unwrap();
        let cut: usize = marker
            .strip_prefix('[')
            .and_then(|m| m.strip_suffix(" bytes cut]"))
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("{kind}: {marker}"));
        let kept = rest
            .strip_suffix(&format!("{after}ended: exit 0\n"))
            .unwrap_or_else(|| panic!("{kind}: the log ends with the last line: {log}"));
        assert!(
            flooded.ends_with(kept),
            "{kind}: the log keeps the newest bytes"
        );
        assert_eq!(
            cut + kept.len(),
            flooded.len(),
            "{kind}: the cut is counted"
        );
        assert!(log.len() <= CAP, "{kind}: {}", log.len());
        fs::remove_dir_all(&home).unwrap();
    }
}
