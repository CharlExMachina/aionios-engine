const SITES: &[(&str, &str, &str)] = &[
    (
        "src/apple.rs",
        "read_mandatory_extended_elements",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
    (
        "src/apple.rs",
        "read_named_elements_if_present",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
    (
        "src/apple.rs",
        "extended_profile",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
    (
        "src/apple.rs",
        "open_queue_on_macos_14",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
    (
        "src/apple.rs",
        "next_state_of_live_queue",
        "physical_controller_drains_its_input_queue",
    ),
    (
        "src/apple.rs",
        "queued_state_lost_history",
        "physical_controller_drains_its_input_queue",
    ),
    (
        "src/apple.rs",
        "retained_controller_list",
        "polling_tracks_connected_controllers_in_stable_slots",
    ),
    (
        "src/apple.rs",
        "tests::simulated_extended_gamepad_is_sampled_as_snapshots#1",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
    (
        "src/apple.rs",
        "tests::simulated_extended_gamepad_is_sampled_as_snapshots#2",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
    (
        "src/apple.rs",
        "tests::simulated_extended_gamepad_is_sampled_as_snapshots#3",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
];

#[test]
fn every_site_names_a_function_in_its_file() {
    for (file, site, test) in SITES {
        let function = site.split('#').next().unwrap().rsplit("::").next().unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains(&format!("fn {function}(")),
            "{file}: {function}"
        );
        assert!(text.contains(&format!("fn {test}(")), "{file}: {test}");
    }
}
