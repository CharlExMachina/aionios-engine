use std::{fs, path::Path, process::Command};

const FIX: &str = "Tests build nothing. Run a binary Cargo built for the test (CARGO_BIN_EXE_*) on a small fixture, test the function that decides, or check the artifact where it is packaged";

const BUILDS: &[(&str, &str)] = &[
    (concat!("env!(\"", "CARGO\")"), "runs Cargo"),
    (concat!("Command::new(\"", "cargo\")"), "runs Cargo"),
    (
        concat!("\"--", "release\""),
        "builds or runs a release build",
    ),
    (
        concat!("CARGO_", "TARGET_DIR"),
        "moves or clears Cargo's target folder",
    ),
];

const KEPT: &[(&str, &str)] = &[
    (
        "crates/aion-build/tests/strip.rs",
        "builds the title example as dev and production, for the host and for Wasm, with the release profile games ship with, because the production scan must read shipped bytes",
    ),
    (
        "crates/aion-wasm/tests/boundary.rs",
        "builds the echo example for wasm32-unknown-unknown, because only a built module has an export table",
    ),
    (
        "crates/aion-metal/tests/common/mod.rs",
        "builds the outside window client once per build kind, with the release profile games ship with, because the fatal path's constructor and the dev label exist only in a separate executable",
    ),
    (
        "crates/aion-metal/tests/offscreen.rs",
        "builds the offscreen example, because only a separate process can show that a Cargo test run owns no window",
    ),
    (
        "crates/aion-check/tests/plants.rs",
        "builds a dependency-free scratch crate, because only rustc can show that the lint table C3 and C5 read is the one it enforces",
    ),
];

fn test_source(path: &str) -> bool {
    path.ends_with(".rs") && (path.starts_with("tests/") || path.contains("/tests/"))
}

fn findings(path: &str, text: &str) -> Vec<String> {
    text.lines()
        .enumerate()
        .flat_map(|(i, line)| {
            BUILDS
                .iter()
                .filter(move |(token, _)| line.contains(token))
                .map(move |(_, what)| format!("{path}:{}: {what}. {FIX}", i + 1))
        })
        .collect()
}

#[test]
fn tests_build_nothing_outside_the_kept_list() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let listed = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["ls-files", "-z"])
        .output()
        .unwrap();
    assert!(listed.status.success(), "git ls-files failed");
    let listed = String::from_utf8(listed.stdout).unwrap();
    let sources: Vec<&str> = listed.split('\0').filter(|p| test_source(p)).collect();
    let mut found = Vec::new();
    for path in &sources {
        let hits = findings(path, &fs::read_to_string(root.join(path)).unwrap());
        match KEPT.iter().find(|(kept, _)| kept == path) {
            Some(_) if hits.is_empty() => found.push(format!(
                "{path}: listed as kept but builds nothing; drop it from KEPT"
            )),
            Some(_) => {}
            None => found.extend(hits),
        }
    }
    for (kept, _) in KEPT {
        if !sources.contains(kept) {
            found.push(format!(
                "{kept}: listed as kept but is not a tracked test source"
            ));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn the_cold_release_builds_of_the_burned_playtest_are_caught() {
    let burned = [
        concat!("        .env_remove(\"CARGO_", "TARGET_DIR\")"),
        concat!("            \"--", "release\","),
        concat!("    let built = Command::new(env!(\"", "CARGO\"))"),
        concat!("    let built = Command::new(\"", "cargo\")"),
    ];
    for line in burned {
        assert_eq!(findings("crates/x/tests/y.rs", line).len(), 1, "{line}");
    }
    for line in [
        "    let exe = env!(\"CARGO_BIN_EXE_aion-check\");",
        "    let dir = Path::new(env!(\"CARGO_TARGET_TMPDIR\"));",
        "    let root = Path::new(env!(\"CARGO_MANIFEST_DIR\"));",
        "    let mode = \"release\";",
    ] {
        assert!(findings("crates/x/tests/y.rs", line).is_empty(), "{line}");
    }
    assert!(test_source("crates/x/tests/y.rs") && test_source("crates/x/tests/common/mod.rs"));
    assert!(!test_source("crates/x/src/lib.rs") && !test_source("docs/Build.md"));
}
