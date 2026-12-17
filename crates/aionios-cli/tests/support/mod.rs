use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs};

pub const REQUIRE: &str = "AIONIOS_CLI_REQUIRE";
pub const ROLE: &str = "--fake-game";

pub fn required() -> bool {
    match env::var_os(REQUIRE) {
        None => false,
        Some(v) if v == "0" => false,
        Some(v) if v == "1" => true,
        Some(v) => panic!("{REQUIRE}={v:?}: expected 0 or 1"),
    }
}

pub fn skip(required: bool, what: &str, reason: &str) {
    assert!(!required, "{REQUIRE}=1 but the {what} cannot run: {reason}");
    println!("SKIPPED {what}: {reason} (set {REQUIRE}=1 to make this a failure)");
}

pub fn fake_game() -> Option<Vec<String>> {
    let mut args = env::args().skip(1);
    (args.next().as_deref() == Some(ROLE)).then(|| args.collect())
}

pub fn game_program() -> Vec<String> {
    vec![
        env::current_exe().unwrap().to_str().unwrap().to_owned(),
        ROLE.to_owned(),
    ]
}

pub fn scratch(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = env::temp_dir().join(format!("{prefix} {} {nanos}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let dir = fs::canonicalize(dir).unwrap();
    println!("scratch project: {}", dir.display());
    dir
}

pub fn aionios(cwd: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_aionios"));
    cmd.current_dir(cwd);
    cmd
}

pub fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not one JSON value ({e}), status {}\nstdout: {}\nstderr: {}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

pub type Step<C> = (&'static str, fn(&mut C));

pub fn run<C>(what: &str, context: &mut C, steps: &[Step<C>]) {
    let all = Instant::now();
    for (name, step) in steps {
        let start = Instant::now();
        step(context);
        println!(
            "{what}: {name} ... ok ({:.2} s)",
            start.elapsed().as_secs_f64()
        );
    }
    println!(
        "{what}: {} steps passed in {:.2} s",
        steps.len(),
        all.elapsed().as_secs_f64()
    );
}

macro_rules! steps {
    ($what:expr, $context:expr, [$($step:ident),* $(,)?]) => {
        support::run($what, $context, &[$((stringify!($step), $step as fn(&mut _))),*])
    };
}
pub(crate) use steps;
