use std::path::Path;
use std::process::Command;

fn git(root: &Path, args: &[&str]) -> Option<String> {
    Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn main() {
    let root = Path::new("../..");
    let revision = if root.join(".git").exists() {
        let watch = |name: &str| {
            if let Some(path) = git(
                root,
                &["rev-parse", "--path-format=absolute", "--git-path", name],
            ) {
                println!("cargo:rerun-if-changed={path}");
            }
        };
        watch("HEAD");
        if let Some(reference) = git(root, &["symbolic-ref", "-q", "HEAD"]) {
            watch(&reference);
        }
        git(root, &["rev-parse", "HEAD"])
    } else {
        None
    };
    println!(
        "cargo:rustc-env=AIONIOS_ENGINE_REVISION={}",
        revision.as_deref().unwrap_or("unknown")
    );
}
