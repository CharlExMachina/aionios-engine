use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const PIN: &str = "cccccccccccccccccccccccccccccccccccccccc";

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
        Command::new(env!("CARGO_BIN_EXE_aionios"))
            .args(args)
            .current_dir(self.0.join("game/subdir"))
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

#[test]
fn path_prints_the_installed_pin() {
    let s = Scratch::new("present", &pinned());
    fs::create_dir_all(s.bin()).unwrap();
    for name in ["aionios", "aion-check"] {
        let file = s.bin().join(format!("{name}{}", env::consts::EXE_SUFFIX));
        fs::write(file, "").unwrap();
    }
    let out = s.aionios(&["toolchain", "path"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), format!("{}\n", s.bin().display()));
    assert_eq!(text(&out.stderr), "");
}

#[test]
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

#[test]
fn path_needs_a_pin() {
    let s = Scratch::new(
        "unpinned",
        "{\"schema\": 1, \"project\": \"Loose\", \"modules\": {}}",
    );
    let out = s.aionios(&["toolchain", "path"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).contains("pins no Aionios revision"));
}

#[test]
fn toolchain_rejects_other_commands() {
    let s = Scratch::new("usage", &pinned());
    for args in [
        &["toolchain"][..],
        &["toolchain", "list"],
        &["toolchain", "path", "x"],
    ] {
        let out = s.aionios(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(text(&out.stderr), "Usage: aionios toolchain path\n");
    }
}
