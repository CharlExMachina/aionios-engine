const SITES: &[(&str, &str, &str)] = &[
    (
        "src/window.rs",
        "new_titled_window",
        "appkit_window_opens_translates_posted_events_and_closes",
    ),
    (
        "src/window.rs",
        "make_view_the_layer_delegate",
        "appkit_window_opens_translates_posted_events_and_closes",
    ),
    (
        "src/window.rs",
        "dequeue_pending_event",
        "appkit_window_opens_translates_posted_events_and_closes",
    ),
    (
        "src/window.rs",
        "surface_retaining_layer",
        "surface_outlives_every_other_reference_to_its_layer",
    ),
];

#[test]
fn every_site_names_a_function_in_its_file() {
    for (file, function, _) in SITES {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains(&format!("fn {function}(")),
            "{file}: {function}"
        );
    }
}
