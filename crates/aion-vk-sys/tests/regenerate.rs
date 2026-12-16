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

// Generator hygiene (review F6).

#[test]
fn bitwise_not_constants_parse_strictly() {
    let ok = |v: &str| generator::rust_const_expr("uint32_t", v).map(|(_, e)| e);
    assert_eq!(ok("(~0U)").unwrap(), "!0");
    assert_eq!(ok("(~1U)").unwrap(), "!1");
    assert_eq!(ok("(~2)").unwrap(), "!2");
    assert_eq!(
        generator::rust_const_expr("uint64_t", "(~0ULL)").unwrap(),
        ("u64".to_string(), "!0".to_string())
    );
    // Anything after the digits other than a C integer suffix is an error,
    // not silently dropped.
    for bad in ["(~0U-1)", "(~0U+1)", "(~0x1U)", "(~U)", "(~0UX)", "(~)"] {
        assert!(ok(bad).is_err(), "{bad} was accepted as {:?}", ok(bad));
    }
}

#[test]
fn registry_integers_accept_both_hex_prefixes() {
    assert_eq!(generator::parse_int("0x10"), Ok(16));
    assert_eq!(generator::parse_int("0X10"), Ok(16));
    assert_eq!(generator::parse_int("-3"), Ok(-3));
    assert!(generator::parse_int("0x").is_err());
}

#[test]
fn constant_aliases_resolve_through_chains_in_any_order() {
    let src = || generator::Source("test".into());
    let consts = vec![("C".to_string(), "u32".to_string(), "7".to_string(), src())];
    // A -> B -> C, with A listed before B.
    let aliases = vec![
        ("A".to_string(), "B".to_string(), src()),
        ("B".to_string(), "C".to_string(), src()),
    ];
    let out = generator::resolve_const_aliases(consts.clone(), aliases).unwrap();
    let names: Vec<(&str, &str, &str)> = out
        .iter()
        .map(|c| (c.0.as_str(), c.1.as_str(), c.2.as_str()))
        .collect();
    assert_eq!(
        names,
        [("C", "u32", "7"), ("B", "u32", "C"), ("A", "u32", "B")]
    );
    // A target that is never defined is an error, not a silent drop.
    let dangling = vec![("D".to_string(), "MISSING".to_string(), src())];
    assert!(generator::resolve_const_aliases(consts.clone(), dangling).is_err());
    // So is a cycle.
    let cycle = vec![
        ("E".to_string(), "F".to_string(), src()),
        ("F".to_string(), "E".to_string(), src()),
    ];
    assert!(generator::resolve_const_aliases(consts, cycle).is_err());
}

#[test]
fn header_version_complete_comes_from_the_registry() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let xml = std::fs::read_to_string(root.join("registry/vk.xml")).expect("read registry/vk.xml");
    let line = "#define <name>VK_HEADER_VERSION_COMPLETE</name> <type>VK_MAKE_API_VERSION</type>(0, 1, 4, VK_HEADER_VERSION)</type>";
    assert!(xml.contains(line));
    let constants = |xml: &str| {
        generator::generate(xml)
            .expect("generator failed")
            .into_iter()
            .find(|f| f.path == "src/generated/constants.rs")
            .expect("constants.rs")
            .contents
    };
    assert!(constants(&xml).contains(
        "pub const VK_HEADER_VERSION_COMPLETE: u32 = VK_MAKE_API_VERSION(0, 1, 4, VK_HEADER_VERSION);"
    ));
    // A registry for another minor version produces another constant.
    let bumped = xml.replace(line, &line.replace("(0, 1, 4,", "(0, 1, 5,"));
    assert!(constants(&bumped).contains(
        "pub const VK_HEADER_VERSION_COMPLETE: u32 = VK_MAKE_API_VERSION(0, 1, 5, VK_HEADER_VERSION);"
    ));
    // An unparseable definition is an error.
    let broken = xml.replace(line, &line.replace("(0, 1, 4,", "(0, one, 4,"));
    assert!(generator::generate(&broken).is_err());
}
