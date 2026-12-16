use std::path::Path;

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
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut library = Vec::new();
    for entry in std::fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        library.push((path, text));
    }
    assert_eq!(library.len(), 3);
    for (path, text) in library {
        for word in forbidden {
            assert!(!text.contains(word), "{} uses {word}", path.display());
        }
    }
}
