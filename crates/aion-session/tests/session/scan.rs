use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn crate_files() -> Vec<(PathBuf, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = vec![root.join("Cargo.toml")];
    files(&root.join("src"), &mut paths);
    files(&root.join("tests"), &mut paths);
    paths
        .into_iter()
        .map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            (p, text)
        })
        .collect()
}

#[test]
fn the_library_reads_no_clock_thread_or_platform_state() {
    let forbidden = [
        "std::time",
        "Instant",
        "SystemTime",
        "std::thread",
        "thread_local",
        "std::env",
        "std::fs",
        "std::net",
        "std::process",
        "std::sync",
        "cfg(target",
    ];
    let library: Vec<_> = crate_files()
        .into_iter()
        .filter(|(p, _)| {
            p.extension().is_some_and(|e| e == "rs")
                && p.starts_with(Path::new(env!("CARGO_MANIFEST_DIR")).join("src"))
        })
        .collect();
    assert_eq!(library.len(), 3);
    for (path, text) in library {
        for word in forbidden {
            assert!(!text.contains(word), "{} uses {word}", path.display());
        }
    }
}

#[test]
fn no_file_has_a_comment_or_a_lint_allow_and_every_root_forbids_raw_memory_access() {
    let line = "/".repeat(2);
    let block = ["/", "*"].concat();
    let word = ["un", "safe"].concat();
    let allow = ["#[", "allow"].concat();
    for (path, text) in crate_files() {
        assert!(
            !text.contains(&line),
            "{} has a line comment",
            path.display()
        );
        assert!(
            !text.contains(&block),
            "{} has a block comment",
            path.display()
        );
        assert!(
            !text.lines().any(|l| l.trim_start().starts_with('#')
                && !l.trim_start().starts_with("#[")
                && !l.trim_start().starts_with("#!")),
            "{} has a hash comment",
            path.display()
        );
        assert!(!text.contains(&allow), "{} allows a lint", path.display());
        let forbid = format!("#![forbid({word}_code)]");
        let roots = ["lib.rs", "main.rs"];
        let root = roots.iter().any(|r| path.ends_with(r));
        let mentions = text.matches(&word).count();
        if root {
            assert!(
                text.starts_with(&forbid),
                "{} lacks the prohibition",
                path.display()
            );
            assert_eq!(mentions, 1, "{} mentions it again", path.display());
        } else {
            assert_eq!(mentions, 0, "{} mentions it", path.display());
        }
    }
}
