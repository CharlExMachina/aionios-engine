use std::process::Command;

#[test]
fn web_dev_passes_its_node_suite() {
    let suite = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/web.test.mjs");
    let status = Command::new("node")
        .args(["--test", suite])
        .status()
        .expect("node runs crates/aion-build/tests/web.test.mjs");
    assert!(status.success());
}
