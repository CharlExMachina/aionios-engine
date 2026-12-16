use std::process::Command;

fn main() {
    // Cargo's git install checkout retains the exact revision. An exported
    // archive without git is an unpinned development build.
    let root = std::path::Path::new("../..");
    let id = if root.join(".git").exists() {
        println!("cargo:rerun-if-changed=../../.git/HEAD");
        let git = |args: &[&str]| {
            Command::new("git")
                .args(args)
                .current_dir(root)
                .output()
                .ok()
                .filter(|out| out.status.success())
                .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        };
        if let Some(reference) = git(&["symbolic-ref", "-q", "HEAD"]) {
            println!("cargo:rerun-if-changed=../../.git/{reference}");
        }
        git(&["rev-parse", "HEAD"])
    } else {
        None
    };
    println!(
        "cargo:rustc-env=AIONIOS_BUILD={}",
        id.as_deref().unwrap_or("local")
    );
}
