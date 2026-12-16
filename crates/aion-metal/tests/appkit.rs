#![cfg(target_os = "macos")]

#[test]
fn appkit_window_opens_translates_posted_events_and_closes() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_aion-metal-appkit"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
