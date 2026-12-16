use aion_check::{Repo, scan};
use std::path::PathBuf;

#[test]
fn engine_tree_has_no_findings() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let found: Vec<String> = scan(&root, Repo::Engine)
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert!(found.is_empty(), "{}", found.join("\n"));
}
