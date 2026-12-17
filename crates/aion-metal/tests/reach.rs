const SITES: &[(&str, &str, &str)] = &[
    ("src/window.rs", "new_titled_window", "appkit"),
    ("src/window.rs", "make_view_the_layer_delegate", "appkit"),
    ("src/window.rs", "dequeue_pending_event", "appkit"),
    (
        "src/device.rs",
        "staging",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/device.rs",
        "describe_texture",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/device.rs",
        "copy_buffer",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/device.rs",
        "copy_to_texture",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "color_attachment",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "pipeline_color",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "copy_from_texture",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "copy_from_buffer",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "shared_bytes",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "bind_vertex_buffer",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "bind_fragment_buffer",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "bind_fragment_texture",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "bind_fragment_sampler",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "draw_triangles",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "draw_indexed_triangles",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "bind_compute_buffer",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "bind_compute_texture",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/encode.rs",
        "sample_attachment",
        "a_full_ring_skips_frames_and_an_extra_pass_marks_the_frame_incomplete",
    ),
    (
        "src/encode.rs",
        "sample_pass_edges",
        "a_full_ring_skips_frames_and_an_extra_pass_marks_the_frame_incomplete",
    ),
    (
        "src/timing.rs",
        "describe_samples",
        "a_full_ring_skips_frames_and_an_extra_pass_marks_the_frame_incomplete",
    ),
    (
        "src/timing.rs",
        "resolved",
        "a_full_ring_skips_frames_and_an_extra_pass_marks_the_frame_incomplete",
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
