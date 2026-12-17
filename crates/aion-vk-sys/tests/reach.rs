use std::path::Path;

const SITES: &[(&str, &str, &str)] = &[
    (
        "src/generated/dispatch.rs",
        "VkEntryFn::load#1",
        "absent_instance_version_query_means_vulkan_1_0",
    ),
    (
        "src/generated/dispatch.rs",
        "VkEntryFn::load#1",
        "headless_vulkan_smoke",
    ),
    (
        "src/generated/dispatch.rs",
        "VkEntryFn::load#2",
        "absent_instance_version_query_means_vulkan_1_0",
    ),
    (
        "src/generated/dispatch.rs",
        "VkEntryFn::load#2",
        "headless_vulkan_smoke",
    ),
    (
        "src/generated/dispatch.rs",
        "VkInstanceFn::load#1",
        "absent_commands_stay_none",
    ),
    (
        "src/generated/dispatch.rs",
        "VkInstanceFn::load#1",
        "headless_vulkan_smoke",
    ),
    (
        "src/generated/dispatch.rs",
        "VkInstanceFn::load#2",
        "absent_commands_stay_none",
    ),
    (
        "src/generated/dispatch.rs",
        "VkInstanceFn::load#2",
        "headless_vulkan_smoke",
    ),
    (
        "src/generated/dispatch.rs",
        "VkDeviceFn::load#1",
        "ext_only_alias_lookup_fills_only_the_ext_slot",
    ),
    (
        "src/generated/dispatch.rs",
        "VkDeviceFn::load#1",
        "headless_vulkan_smoke",
    ),
    (
        "src/generated/dispatch.rs",
        "VkDeviceFn::load#2",
        "ext_only_alias_lookup_fills_only_the_ext_slot",
    ),
    (
        "src/generated/dispatch.rs",
        "VkDeviceFn::load#2",
        "headless_vulkan_smoke",
    ),
    (
        "src/lib.rs",
        "vk_push_next#1",
        "pushes_prepend_in_call_order",
    ),
    (
        "src/lib.rs",
        "vk_push_next#2",
        "pushes_prepend_in_call_order",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load#1",
        "headless_vulkan_smoke",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load#2",
        "headless_vulkan_smoke",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load_from#1",
        "missing_library_names_the_library_and_the_package",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load_from#1",
        "rejected_library_is_closed",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load_from#1",
        "runtime_loading_is_linux_only",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load_from#2",
        "missing_library_names_the_library_and_the_package",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load_from#2",
        "rejected_library_is_closed",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load_from#2",
        "runtime_loading_is_linux_only",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load_from#3",
        "missing_library_names_the_library_and_the_package",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load_from#3",
        "rejected_library_is_closed",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load_from#3",
        "runtime_loading_is_linux_only",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load_instance#1",
        "headless_vulkan_smoke",
    ),
    (
        "src/loader.rs",
        "VulkanLibrary::load_instance#2",
        "headless_vulkan_smoke",
    ),
    (
        "src/loader.rs",
        "load_device#1",
        "load_device_without_get_device_proc_addr_is_none",
    ),
    ("src/loader.rs", "load_device#1", "headless_vulkan_smoke"),
    (
        "src/loader.rs",
        "load_device#2",
        "load_device_without_get_device_proc_addr_is_none",
    ),
    ("src/loader.rs", "load_device#2", "headless_vulkan_smoke"),
    (
        "src/macros.rs",
        "vk_zeroed_default::default",
        "embedded_tagged_struct_has_its_own_stype",
    ),
    (
        "src/macros.rs",
        "vk_tagged::default",
        "embedded_tagged_struct_has_its_own_stype",
    ),
    (
        "tests/abi.rs",
        "rust_side::layout",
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
        "shared_tail_cannot_become_a_self_loop#1",
        "shared_tail_cannot_become_a_self_loop",
    ),
    (
        "tests/chain.rs",
        "shared_tail_cannot_become_a_self_loop#2",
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
        "absent_commands_stay_none#1",
        "absent_commands_stay_none",
    ),
    (
        "tests/loader.rs",
        "absent_commands_stay_none#2",
        "absent_commands_stay_none",
    ),
    (
        "tests/loader.rs",
        "ext_only_alias_lookup_fills_only_the_ext_slot#1",
        "ext_only_alias_lookup_fills_only_the_ext_slot",
    ),
    (
        "tests/loader.rs",
        "ext_only_alias_lookup_fills_only_the_ext_slot#2",
        "ext_only_alias_lookup_fills_only_the_ext_slot",
    ),
    (
        "tests/loader.rs",
        "load_device_without_get_device_proc_addr_is_none#1",
        "load_device_without_get_device_proc_addr_is_none",
    ),
    (
        "tests/loader.rs",
        "load_device_without_get_device_proc_addr_is_none#2",
        "load_device_without_get_device_proc_addr_is_none",
    ),
    (
        "tests/loader.rs",
        "linux::missing_library_names_the_library_and_the_package",
        "missing_library_names_the_library_and_the_package",
    ),
    (
        "tests/loader.rs",
        "linux::library_without_entry_point_is_rejected",
        "library_without_entry_point_is_rejected",
    ),
    (
        "tests/loader.rs",
        "linux::rejected_library_is_closed",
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
    ("tests/smoke.rs", "on_message#1", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "on_message#2", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "cstr_array", "headless_vulkan_smoke"),
    (
        "tests/smoke.rs",
        "absent_instance_version_query_means_vulkan_1_0",
        "absent_instance_version_query_means_vulkan_1_0",
    ),
    ("tests/smoke.rs", "run_vulkan#1", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#2", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#3", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#4", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#5", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#6", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#7", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#8", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#9", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#10", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#11", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#12", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#13", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#14", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#15", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#16", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#17", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#18", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#19", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#20", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#21", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#22", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#23", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#24", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#25", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#26", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#27", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#28", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#29", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#30", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#31", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#32", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#33", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#34", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#35", "headless_vulkan_smoke"),
    ("tests/smoke.rs", "run_vulkan#36", "headless_vulkan_smoke"),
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
    for (file, site, test) in SITES {
        let func = site.split('#').next().unwrap().rsplit("::").next().unwrap();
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
