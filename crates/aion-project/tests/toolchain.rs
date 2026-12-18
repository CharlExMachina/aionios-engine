use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitCode, Output, Stdio},
};

const PIN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const BUILD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const REPOSITORY: &str = "https://github.com/CharlExMachina/aionios-engine.git";
const LOG: &str = "AION_PROJECT_TEST_LOG";
const FAIL: &str = "AION_PROJECT_TEST_FAIL";
const LAUNCH: &str = "--launch";
const WRONG: &str = "--wrong";
const PATH_ROLE: &str = "--path";
const FORWARD: &str = "--forward";
const RUSTUP_CARGO: &str = "AION_PROJECT_TEST_RUSTUP_CARGO";
const ANNOUNCE: &str = "aionios: installing the pinned Aionios";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.get(1).is_some_and(|a| a == "install") {
        return cargo(&args[2..]);
    }
    if Path::new(&args[0])
        .file_stem()
        .is_some_and(|s| s == "aionios")
    {
        return pinned(&args[1..]);
    }
    if Path::new(&args[0])
        .file_stem()
        .is_some_and(|s| s == "rustup")
    {
        return rustup(&args[1..]);
    }
    match args.get(1).map(String::as_str) {
        Some(LAUNCH) => return launch(),
        Some(PATH_ROLE) => return path(),
        Some(FORWARD) => return forward(),
        _ => {}
    }
    let tests: [(&str, fn()); 12] = [
        (
            "missing_pin_installs_then_dispatches",
            missing_pin_installs_then_dispatches,
        ),
        (
            "present_pin_dispatches_without_install",
            present_pin_dispatches_without_install,
        ),
        (
            "concurrent_launches_install_once",
            concurrent_launches_install_once,
        ),
        (
            "failed_install_leaves_no_toolchain",
            failed_install_leaves_no_toolchain,
        ),
        (
            "missing_cargo_names_the_rust_install",
            missing_cargo_names_the_rust_install,
        ),
        (
            "wrong_toolchain_never_dispatches_to_itself",
            wrong_toolchain_never_dispatches_to_itself,
        ),
        (
            "pin_without_the_checker_still_dispatches",
            pin_without_the_checker_still_dispatches,
        ),
        (
            "path_completes_a_pin_without_the_checker",
            path_completes_a_pin_without_the_checker,
        ),
        (
            "stale_partial_install_is_cleared_first",
            stale_partial_install_is_cleared_first,
        ),
        (
            "rustup_supplies_cargo_missing_from_path",
            rustup_supplies_cargo_missing_from_path,
        ),
        (
            "missing_rustup_names_the_rust_install",
            missing_rustup_names_the_rust_install,
        ),
        (
            "unknown_commands_forward_to_the_pin",
            unknown_commands_forward_to_the_pin,
        ),
    ];
    let failed: Vec<&str> = tests
        .into_iter()
        .filter_map(|(name, test)| {
            let passed = std::panic::catch_unwind(test).is_ok();
            println!(
                "toolchain: {name} ... {}",
                if passed { "ok" } else { "FAILED" }
            );
            (!passed).then_some(name)
        })
        .collect();
    if failed.is_empty() {
        println!("toolchain: {} tests passed", tests.len());
        return ExitCode::SUCCESS;
    }
    println!("toolchain: failed {failed:?}");
    ExitCode::FAILURE
}

fn log(line: &str) {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(env::var_os(LOG).unwrap())
        .unwrap();
    file.write_all(format!("{line}\n").as_bytes()).unwrap();
}

fn cargo(args: &[String]) -> ExitCode {
    log(&format!("install {}", args.join(" ")));
    let value = |flag: &str| {
        let at = args.iter().position(|a| a == flag).unwrap();
        PathBuf::from(&args[at + 1])
    };
    let bin = value("--root").join("bin");
    let search = env::var_os("PATH").unwrap();
    if env::split_paths(&search).next() != Some(bin.clone()) {
        eprintln!("cargo would ask to add {} to PATH", bin.display());
        return ExitCode::from(102);
    }
    let me = env::current_exe().unwrap();
    if me.file_stem().is_some_and(|s| s == "cargo")
        && !env::split_paths(&search).any(|dir| Some(dir.as_path()) == me.parent())
    {
        eprintln!("the directory of rustup's cargo is not on PATH");
        return ExitCode::from(103);
    }
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(value("--target-dir")).unwrap();
    let name = match args.last().unwrap().as_str() {
        "aionios-cli" => "aionios",
        other => other,
    };
    fs::copy(env::current_exe().unwrap(), bin.join(executable(name))).unwrap();
    if env::var_os(FAIL).is_some() {
        return ExitCode::from(101);
    }
    ExitCode::SUCCESS
}

fn pinned(args: &[String]) -> ExitCode {
    let seen = fs::read_to_string(env::var_os(LOG).unwrap()).unwrap_or_default();
    let line = format!("pinned {}", args.join(" "));
    log(&line);
    if args.first().is_some_and(|a| a == WRONG) {
        if seen.lines().any(|l| l == line) {
            eprintln!("dispatched to itself");
            return ExitCode::from(3);
        }
        return launch();
    }
    ExitCode::SUCCESS
}

fn rustup(args: &[String]) -> ExitCode {
    log(&format!("rustup {}", args.join(" ")));
    if args != ["which", "cargo"] {
        return ExitCode::from(2);
    }
    println!("{}", env::var(RUSTUP_CARGO).unwrap());
    ExitCode::SUCCESS
}

fn path() -> ExitCode {
    match aion_project::toolchain_bin(Path::new(".")) {
        Ok(bin) => {
            println!("{}", bin.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}

fn forward() -> ExitCode {
    match aion_project::forward(BUILD) {
        Ok(()) => {
            println!("not forwarded");
            ExitCode::from(2)
        }
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}

fn launch() -> ExitCode {
    match aion_project::Project::discover(Path::new("."), BUILD) {
        Ok(project) => {
            println!("ran {} in place", project.name);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}

fn executable(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

struct Scratch {
    root: PathBuf,
    home: PathBuf,
    project: PathBuf,
    log: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let root = env::temp_dir().join(format!("aion-project {name} {}", std::process::id()));
        match fs::remove_dir_all(&root) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => panic!("{e}"),
            _ => {}
        }
        fs::create_dir(&root).unwrap();
        let root = fs::canonicalize(root).unwrap();
        let project = root.join("game/subdir");
        fs::create_dir_all(&project).unwrap();
        fs::write(
            root.join("game/aionios.json"),
            format!(
                "{{\"schema\": 1, \"project\": \"Pinned\", \"modules\": {{}}, \"toolchain\": {{\"revision\": \"{PIN}\"}}}}"
            ),
        )
        .unwrap();
        Self {
            home: root.join("home"),
            log: root.join("calls.log"),
            project,
            root,
        }
    }

    fn toolchains(&self) -> PathBuf {
        self.home.join(".local/share/aionios/toolchains")
    }

    fn pinned(&self) -> PathBuf {
        self.toolchains().join(PIN)
    }

    fn present(&self) {
        self.holding(&self.pinned(), &["aionios", "aion-check"]);
    }

    fn holding(&self, dir: &Path, names: &[&str]) {
        let bin = dir.join("bin");
        fs::create_dir_all(&bin).unwrap();
        for name in names {
            fs::copy(env::current_exe().unwrap(), bin.join(executable(name))).unwrap();
        }
    }

    fn command(&self, program: &Path, arg: &str) -> Command {
        let mut cmd = Command::new(program);
        cmd.arg(arg)
            .current_dir(&self.project)
            .env("HOME", &self.home)
            .env("CARGO", env::current_exe().unwrap())
            .env(LOG, &self.log)
            .env_remove(FAIL);
        cmd
    }

    fn launcher(&self) -> Command {
        self.command(&env::current_exe().unwrap(), LAUNCH)
    }

    fn calls(&self) -> Vec<String> {
        match fs::read_to_string(&self.log) {
            Ok(text) => text.lines().map(str::to_owned).collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => panic!("{e}"),
        }
    }

    fn install_call(&self, package: &str) -> String {
        let partial = self.toolchains().join(format!("{PIN}.partial"));
        let features = match package {
            "aionios-cli" => " --features capture,profile,experiments",
            _ => "",
        };
        format!(
            "install --locked --git {REPOSITORY} --rev {PIN} --root {} --target-dir {}{features} {package}",
            partial.display(),
            partial.join("target").display()
        )
    }

    fn assert_no_partial(&self) {
        let partial = self.toolchains().join(format!("{PIN}.partial"));
        assert!(!partial.exists(), "{} was left behind", partial.display());
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).ok();
    }
}

fn report(out: &Output) -> String {
    format!(
        "status {}\nstdout: {}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn announcements(stderr: &[u8]) -> usize {
    String::from_utf8_lossy(stderr)
        .lines()
        .filter(|l| l.starts_with(ANNOUNCE))
        .count()
}

fn missing_pin_installs_then_dispatches() {
    let s = Scratch::new("missing");
    let out = s.launcher().output().unwrap();
    assert!(out.status.success(), "{}", report(&out));
    assert_eq!(
        s.calls(),
        [
            s.install_call("aionios-cli"),
            s.install_call("aion-check"),
            format!("pinned {LAUNCH}"),
        ],
        "{}",
        report(&out)
    );
    assert_eq!(announcements(&out.stderr), 1, "{}", report(&out));
    for name in ["aionios", "aion-check"] {
        assert!(s.pinned().join("bin").join(executable(name)).is_file());
    }
    assert!(!s.pinned().join("target").exists());
    s.assert_no_partial();
}

fn present_pin_dispatches_without_install() {
    let s = Scratch::new("present");
    s.present();
    let out = s.launcher().output().unwrap();
    assert!(out.status.success(), "{}", report(&out));
    assert_eq!(s.calls(), [format!("pinned {LAUNCH}")], "{}", report(&out));
    assert_eq!(announcements(&out.stderr), 0, "{}", report(&out));
}

fn announced(child: &mut Child) -> BufReader<std::process::ChildStderr> {
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    let mut seen = String::new();
    loop {
        let mut line = String::new();
        assert_ne!(
            stderr.read_line(&mut line).unwrap(),
            0,
            "the launcher ended before it announced the install:\n{seen}"
        );
        seen.push_str(&line);
        if line.starts_with(ANNOUNCE) {
            return stderr;
        }
    }
}

fn concurrent_launches_install_once() {
    let s = Scratch::new("concurrent");
    fs::create_dir_all(s.toolchains()).unwrap();
    let held = fs::File::create(s.toolchains().join(format!("{PIN}.lock"))).unwrap();
    held.lock().unwrap();
    let mut first = s.launcher().stderr(Stdio::piped()).spawn().unwrap();
    let mut second = s.launcher().stderr(Stdio::piped()).spawn().unwrap();
    let mut streams = [announced(&mut first), announced(&mut second)];
    held.unlock().unwrap();
    drop(held);
    for (child, stream) in [first, second].into_iter().zip(&mut streams) {
        let mut rest = String::new();
        stream.read_to_string(&mut rest).unwrap();
        let status = child.wait_with_output().unwrap().status;
        assert!(status.success(), "status {status}\nstderr: {rest}");
    }
    let calls = s.calls();
    let count = |line: &str| calls.iter().filter(|c| *c == line).count();
    assert_eq!(count(&s.install_call("aionios-cli")), 1, "{calls:#?}");
    assert_eq!(count(&s.install_call("aion-check")), 1, "{calls:#?}");
    assert_eq!(count(&format!("pinned {LAUNCH}")), 2, "{calls:#?}");
    assert_eq!(calls.len(), 4, "{calls:#?}");
    s.assert_no_partial();
}

fn failed_install_leaves_no_toolchain() {
    let s = Scratch::new("failed");
    let out = s.launcher().env(FAIL, "1").output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", report(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(&format!("installing Aionios {PIN} failed: `")),
        "{}",
        report(&out)
    );
    assert_eq!(
        s.calls(),
        [s.install_call("aionios-cli")],
        "{}",
        report(&out)
    );
    assert!(!s.pinned().exists(), "{}", report(&out));
    s.assert_no_partial();
}

fn missing_cargo_names_the_rust_install() {
    let s = Scratch::new("cargo");
    let absent = s.root.join("no-cargo-here");
    let out = s.launcher().env("CARGO", &absent).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", report(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    for needle in [
        format!("{} was not found", absent.display()),
        "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh".to_owned(),
    ] {
        assert!(stderr.contains(&needle), "{needle}\n{}", report(&out));
    }
    assert!(s.calls().is_empty());
    assert!(!s.pinned().exists());
    s.assert_no_partial();
}

fn wrong_toolchain_never_dispatches_to_itself() {
    let s = Scratch::new("wrong");
    s.present();
    let program = s.pinned().join("bin").join(executable("aionios"));
    let out = s.command(&program, WRONG).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", report(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(&format!("is Aionios {BUILD}, not the pinned {PIN}")),
        "{}",
        report(&out)
    );
    assert_eq!(s.calls(), [format!("pinned {WRONG}")], "{}", report(&out));
}

fn pin_without_the_checker_still_dispatches() {
    let s = Scratch::new("old pin");
    s.holding(&s.pinned(), &["aionios"]);
    let out = s.launcher().output().unwrap();
    assert!(out.status.success(), "{}", report(&out));
    assert_eq!(s.calls(), [format!("pinned {LAUNCH}")], "{}", report(&out));
    assert_eq!(announcements(&out.stderr), 0, "{}", report(&out));
    assert!(
        !s.pinned()
            .join("bin")
            .join(executable("aion-check"))
            .exists()
    );
}

fn path_completes_a_pin_without_the_checker() {
    let s = Scratch::new("path");
    s.holding(&s.pinned(), &["aionios"]);
    let out = s
        .command(&env::current_exe().unwrap(), PATH_ROLE)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", report(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("{}\n", s.pinned().join("bin").display())
    );
    assert_eq!(
        s.calls(),
        [s.install_call("aionios-cli"), s.install_call("aion-check")],
        "{}",
        report(&out)
    );
    for name in ["aionios", "aion-check"] {
        assert!(s.pinned().join("bin").join(executable(name)).is_file());
    }
    s.assert_no_partial();
}

fn stale_partial_install_is_cleared_first() {
    let s = Scratch::new("stale partial");
    let partial = s.toolchains().join(format!("{PIN}.partial"));
    s.holding(&partial, &["aionios"]);
    fs::write(partial.join("interrupted"), "").unwrap();
    let out = s.launcher().output().unwrap();
    assert!(out.status.success(), "{}", report(&out));
    assert_eq!(
        s.calls(),
        [
            s.install_call("aionios-cli"),
            s.install_call("aion-check"),
            format!("pinned {LAUNCH}"),
        ],
        "{}",
        report(&out)
    );
    assert!(
        !s.pinned().join("interrupted").exists(),
        "the interrupted install leaked into the toolchain"
    );
    s.assert_no_partial();
}

fn rustup_supplies_cargo_missing_from_path() {
    let s = Scratch::new("rustup");
    let tools = s.root.join("rustup-bin");
    let rust = s.root.join("rust/bin");
    for (dir, name) in [(&tools, "rustup"), (&rust, "cargo")] {
        fs::create_dir_all(dir).unwrap();
        fs::copy(env::current_exe().unwrap(), dir.join(executable(name))).unwrap();
    }
    let out = s
        .launcher()
        .env_remove("CARGO")
        .env("PATH", &tools)
        .env(RUSTUP_CARGO, rust.join(executable("cargo")))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", report(&out));
    assert_eq!(
        s.calls(),
        [
            "rustup which cargo".to_owned(),
            s.install_call("aionios-cli"),
            s.install_call("aion-check"),
            format!("pinned {LAUNCH}"),
        ],
        "{}",
        report(&out)
    );
}

fn missing_rustup_names_the_rust_install() {
    let s = Scratch::new("no rust");
    let empty = s.root.join("empty-path");
    fs::create_dir_all(&empty).unwrap();
    let out = s
        .launcher()
        .env_remove("CARGO")
        .env("PATH", &empty)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", report(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    for needle in [
        "neither on PATH nor installed through rustup",
        "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh",
    ] {
        assert!(stderr.contains(needle), "{needle}\n{}", report(&out));
    }
    assert!(s.calls().is_empty());
    assert!(!s.pinned().exists());
    s.assert_no_partial();
}

fn unknown_commands_forward_to_the_pin() {
    let s = Scratch::new("forward");
    s.present();
    let project = s.project.display().to_string();
    let args = ["later-command", "--project", &project];
    let out = s
        .command(&env::current_exe().unwrap(), FORWARD)
        .args(args)
        .current_dir(&s.root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", report(&out));
    assert_eq!(
        s.calls(),
        [format!("pinned {FORWARD} {}", args.join(" "))],
        "{}",
        report(&out)
    );
    let outside = s
        .command(&env::current_exe().unwrap(), FORWARD)
        .arg("later-command")
        .current_dir(&s.root)
        .output()
        .unwrap();
    assert_eq!(outside.status.code(), Some(2), "{}", report(&outside));
    assert_eq!(String::from_utf8_lossy(&outside.stdout), "not forwarded\n");
    assert_eq!(s.calls().len(), 1);
}
