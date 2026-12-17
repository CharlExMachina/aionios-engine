const SITES: &[(&str, &str, &str)] = &[
    ("src/window.rs", "new_titled_window", "appkit"),
    ("src/window.rs", "make_view_the_layer_delegate", "appkit"),
    ("src/window.rs", "dequeue_pending_event", "appkit"),
    (
        "src/window.rs",
        "surface_retaining_layer",
        "surface_outlives_every_other_reference_to_its_layer",
    ),
];

#[test]
fn every_site_names_a_function_in_its_file() {
    for (file, site, _) in SITES {
        let function = site.split('#').next().unwrap().rsplit("::").next().unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains(&format!("fn {function}(")),
            "{file}: {function}"
        );
    }
}
