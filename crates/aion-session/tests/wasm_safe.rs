//! The session must run on threadless `wasm32-unknown-unknown` and must never
//! read host state on its own. The build itself is checked with
//! `cargo build -p aion-session --target wasm32-unknown-unknown`; this scan
//! keeps clock, thread, environment and platform access out of the source.

#[test]
fn the_source_reads_no_clock_thread_or_platform_state() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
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
        "unsafe",
    ];
    let mut files = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for word in forbidden {
            let hits: Vec<_> = text
                .lines()
                .enumerate()
                .filter(|(_, l)| l.contains(word) && !l.trim_start().starts_with("//"))
                .map(|(n, _)| n + 1)
                .collect();
            let allowed = word == "unsafe" && text.contains("#![forbid(unsafe_code)]");
            assert!(
                hits.is_empty() || (allowed && hits.len() == 1),
                "{} uses {word} on lines {hits:?}",
                path.display()
            );
        }
        files += 1;
    }
    assert!(files > 0);
}
