//! Source gate: no X11 (Xlib/XCB/Xrandr) identifiers anywhere in the crate's
//! code, and no Vulkan item (type, command, member) of another excluded window
//! system or platform.
//!
//! Comments are ignored (the docs may say what is excluded); string literals
//! are scanned, so an extension name like `"VK_KHR_x..._surface"` fails too.
//! The binary-level counterpart (`nm` on the smoke test binary) lives in
//! `tests/smoke.rs`.
//!
//! Core Vulkan 1.1 enum values such as
//! `VK_EXTERNAL_MEMORY_HANDLE_TYPE_OPAQUE_WIN32_BIT` are plain numbers in core
//! enums and are kept, so the platform check applies to `Vk*`/`vk*`/`PFN_*`
//! item names only.

use std::path::{Path, PathBuf};

/// Case-insensitive substrings that must not appear in code at all.
const X11_NEEDLES: &[&str] = &["xlib", "xcb", "x11", "xrandr"];

/// Case-sensitive substrings that must not appear in a Vulkan item name.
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

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            files(&path, out);
        } else if matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("rs" | "c" | "toml")
        ) {
            out.push(path);
        }
    }
}

/// Drop `//` comments (outside string literals) and `#` comments in TOML.
fn code_of(line: &str, toml: bool) -> &str {
    let bytes = line.as_bytes();
    let mut in_str = false;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if in_str => i += 1,
            b'"' => in_str = !in_str,
            b'/' if !in_str && !toml && bytes.get(i + 1) == Some(&b'/') => return &line[..i],
            b'#' if !in_str && toml => return &line[..i],
            _ => {}
        }
        i += 1;
    }
    line
}

#[test]
fn no_excluded_platform_code() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = Vec::new();
    files(&root.join("src"), &mut paths);
    files(&root.join("gen"), &mut paths);
    files(&root.join("examples"), &mut paths);
    files(&root.join("tests/generated"), &mut paths);
    paths.push(root.join("Cargo.toml"));
    assert!(paths.len() > 10, "scanned too few files: {paths:?}");

    let mut hits = Vec::new();
    let mut scanned_lines = 0;
    for path in &paths {
        let text = std::fs::read_to_string(path).expect("read source");
        let toml = path.extension().and_then(|e| e.to_str()) == Some("toml");
        for (n, line) in text.lines().enumerate() {
            scanned_lines += 1;
            let code = code_of(line, toml);
            let lower = code.to_ascii_lowercase();
            for needle in X11_NEEDLES {
                if lower.contains(needle) {
                    hits.push(format!(
                        "{}:{}: X11 `{needle}`: {}",
                        path.display(),
                        n + 1,
                        line.trim()
                    ));
                }
            }
            for word in code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                let item =
                    word.starts_with("Vk") || word.starts_with("vk") || word.starts_with("PFN_");
                if !item {
                    continue;
                }
                for needle in PLATFORM_NEEDLES {
                    if word.contains(needle) {
                        hits.push(format!(
                            "{}:{}: platform item `{word}`",
                            path.display(),
                            n + 1
                        ));
                    }
                }
            }
        }
    }
    assert!(
        hits.is_empty(),
        "excluded platform code found:\n{}",
        hits.join("\n")
    );
    println!(
        "platform gate: {} files, {scanned_lines} lines, clean",
        paths.len()
    );
}

#[test]
fn gate_catches_what_it_should() {
    // Guard against a gate that silently matches nothing.
    let x = "pub type PFN_vkCreateXlibSurfaceKHR = u8;";
    assert!(
        X11_NEEDLES
            .iter()
            .any(|n| code_of(x, false).to_ascii_lowercase().contains(n))
    );
    assert!(code_of("// xcb in a comment", false).is_empty());
    assert_eq!(
        code_of("let s = \"a//b\"; // xcb", false),
        "let s = \"a//b\"; "
    );
    let w = "pub struct VkWin32SurfaceCreateInfoKHR;";
    assert!(PLATFORM_NEEDLES.iter().any(|n| w.contains(n)));
}
