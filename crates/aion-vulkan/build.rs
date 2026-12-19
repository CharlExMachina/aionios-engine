use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    for stage in ["vert", "frag"] {
        let source = format!("shaders/mesh.{stage}");
        println!("cargo:rerun-if-changed={source}");
        let status = Command::new("glslc")
            .args(["--target-env=vulkan1.3", "-O", &source, "-o"])
            .arg(out.join(format!("mesh.{stage}.spv")))
            .status()
            .expect("glslc from shaderc compiles the Vulkan shaders");
        assert!(status.success(), "glslc failed on {source}");
    }
}
