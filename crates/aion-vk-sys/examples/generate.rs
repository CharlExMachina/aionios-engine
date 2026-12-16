//! Regenerate `src/generated/` and `tests/generated/` from `registry/vk.xml`.
//!
//! `RUSTUP_TOOLCHAIN=1.99.1 cargo run -p aion-vk-sys --example generate`

#[path = "../gen/mod.rs"]
mod generator;

use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let xml = std::fs::read_to_string(root.join("registry/vk.xml")).expect("read registry/vk.xml");
    let files = match generator::generate(&xml) {
        Ok(files) => files,
        Err(e) => {
            eprintln!("generate: {e}");
            std::process::exit(1);
        }
    };
    for f in &files {
        let path = root.join(f.path);
        std::fs::create_dir_all(path.parent().unwrap()).expect("create output directory");
        let unchanged = std::fs::read_to_string(&path).is_ok_and(|old| old == f.contents);
        if !unchanged {
            std::fs::write(&path, &f.contents).expect("write generated file");
        }
        println!(
            "{} {} ({} lines)",
            if unchanged { "unchanged" } else { "wrote    " },
            f.path,
            f.contents.lines().count()
        );
    }
}
