#[test]
fn browser_presentation() {
    let result = std::process::Command::new("node")
        .args([
            "--test",
            "tests/color.test.mjs",
            "tests/controls.test.mjs",
            "tests/display.test.mjs",
            "tests/scene.test.mjs",
        ])
        .status()
        .expect("Node runs the player tests");
    assert!(result.success());
}
