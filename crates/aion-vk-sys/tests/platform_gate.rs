#[path = "support/window_system.rs"]
mod window_system;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const EXCLUDED: &[&str] = &["registry", "tests/gate_data"];
const SCANNED: &[&str] = &["rs", "c", "h", "toml"];
const DOCS: &[&str] = &["md"];

const PLATFORM_NEEDLES: &[&str] = &[
    "Win32",
    "Android",
    "AHardwareBuffer",
    "ANativeWindow",
    "Metal",
    "MTL",
    "MVK",
    "IOSurface",
    "DirectFB",
    "QNX",
    "Fuchsia",
    "Zircon",
    "GGP",
    "Ggp",
    "OHOS",
    "Ohos",
    "UBM",
    "Ubm",
];

fn platform_extensions() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let xml = std::fs::read_to_string(root.join("registry/vk.xml")).expect("read registry/vk.xml");
    let doc = roxmltree::Document::parse(&xml).expect("parse vk.xml");
    let names: Vec<String> = doc
        .descendants()
        .filter(|n| n.has_tag_name("extension"))
        .filter(|n| n.attribute("platform").is_some_and(|p| p != "wayland"))
        .filter_map(|n| n.attribute("name"))
        .map(str::to_ascii_lowercase)
        .collect();
    assert!(names.len() > 30, "only {} platform extensions", names.len());
    names
}

fn crate_files(root: &Path) -> Vec<(String, PathBuf)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .map(|e| e.expect("dir entry").path())
            .collect();
        entries.sort();
        for path in entries {
            let rel = path
                .strip_prefix(root)
                .expect("under root")
                .to_string_lossy()
                .replace('\\', "/");
            if EXCLUDED.contains(&rel.as_str()) {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.push((rel, path));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out
}

fn line_hits(code: &str, needles: &[&str], platform_exts: &[String]) -> Vec<String> {
    let mut hits = Vec::new();
    for token in window_system::tokens(code) {
        if window_system::foreign_token(token, needles) {
            hits.push(format!("window-system token `{token}`"));
        }
        let item = token.starts_with("Vk") || token.starts_with("vk") || token.starts_with("PFN_");
        if item && PLATFORM_NEEDLES.iter().any(|n| token.contains(n)) {
            hits.push(format!("platform item `{token}`"));
        }
    }
    let lower = code.to_ascii_lowercase();
    for ext in platform_exts {
        if lower.contains(ext.as_str()) {
            hits.push(format!("platform extension `{ext}`"));
        }
    }
    hits
}

struct Scan {
    files: usize,
    lines: usize,
    hits: Vec<(String, usize, String)>,
}

fn scan(root: &Path, platform_exts: &[String]) -> Scan {
    let needles = window_system::needles();
    let mut scan = Scan {
        files: 0,
        lines: 0,
        hits: Vec::new(),
    };
    for (rel, path) in crate_files(root) {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if DOCS.contains(&ext) {
            continue;
        }
        if !SCANNED.contains(&ext) {
            scan.hits
                .push((rel, 0, "file type the gate does not scan".into()));
            continue;
        }
        scan.files += 1;
        let text = std::fs::read_to_string(&path).expect("read source");
        for (n, line) in text.lines().enumerate() {
            scan.lines += 1;
            for hit in line_hits(line, &needles, platform_exts) {
                scan.hits.push((rel.clone(), n + 1, hit));
            }
        }
    }
    scan
}

#[test]
fn no_excluded_platform_code() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scan = scan(root, &platform_extensions());
    let scanned: BTreeSet<String> = crate_files(root).into_iter().map(|(r, _)| r).collect();
    for must in [
        "Cargo.toml",
        "src/lib.rs",
        "gen/mod.rs",
        "examples/generate.rs",
        "tests/abi.rs",
        "tests/smoke.rs",
        "tests/platform_gate.rs",
        "tests/support/switch.rs",
        "tests/support/window_system.rs",
        "tests/generated/abi_check.c",
    ] {
        assert!(scanned.contains(must), "{must} is not scanned");
    }
    let hits: Vec<String> = scan
        .hits
        .iter()
        .map(|(f, l, m)| format!("{f}:{l}: {m}"))
        .collect();
    assert!(
        hits.is_empty(),
        "excluded platform code found:\n{}",
        hits.join("\n")
    );
    println!(
        "platform gate: {} files, {} lines, clean",
        scan.files, scan.lines
    );
}

#[test]
fn scanner_catches_fixtures() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gate_data/fixtures");
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("platform-gate-fixture");
    let _ = std::fs::remove_dir_all(&root);
    let place = |fixture: &str, rel: &str| {
        let to = root.join(rel);
        std::fs::create_dir_all(to.parent().unwrap()).expect("mkdir");
        std::fs::copy(fixtures.join(fixture), &to).expect("copy fixture");
    };
    place("abi_extra.rs.txt", "tests/abi_extra.rs");
    place("lib_extra.rs.txt", "src/lib_extra.rs");
    place("xfuncs.rs.txt", "examples/deep/nested/xfuncs.rs");
    place("cargo.toml.txt", "Cargo.toml");
    place("notes.py.txt", "gen/notes.py");
    place("excluded.rs.txt", "registry/sneaky.rs");
    place("excluded.rs.txt", "tests/gate_data/sneaky.rs");
    place("readme.md.txt", "README.md");

    let scan = scan(&root, &platform_extensions());
    let got: BTreeSet<(String, usize)> =
        scan.hits.iter().map(|(f, l, _)| (f.clone(), *l)).collect();
    let want: BTreeSet<(String, usize)> = [
        ("tests/abi_extra.rs", 1),
        ("src/lib_extra.rs", 1),
        ("src/lib_extra.rs", 4),
        ("src/lib_extra.rs", 5),
        ("examples/deep/nested/xfuncs.rs", 1),
        ("examples/deep/nested/xfuncs.rs", 2),
        ("Cargo.toml", 2),
        ("gen/notes.py", 0),
    ]
    .into_iter()
    .map(|(f, l)| (f.to_string(), l))
    .collect();
    assert_eq!(
        got, want,
        "scanner hits differ from the fixtures' expectations: {:#?}",
        scan.hits
    );
}
