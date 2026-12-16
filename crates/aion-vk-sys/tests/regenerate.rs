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
    for dir in ["src/generated", "tests/generated"] {
        for entry in std::fs::read_dir(root.join(dir)).expect("list generated dir") {
            let name = entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned();
            let rel = format!("{dir}/{name}");
            if !files.iter().any(|f| f.path == rel) {
                stale.push(format!("{rel} is not produced by the generator"));
            }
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
    for bad in ["(~0U-1)", "(~0U+1)", "(~0x1U)", "(~U)", "(~0UX)", "(~)"] {
        assert!(ok(bad).is_err(), "{bad} was accepted as {:?}", ok(bad));
    }
}

#[test]
fn registry_integers_accept_both_hex_prefixes() {
    assert_eq!(generator::registry::parse_int("0x10"), Ok(16));
    assert_eq!(generator::registry::parse_int("0X10"), Ok(16));
    assert_eq!(generator::registry::parse_int("-3"), Ok(-3));
    assert!(generator::registry::parse_int("0x").is_err());
}

#[test]
fn constant_aliases_resolve_through_chains_in_any_order() {
    let src = || generator::Source("test".into());
    let consts = vec![("C".to_string(), "u32".to_string(), "7".to_string(), src())];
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
    let dangling = vec![("D".to_string(), "MISSING".to_string(), src())];
    assert!(generator::resolve_const_aliases(consts.clone(), dangling).is_err());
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
    let bumped = xml.replace(line, &line.replace("(0, 1, 4,", "(0, 1, 5,"));
    assert!(constants(&bumped).contains(
        "pub const VK_HEADER_VERSION_COMPLETE: u32 = VK_MAKE_API_VERSION(0, 1, 5, VK_HEADER_VERSION);"
    ));
    let broken = xml.replace(line, &line.replace("(0, 1, 4,", "(0, one, 4,"));
    assert!(generator::generate(&broken).is_err());
}

const PROMOTED_INTERACTIONS: &[(&str, &[&str])] = &[
    (
        "VK_KHR_synchronization2 + VK_EXT_mesh_shader",
        &[
            "VK_PIPELINE_STAGE_2_TASK_SHADER_BIT_EXT",
            "VK_PIPELINE_STAGE_2_MESH_SHADER_BIT_EXT",
        ],
    ),
    (
        "VK_KHR_synchronization2 + VK_KHR_acceleration_structure",
        &[
            "VK_PIPELINE_STAGE_2_ACCELERATION_STRUCTURE_BUILD_BIT_KHR",
            "VK_ACCESS_2_ACCELERATION_STRUCTURE_READ_BIT_KHR",
            "VK_ACCESS_2_ACCELERATION_STRUCTURE_WRITE_BIT_KHR",
        ],
    ),
    (
        "VK_KHR_maintenance5 + VK_KHR_acceleration_structure",
        &[
            "VK_BUFFER_USAGE_2_ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_BIT_KHR",
            "VK_BUFFER_USAGE_2_ACCELERATION_STRUCTURE_STORAGE_BIT_KHR",
        ],
    ),
    (
        "VK_EXT_tooling_info + VK_EXT_debug_utils",
        &[
            "VK_TOOL_PURPOSE_DEBUG_REPORTING_BIT_EXT",
            "VK_TOOL_PURPOSE_DEBUG_MARKERS_BIT_EXT",
        ],
    ),
];

fn generated_text() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut text = String::new();
    for dir in ["src/generated", "tests/generated"] {
        for entry in std::fs::read_dir(root.join(dir)).expect("list generated dir") {
            text.push_str(&std::fs::read_to_string(entry.expect("entry").path()).expect("read"));
        }
    }
    text
}

fn has_enum_value(text: &str, c_name: &str) -> bool {
    text.contains(&format!(", {c_name});"))
}

#[test]
fn promoted_extension_interactions_are_generated() {
    let text = generated_text();
    let missing: Vec<String> = PROMOTED_INTERACTIONS
        .iter()
        .flat_map(|(interaction, values)| {
            values
                .iter()
                .filter(|c| !has_enum_value(&text, c))
                .map(move |c| format!("{interaction}: {c}"))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "missing interaction values: {missing:?}"
    );
}

#[test]
fn every_promoted_interaction_in_vk_xml_is_generated() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let xml = std::fs::read_to_string(root.join("registry/vk.xml")).expect("read registry/vk.xml");
    let doc = roxmltree::Document::parse(&xml).expect("parse vk.xml");
    let api_ok = |n: roxmltree::Node| {
        n.attribute("api")
            .is_none_or(|a| a.split(',').any(|x| x == "vulkan"))
    };
    let features: Vec<String> = doc
        .descendants()
        .filter(|n| n.has_tag_name("feature") && api_ok(*n))
        .filter_map(|n| n.attribute("name").map(str::to_string))
        .collect();
    let exts: std::collections::BTreeMap<&str, roxmltree::Node> = doc
        .descendants()
        .filter(|n| n.has_tag_name("extension"))
        .filter_map(|n| Some((n.attribute("name")?, n)))
        .collect();
    let core = |n: &str| features.iter().any(|f| f == n);
    let enabled = |n: &str| core(n) || generator::EXTENSION_ALLOWLIST.contains(&n);
    let text = generated_text();
    let mut checked = 0;
    let mut missing = Vec::new();
    for (name, ext) in &exts {
        if generator::EXTENSION_ALLOWLIST.contains(name) {
            continue;
        }
        let mut cur = ext.attribute("promotedto");
        for _ in 0..8 {
            match cur {
                Some(p) if exts.contains_key(p) => cur = exts[p].attribute("promotedto"),
                _ => break,
            }
        }
        if !cur.is_some_and(core) {
            continue;
        }
        for req in ext
            .children()
            .filter(|c| c.has_tag_name("require") && api_ok(*c))
        {
            let Some(dep) = req.attribute("depends") else {
                continue;
            };
            let on = generator::registry::eval_depends(dep, &enabled).expect("depends");
            let core_only = generator::registry::eval_depends(dep, &core).expect("depends");
            if !on || core_only {
                continue;
            }
            for item in req.children().filter(|c| c.is_element() && api_ok(*c)) {
                let Some(item_name) = item.attribute("name") else {
                    continue;
                };
                let found = match item.tag_name().name() {
                    "enum" if item.attribute("protect").is_some() => continue,
                    "enum" if item.attribute("extends").is_some() => {
                        has_enum_value(&text, item_name)
                    }
                    "enum" => text.contains(&format!("pub const {item_name}:")),
                    "command" => {
                        text.contains(&format!("pub {item_name}: Option<PFN_{item_name}>"))
                    }
                    "type" => [
                        format!("pub struct {item_name} "),
                        format!("pub type {item_name} "),
                        format!("pub union {item_name} "),
                        format!("vk_bitmask!({item_name}: "),
                        format!("vk_enum!({item_name})"),
                        format!("handle!({item_name}, "),
                    ]
                    .iter()
                    .any(|p| text.contains(p.as_str())),
                    _ => continue,
                };
                checked += 1;
                if !found {
                    missing.push(format!("{name} ({dep}): {item_name}"));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "{} of {checked} promoted-extension interaction items are not generated:\n{}",
        missing.len(),
        missing.join("\n")
    );
    println!("promoted-extension interactions: {checked} items, all generated");
    let listed: usize = PROMOTED_INTERACTIONS.iter().map(|(_, v)| v.len()).sum();
    assert!(checked >= listed);
}

#[test]
fn every_embedded_tagged_member_is_listed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let xml = std::fs::read_to_string(root.join("registry/vk.xml")).expect("read registry/vk.xml");
    let structs = std::fs::read_to_string(root.join("src/generated/structs.rs")).expect("structs");
    let listed = std::fs::read_to_string(root.join("tests/generated/nested_defaults.rs"))
        .unwrap_or_default();
    let doc = roxmltree::Document::parse(&xml).expect("parse vk.xml");
    let api_ok = |n: roxmltree::Node| {
        n.attribute("api")
            .is_none_or(|a| a.split(',').any(|x| x == "vulkan"))
    };
    let types: Vec<roxmltree::Node> = doc
        .descendants()
        .filter(|n| n.has_tag_name("type") && n.parent().is_some_and(|p| p.has_tag_name("types")))
        .filter(|n| api_ok(*n))
        .collect();
    let find = |name: &str| {
        types
            .iter()
            .find(|t| t.attribute("name") == Some(name))
            .copied()
    };
    let resolve = |mut name: String| {
        for _ in 0..8 {
            match find(&name).and_then(|t| t.attribute("alias")) {
                Some(a) => name = a.to_string(),
                None => break,
            }
        }
        name
    };
    let tagged = |name: &str| {
        find(name).is_some_and(|t| {
            t.attribute("category") == Some("struct")
                && t.children().any(|m| {
                    m.has_tag_name("member")
                        && m.attribute("values").is_some()
                        && m.children()
                            .any(|c| c.has_tag_name("name") && c.text() == Some("sType"))
                })
        })
    };
    let mut expected = Vec::new();
    for t in &types {
        let Some(name) = t.attribute("name") else {
            continue;
        };
        if t.attribute("category") != Some("struct")
            || !structs.contains(&format!("pub struct {name} {{"))
        {
            continue;
        }
        for m in t
            .children()
            .filter(|c| c.has_tag_name("member") && api_ok(*c))
        {
            let text: String = m.descendants().filter_map(|d| d.text()).collect();
            if text.contains('*') {
                continue;
            }
            let ty = m
                .children()
                .find(|c| c.has_tag_name("type"))
                .and_then(|c| c.text())
                .unwrap_or("");
            let field = m
                .children()
                .find(|c| c.has_tag_name("name"))
                .and_then(|c| c.text())
                .unwrap_or("");
            if tagged(&resolve(ty.to_string())) {
                expected.push(format!("nested_default!({name}, {field}, "));
            }
        }
    }
    let missing: Vec<&String> = expected
        .iter()
        .filter(|e| !listed.contains(e.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "embedded tagged members not covered: {missing:?}"
    );
    assert!(
        !expected.is_empty(),
        "found no embedded tagged members in vk.xml"
    );
    println!(
        "embedded tagged struct members: {} found, all listed",
        expected.len()
    );
}

#[test]
fn untagged_struct_embedding_a_tagged_struct_is_rejected() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let xml = std::fs::read_to_string(root.join("registry/vk.xml")).expect("read registry/vk.xml");
    let extent = "<type category=\"struct\" name=\"VkExtent2D\">";
    assert!(xml.contains(extent));
    let embedded = xml.replacen(
        extent,
        &format!("{extent}<member><type>VkPipelineShaderStageCreateInfo</type> <name>stage</name></member>"),
        1,
    );
    let err = match generator::generate(&embedded) {
        Ok(_) => panic!("an untagged struct with a tagged member was generated"),
        Err(e) => e,
    };
    assert!(err.starts_with("VkExtent2D has no sType"), "{err}");
    assert!(err.contains("stage = Default::default()"), "{err}");
}
