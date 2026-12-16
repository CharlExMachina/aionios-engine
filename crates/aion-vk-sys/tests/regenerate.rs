//! The checked-in generated sources must be exactly what the generator
//! produces from the vendored registry.

#[path = "../gen/mod.rs"]
mod generator;

use std::path::Path;

#[test]
fn generated_sources_match_generator_output() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let xml = std::fs::read_to_string(root.join("registry/vk.xml")).expect("read registry/vk.xml");
    let files = generator::generate(&xml).expect("generator failed");
    let mut stale = Vec::new();
    for f in &files {
        match std::fs::read_to_string(root.join(f.path)) {
            Ok(on_disk) if on_disk == f.contents => {}
            Ok(_) => stale.push(format!("{} differs", f.path)),
            Err(e) => stale.push(format!("{} unreadable: {e}", f.path)),
        }
    }
    // No stray files: everything in src/generated/ must come from the generator.
    for entry in std::fs::read_dir(root.join("src/generated")).expect("list src/generated") {
        let name = entry
            .expect("dir entry")
            .file_name()
            .to_string_lossy()
            .into_owned();
        let rel = format!("src/generated/{name}");
        if !files.iter().any(|f| f.path == rel) {
            stale.push(format!("{rel} is not produced by the generator"));
        }
    }
    assert!(
        stale.is_empty(),
        "generated sources are stale:\n  {}\nrun: RUSTUP_TOOLCHAIN=1.99.1 cargo run -p aion-vk-sys --example generate",
        stale.join("\n  ")
    );
}

#[test]
fn vendored_registry_is_the_pinned_version() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let xml = std::fs::read_to_string(root.join("registry/vk.xml")).expect("read registry/vk.xml");
    assert!(
        xml.contains("#define <name>VK_HEADER_VERSION</name> 363</type>"),
        "registry/vk.xml is not Vulkan 1.4.363"
    );
    assert!(
        xml.contains("SPDX-License-Identifier: Apache-2.0 OR MIT"),
        "license header missing"
    );
}
