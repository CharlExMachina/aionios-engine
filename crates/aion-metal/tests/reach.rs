const SITES: &[(&str, &str, &str)] = &[
    (
        "src/bind.rs",
        "buffer_binding",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    (
        "src/bind.rs",
        "texture_binding",
        "draws_samples_resolves_computes_and_reads_back",
    ),
    ("src/window.rs", "new_titled_window", "appkit"),
    ("src/window.rs", "make_view_the_layer_delegate", "appkit"),
    ("src/window.rs", "next_pending_event", "appkit"),
    ("src/window.rs", "Terminator::new", "appkit"),
    ("src/window.rs", "route_quit_events", "appkit"),
    ("src/window.rs", "answer_quit_event", "appkit"),
    (
        "src/window.rs",
        "new_signal_source",
        "a_signal_wakes_a_run_blocked_in_the_run_loop_as_one_quit",
    ),
    (
        "src/window.rs",
        "catch_first_signals",
        "a_signal_wakes_a_run_blocked_in_the_run_loop_as_one_quit",
    ),
    (
        "src/window.rs",
        "watch_exit",
        "a_watched_exit_wakes_its_watcher_with_the_wait_status",
    ),
    (
        "src/window.rs",
        "wait_for_exit",
        "a_watched_exit_wakes_its_watcher_with_the_wait_status",
    ),
    (
        "src/window.rs",
        "exit_without_handlers",
        "an_offscreen_run_ends_when_its_driver_is_killed",
    ),
    (
        "src/fatal.rs",
        "point_stderr_at",
        "an_armed_bundle_logs_every_ending_with_its_exit_status",
    ),
    (
        "src/fatal.rs",
        "forget",
        "a_handed_alert_is_claimed_once_by_its_recipient_and_any_other_value_lets_the_game_run",
    ),
    (
        "src/fatal.rs",
        "alive",
        "a_sweep_removes_only_hand_offs_whose_watcher_and_launch_are_gone",
    ),
    (
        "src/fatal.rs",
        "pid_of",
        "a_launch_answer_gives_the_started_process_or_no_pid",
    ),
    (
        "src/fatal.rs",
        "current_path",
        "a_held_executable_is_found_where_its_bundle_moved_and_only_its_own_bundle_declares_it",
    ),
    (
        "src/fatal.rs",
        "start_through_a_starter",
        "an_armed_game_has_no_child_and_a_killed_watcher_leaves_none_under_it",
    ),
    (
        "src/fatal.rs",
        "leave_the_watcher_to_launchd",
        "an_armed_game_has_no_child_and_a_killed_watcher_leaves_none_under_it",
    ),
    (
        "tests/fatal.rs",
        "watch_for_exit",
        "an_armed_game_has_no_child_and_a_killed_watcher_leaves_none_under_it",
    ),
    (
        "tests/fatal.rs",
        "block_until_exit",
        "an_armed_game_has_no_child_and_a_killed_watcher_leaves_none_under_it",
    ),
    ("tests/alert.rs", "alert::copy_window_list", "alert"),
    ("tests/appkit.rs", "appkit::WaitObserver::new", "appkit"),
    (
        "tests/appkit.rs",
        "appkit::workspace_activation_keys",
        "appkit",
    ),
    (
        "tests/appkit.rs",
        "appkit::workspace_interrupt_names",
        "appkit",
    ),
    (
        "tests/appkit.rs",
        "appkit::app_notification_names",
        "appkit",
    ),
    ("tests/appkit.rs", "appkit::observe_notification", "appkit"),
    (
        "tests/appkit.rs",
        "appkit::unobserve_notification",
        "appkit",
    ),
    ("tests/appkit.rs", "appkit::pump_run_loop", "appkit"),
    ("tests/appkit.rs", "appkit::wait_for_app_event", "appkit"),
    (
        "tests/appkit.rs",
        "appkit::peek_application_event",
        "appkit",
    ),
    ("tests/appkit.rs", "appkit::dequeue_any_event", "appkit"),
    ("tests/appkit.rs", "appkit::new_cover_window", "appkit"),
    ("tests/appkit.rs", "appkit::new_control_window", "appkit"),
    ("tests/appkit.rs", "appkit::cast_cf_dict", "appkit"),
    ("tests/appkit.rs", "appkit::copy_window_list", "appkit"),
    ("tests/appkit.rs", "appkit::bounds_from_dict", "appkit"),
    ("tests/appkit.rs", "appkit::running_app_pid", "appkit"),
    (
        "tests/offscreen.rs",
        "copy_window_list",
        "a_cargo_test_run_owns_no_window_through_a_whole_run",
    ),
    ("src/label.rs", "show_text", "appkit"),
    (
        "src/device.rs",
        "read_sysctl_string",
        "sysctl_reads_names_and_reports_each_reason_for_an_unknown_one",
    ),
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
        "metal_timestamps_cover_split_submissions_and_a_full_ring",
    ),
    (
        "src/encode.rs",
        "sample_pass_edges",
        "metal_timestamps_cover_split_submissions_and_a_full_ring",
    ),
    (
        "src/timing.rs",
        "describe_samples",
        "metal_timestamps_cover_split_submissions_and_a_full_ring",
    ),
    (
        "src/timing.rs",
        "resolved",
        "metal_timestamps_cover_split_submissions_and_a_full_ring",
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
