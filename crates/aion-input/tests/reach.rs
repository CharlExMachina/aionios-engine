const SITES: &[(&str, &str, &str)] = &[
    (
        "src/apple.rs",
        "read_mandatory_extended_elements",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
    (
        "src/apple.rs",
        "element_names",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
    (
        "src/apple.rs",
        "dpad_axes#1",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
    ("src/apple.rs", "dpad_axes#2", "controller"),
    ("src/apple.rs", "button_pressed#1", "controller"),
    ("src/apple.rs", "button_pressed#2", "controller"),
    ("src/apple.rs", "event_age_us", "controller"),
    (
        "src/apple.rs",
        "extended_profile",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
    (
        "src/apple.rs",
        "open_queue_on_macos_14#1",
        "simulated_extended_gamepad_is_sampled_as_snapshots",
    ),
    ("src/apple.rs", "open_queue_on_macos_14#2", "controller"),
    ("src/apple.rs", "next_state_of_live_queue", "controller"),
    ("src/apple.rs", "queued_state_lost_history", "controller"),
    ("src/apple.rs", "retained_controller_list", "controller"),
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
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join(format!("{test}.rs"));
        assert!(
            text.contains(&format!("fn {test}(")) || target.exists(),
            "{file}: {test}"
        );
    }
}
