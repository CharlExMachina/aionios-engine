use std::path::Path;

const SITES: &[(&str, &str, &str)] = &[
    (
        "src/generated/dispatch.rs",
        "load",
        "absent_instance_version_query_means_vulkan_1_0",
    ),
    (
        "src/generated/dispatch.rs",
        "load",
        "absent_commands_stay_none",
    ),
    (
        "src/generated/dispatch.rs",
        "load",
        "ext_only_alias_lookup_fills_only_the_ext_slot",
    ),
    ("src/lib.rs", "vk_push_next", "pushes_prepend_in_call_order"),
    ("src/loader.rs", "load", "headless_vulkan_smoke"),
    (
        "src/loader.rs",
        "load_from",
        "missing_library_names_the_library_and_the_package",
    ),
    ("src/loader.rs", "load_from", "rejected_library_is_closed"),
    (
        "src/loader.rs",
        "load_from",
        "runtime_loading_is_linux_only",
    ),
    ("src/loader.rs", "load_instance", "headless_vulkan_smoke"),
    (
        "src/loader.rs",
        "load_device",
        "load_device_without_get_device_proc_addr_is_none",
    ),
    ("src/loader.rs", "load_device", "headless_vulkan_smoke"),
    (
        "src/macros.rs",
        "all_zero_bytes",
        "embedded_tagged_struct_has_its_own_stype",
    ),
    (
        "tests/abi.rs",
        "layout",
        "rust_layouts_and_values_match_c_headers",
    ),
    (
        "tests/abi.rs",
        "bitfield_bytes",
        "rust_layouts_and_values_match_c_headers",
    ),
    (
        "tests/abi.rs",
        "bitfields",
        "rust_layouts_and_values_match_c_headers",
    ),
    (
        "tests/chain.rs",
        "pushes_prepend_in_call_order",
        "pushes_prepend_in_call_order",
    ),
    (
        "tests/chain.rs",
        "input_chain_with_const_pnext",
        "input_chain_with_const_pnext",
    ),
    (
        "tests/chain.rs",
        "prelinked_node_is_rejected_before_any_write",
        "prelinked_node_is_rejected_before_any_write",
    ),
    (
        "tests/chain.rs",
        "shared_tail_cannot_become_a_self_loop",
        "shared_tail_cannot_become_a_self_loop",
    ),
    (
        "tests/chain.rs",
        "pushing_the_current_head_again_is_rejected",
        "pushing_the_current_head_again_is_rejected",
    ),
    (
        "tests/loader.rs",
        "create_device_entry",
        "absent_commands_stay_none",
    ),
    (
        "tests/loader.rs",
        "calibrated_timestamps_entry",
        "ext_only_alias_lookup_fills_only_the_ext_slot",
    ),
    (
        "tests/loader.rs",
        "time_domains_entry",
        "ext_only_alias_lookup_fills_only_the_ext_slot",
    ),
    (
        "tests/loader.rs",
        "absent_commands_stay_none",
        "absent_commands_stay_none",
    ),
    (
        "tests/loader.rs",
        "ext_only_alias_lookup_fills_only_the_ext_slot",
        "ext_only_alias_lookup_fills_only_the_ext_slot",
    ),
    (
        "tests/loader.rs",
        "load_device_without_get_device_proc_addr_is_none",
        "load_device_without_get_device_proc_addr_is_none",
    ),
    (
        "tests/loader.rs",
        "missing_library_names_the_library_and_the_package",
        "missing_library_names_the_library_and_the_package",
    ),
    (
        "tests/loader.rs",
        "library_without_entry_point_is_rejected",
        "library_without_entry_point_is_rejected",
    ),
    (
        "tests/loader.rs",
        "rejected_library_is_closed",
        "rejected_library_is_closed",
    ),
    (
        "tests/loader.rs",
        "runtime_loading_is_linux_only",
        "runtime_loading_is_linux_only",
    ),
    (
        "tests/smoke.rs",
        "instance_version",
        "headless_vulkan_smoke",
    ),
    ("tests/smoke.rs", "on_message", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "cstr_array", "headless_vulkan_smoke"),
    (
        "tests/smoke.rs",
        "absent_instance_version_query_means_vulkan_1_0",
        "absent_instance_version_query_means_vulkan_1_0",
    ),
    ("tests/smoke.rs", "run_vulkan", "headless_vulkan_smoke"),
];

#[test]
fn site_map_names_unsafe_functions_and_existing_tests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tests: String = std::fs::read_dir(root.join("tests"))
        .expect("list tests")
        .map(|e| e.expect("dir entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .map(|p| std::fs::read_to_string(p).expect("read test"))
        .collect();
    for (file, func, test) in SITES {
        let text = std::fs::read_to_string(root.join(file)).expect(file);
        assert!(text.contains("unsafe"), "{file} has no unsafe code");
        assert!(
            text.contains(&format!("fn {func}")) || text.contains(&format!("macro_rules! {func} ")),
            "{file} defines no `{func}`"
        );
        assert!(
            tests.contains(&format!("fn {test}()")),
            "no test named `{test}`"
        );
    }
}
