use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Output},
};

const PIN: &str = "cccccccccccccccccccccccccccccccccccccccc";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if Path::new(&args[0])
        .file_stem()
        .is_some_and(|s| s == "aionios")
    {
        println!("pinned {}", args[1..].join(" "));
        return ExitCode::SUCCESS;
    }
    let tests: [(&str, fn()); 6] = [
        (
            "path_prints_the_installed_pin",
            path_prints_the_installed_pin,
        ),
        ("path_installs_a_missing_pin", path_installs_a_missing_pin),
        ("path_needs_a_pin", path_needs_a_pin),
        (
            "toolchain_rejects_other_commands",
            toolchain_rejects_other_commands,
        ),
        (
            "path_accepts_a_project_directory",
            path_accepts_a_project_directory,
        ),
        (
            "unknown_commands_reach_the_pin",
            unknown_commands_reach_the_pin,
        ),
    ];
    let failed: Vec<&str> = tests
        .into_iter()
        .filter_map(|(name, test)| {
            let passed = std::panic::catch_unwind(test).is_ok();
            println!(
                "cli toolchain: {name} ... {}",
                if passed { "ok" } else { "FAILED" }
            );
            (!passed).then_some(name)
        })
        .collect();
    if failed.is_empty() {
        println!("cli toolchain: {} tests passed", tests.len());
        return ExitCode::SUCCESS;
    }
    println!("cli toolchain: failed {failed:?}");
    ExitCode::FAILURE
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str, manifest: &str) -> Self {
        let root = env::temp_dir().join(format!("aionios-cli {name} {}", std::process::id()));
        match fs::remove_dir_all(&root) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => panic!("{e}"),
            _ => {}
        }
        fs::create_dir_all(root.join("game/subdir")).unwrap();
        fs::write(root.join("game/aionios.json"), manifest).unwrap();
        Self(fs::canonicalize(root).unwrap())
    }

    fn bin(&self) -> PathBuf {
        self.0
            .join("home/.local/share/aionios/toolchains")
            .join(PIN)
            .join("bin")
    }

    fn aionios(&self, args: &[&str]) -> Output {
        self.aionios_in(&self.0.join("game/subdir"), args)
    }

    fn aionios_in(&self, dir: &Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_aionios"))
            .args(args)
            .current_dir(dir)
            .env("HOME", self.0.join("home"))
            .env("CARGO", self.0.join("no-cargo-here"))
            .output()
            .unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn pinned() -> String {
    format!(
        "{{\"schema\": 1, \"project\": \"Pinned\", \"modules\": {{}}, \"toolchain\": {{\"revision\": \"{PIN}\"}}}}"
    )
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

fn path_prints_the_installed_pin() {
    let s = Scratch::new("present", &pinned());
    install_present(&s);
    let out = s.aionios(&["toolchain", "path"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), format!("{}\n", s.bin().display()));
    assert_eq!(text(&out.stderr), "");
}

fn path_installs_a_missing_pin() {
    let s = Scratch::new("missing", &pinned());
    let out = s.aionios(&["toolchain", "path"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    let stderr = text(&out.stderr);
    let install = Path::new("home/.local/share/aionios/toolchains").join(PIN);
    assert!(
        stderr.starts_with(&format!(
            "aionios: installing the pinned Aionios {PIN} into {}\n",
            s.0.join(install).display()
        )),
        "{stderr}"
    );
    assert!(stderr.contains("https://sh.rustup.rs"), "{stderr}");
}

fn path_needs_a_pin() {
    let s = Scratch::new(
        "unpinned",
        "{\"schema\": 1, \"project\": \"Loose\", \"modules\": {}}",
    );
    let out = s.aionios(&["toolchain", "path"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).contains("pins no Aionios revision"));
}

fn toolchain_rejects_other_commands() {
    let s = Scratch::new("usage", &pinned());
    for args in [
        &["toolchain"][..],
        &["toolchain", "list"],
        &["toolchain", "path", "x"],
        &["toolchain", "path", "--project"],
        &["toolchain", "path", "--project", "game", "x"],
    ] {
        let out = s.aionios(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(
            text(&out.stderr),
            "Usage: aionios toolchain path [--project DIR]\n"
        );
    }
}

fn install_present(s: &Scratch) {
    fs::create_dir_all(s.bin()).unwrap();
    for name in ["aionios", "aion-check"] {
        let file = s.bin().join(format!("{name}{}", env::consts::EXE_SUFFIX));
        fs::write(file, "").unwrap();
    }
}

fn path_accepts_a_project_directory() {
    let s = Scratch::new("project", &pinned());
    install_present(&s);
    for args in [
        &["toolchain", "path", "--project", "game"][..],
        &["toolchain", "path", "--project=game/subdir"],
    ] {
        let out = s.aionios_in(&s.0, args);
        assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
        assert_eq!(text(&out.stdout), format!("{}\n", s.bin().display()));
    }
    let outside = s.aionios_in(&s.0, &["toolchain", "path"]);
    assert_eq!(outside.status.code(), Some(1));
    assert!(text(&outside.stderr).contains("Use --project DIR"));
}

fn unknown_commands_reach_the_pin() {
    let s = Scratch::new("forward", &pinned());
    fs::create_dir_all(s.bin()).unwrap();
    let pinned = s.bin().join(format!("aionios{}", env::consts::EXE_SUFFIX));
    fs::copy(env::current_exe().unwrap(), &pinned).unwrap();
    for args in [&["later-command", "x"][..], &["capture", "list"]] {
        let out = s.aionios(args);
        assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
        assert_eq!(text(&out.stdout), format!("pinned {}\n", args.join(" ")));
    }
    let loose = Scratch::new(
        "loose",
        "{\"schema\": 1, \"project\": \"Loose\", \"modules\": {}}",
    );
    let out = loose.aionios(&["later-command"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        text(&out.stderr),
        "Unknown or disabled module. Run aionios --help.\n"
    );
}
