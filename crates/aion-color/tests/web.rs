use std::process::Command;

#[test]
fn web_output_passes_its_node_suite() {
    let suite = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/output.test.mjs");
    let status = Command::new("node")
        .args(["--test", suite])
        .status()
        .expect("node runs crates/aion-color/tests/output.test.mjs");
    assert!(status.success());
}
