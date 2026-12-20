fn main() {
    let mut hash = blake3::Hasher::new();
    for source in [
        include_str!("src/calc.rs"),
        include_str!("src/fixed.rs"),
        include_str!("src/vec3.rs"),
        include_str!("src/wide.rs"),
    ] {
        let code = source.split("#[cfg(test)]").next().unwrap();
        hash.update(&(code.len() as u64).to_le_bytes())
            .update(code.as_bytes());
    }
    println!(
        "cargo:rustc-env=AION_MATH_RULES={}",
        hash.finalize().to_hex()
    );
}
