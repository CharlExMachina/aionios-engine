#![cfg(all(feature = "dev", not(target_arch = "wasm32")))]

use aion_build::run::{KeepError, Kept, LAST, Off, PREVIOUS, Store};
use std::fs;
use std::io::ErrorKind;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;

#[cfg(unix)]
const CHILD: &str = "AIONIOS_RUN_CHILD";
#[cfg(unix)]
const DIR: &str = "AIONIOS_RUN_DIR";
#[cfg(target_os = "macos")]
const APP: &str = "Aionios Run Check";

fn dev() -> aion_build::Dev {
    aion_build::dev().expect("the run tests build with the dev feature")
}

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("run")
        .join(name);
    if dir.exists() {
        #[cfg(unix)]
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn both() -> Vec<String> {
    vec![LAST.to_string(), PREVIOUS.to_string()]
}

fn holds(dir: &Path, last: &[u8], previous: &[u8]) {
    assert_eq!(names(dir), both());
    assert_eq!(fs::read(dir.join(LAST)).unwrap(), last);
    assert_eq!(fs::read(dir.join(PREVIOUS)).unwrap(), previous);
}

#[cfg(unix)]
fn in_child(test: &str, child: &mut Command) {
    let out = child
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    print!("{}", String::from_utf8_lossy(&out.stdout));
    eprint!("{}", String::from_utf8_lossy(&out.stderr));
    assert!(
        out.status.success(),
        "{test} failed in a child: {}",
        out.status
    );
}

#[cfg(target_os = "macos")]
fn with_home(home: Option<&Path>) -> Command {
    let mut child = Command::new(std::env::current_exe().unwrap());
    match home {
        Some(home) => child.env("HOME", home),
        None => child.env_remove("HOME"),
    };
    child
}

fn rotates(store: &Store) {
    let dir = store.dir().to_path_buf();
    let last = dir.join(LAST);
    let previous = dir.join(PREVIOUS);

    let first = store.keep(b"first run").unwrap();
    assert_eq!(
        first,
        Kept {
            last: last.clone(),
            previous: None
        }
    );
    assert_eq!(names(&dir), [LAST]);
    assert_eq!(fs::read(&last).unwrap(), b"first run");

    let second = store.keep(b"second run").unwrap();
    assert_eq!(
        second,
        Kept {
            last: last.clone(),
            previous: Some(previous.clone())
        }
    );
    holds(&dir, b"second run", b"first run");

    store.keep(b"third run").unwrap();
    holds(&dir, b"third run", b"second run");
}

#[test]
fn two_keeps_in_a_folder_give_last_and_previous() {
    rotates(&Store::at(dev(), fresh("folder")).unwrap());
}

#[cfg(target_os = "macos")]
#[test]
fn two_keeps_under_a_fresh_home_give_last_and_previous() {
    let test = "two_keeps_under_a_fresh_home_give_last_and_previous";
    if std::env::var_os(CHILD).is_none() {
        return in_child(test, &mut with_home(Some(&fresh("home"))));
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let store = Store::open(dev(), APP).expect("the store opens");
    assert_eq!(
        store.dir(),
        home.join("Library/Application Support")
            .join(APP)
            .join("Dev")
    );
    rotates(&store);
}

#[cfg(target_os = "macos")]
#[test]
fn without_a_home_or_a_plain_app_name_the_store_is_off() {
    let test = "without_a_home_or_a_plain_app_name_the_store_is_off";
    if std::env::var_os(CHILD).is_none() {
        in_child(test, &mut with_home(None));
        in_child(test, &mut with_home(Some(Path::new(""))));
        let home = fresh("names");
        in_child(test, &mut with_home(Some(&home)));
        assert_eq!(names(&home), Vec::<String>::new());
        return;
    }
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty());
    let Some(home) = home else {
        assert_eq!(Store::open(dev(), APP).unwrap_err(), Off::NoHome);
        return;
    };
    for app in ["", ".", "..", "a/b", "/abs", "../up"] {
        assert_eq!(Store::open(dev(), app).unwrap_err(), Off::App, "{app:?}");
    }
    assert_eq!(names(Path::new(&home)), Vec::<String>::new());
}

#[test]
fn a_folder_that_cannot_be_made_turns_the_store_off() {
    let base = fresh("blocked");
    fs::write(base.join("file"), b"").unwrap();
    let off = Store::at(dev(), base.join("file").join("Dev")).unwrap_err();
    assert!(matches!(off, Off::Create(_)), "{off:?}");
}

#[test]
fn zero_length_input_writes_nothing() {
    let dir = fresh("empty");
    let store = Store::at(dev(), &dir).unwrap();
    assert_eq!(store.keep(b""), Err(KeepError::Empty));
    assert_eq!(names(&dir), Vec::<String>::new());
    store.keep(b"kept").unwrap();
    assert_eq!(store.keep(b""), Err(KeepError::Empty));
    assert_eq!(names(&dir), [LAST]);
    assert_eq!(fs::read(dir.join(LAST)).unwrap(), b"kept");
}

#[cfg(unix)]
#[test]
fn a_failure_before_writing_leaves_last_byte_identical() {
    let dir = fresh("read-only");
    let store = Store::at(dev(), &dir).unwrap();
    store.keep(b"first run").unwrap();
    store.keep(b"second run").unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let kept = store.keep(b"third run");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(kept, Err(KeepError::Write(ErrorKind::PermissionDenied)));
    holds(&dir, b"second run", b"first run");
}

#[cfg(unix)]
#[test]
fn a_failure_while_writing_leaves_last_byte_identical() {
    let test = "a_failure_while_writing_leaves_last_byte_identical";
    let Some(dir) = std::env::var_os(DIR) else {
        let mut child = Command::new("sh");
        child
            .args(["-c", "trap '' XFSZ; ulimit -f 8; exec \"$0\" \"$@\""])
            .arg(std::env::current_exe().unwrap())
            .env(DIR, fresh("too-large"));
        return in_child(test, &mut child);
    };
    let dir = PathBuf::from(dir);
    let store = Store::at(dev(), &dir).unwrap();
    store.keep(b"first run").unwrap();
    store.keep(b"second run").unwrap();
    let kept = store.keep(&vec![7; 64 << 10]);
    assert_eq!(kept, Err(KeepError::Write(ErrorKind::FileTooLarge)));
    holds(&dir, b"second run", b"first run");
}

#[test]
fn a_failure_after_writing_leaves_last_byte_identical() {
    let dir = fresh("blocked-previous");
    let store = Store::at(dev(), &dir).unwrap();
    store.keep(b"first run").unwrap();
    fs::create_dir(dir.join(PREVIOUS)).unwrap();
    fs::write(dir.join(PREVIOUS).join("inside"), b"").unwrap();
    let kept = store.keep(b"second run");
    assert!(matches!(kept, Err(KeepError::Rotate(_))), "{kept:?}");
    assert_eq!(names(&dir), both());
    assert_eq!(fs::read(dir.join(LAST)).unwrap(), b"first run");
    assert_eq!(names(&dir.join(PREVIOUS)), ["inside"]);
}

#[test]
fn a_keep_after_a_failed_publish_leaves_no_hidden_run() {
    let dir = fresh("relinked");
    let store = Store::at(dev(), &dir).unwrap();
    store.keep(b"first run").unwrap();
    fs::hard_link(dir.join(LAST), dir.join(PREVIOUS)).unwrap();
    store.keep(b"second run").unwrap();
    holds(&dir, b"second run", b"first run");
    store.keep(b"third run").unwrap();
    holds(&dir, b"third run", b"second run");
}

#[test]
fn concurrent_keeps_keep_the_two_newest_runs() {
    let dir = fresh("race");
    let barrier = std::sync::Barrier::new(2);
    for round in 0..50 {
        Store::at(dev(), &dir).unwrap().keep(b"initial").unwrap();
        std::thread::scope(|threads| {
            for run in [b"AAA", b"BBB"] {
                let (barrier, dir) = (&barrier, &dir);
                threads.spawn(move || {
                    let store = Store::at(dev(), dir).unwrap();
                    barrier.wait();
                    store.keep(run).unwrap();
                });
            }
        });
        let mut runs = [LAST, PREVIOUS].map(|name| fs::read(dir.join(name)).unwrap());
        runs.sort();
        assert_eq!(runs, [b"AAA", b"BBB"], "round {round}");
        assert_eq!(names(&dir), both(), "round {round}");
    }
}

#[test]
fn every_reason_names_what_happened_to_the_last_run() {
    let unchanged = "the last run on disk is unchanged";
    for e in [
        KeepError::Empty,
        KeepError::Write(ErrorKind::PermissionDenied),
        KeepError::Lock(ErrorKind::Unsupported),
        KeepError::Rotate(ErrorKind::IsADirectory),
        KeepError::Publish(ErrorKind::NotFound),
    ] {
        assert!(e.to_string().ends_with(unchanged), "{e}");
    }
    assert!(
        KeepError::Unsynced(ErrorKind::Other)
            .to_string()
            .contains("replaced the last run")
    );
    for off in [Off::NoHome, Off::App, Off::Create(ErrorKind::NotADirectory)] {
        assert!(!off.to_string().is_empty());
    }
}
