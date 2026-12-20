use std::env;
use std::path::PathBuf;
use std::process::Command;

const SHADERS: &[(&str, &[&str], &str)] = &[
    ("mesh.vert", &[], "mesh.vert.spv"),
    ("mesh.frag", &[], "mesh.frag.spv"),
    ("sprite.vert", &[], "sprite.vert.spv"),
    ("paint.frag", &[], "sprite.frag.spv"),
    ("model.vert", &[], "rigid.vert.spv"),
    ("model.vert", &["-DSKINNED"], "skinned.vert.spv"),
    ("paint.frag", &["-DMODEL"], "model.frag.spv"),
    ("present.vert", &[], "present.vert.spv"),
    ("present.frag", &[], "present.frag.spv"),
];

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    for &(source, defines, output) in SHADERS {
        let source = format!("shaders/{source}");
        println!("cargo:rerun-if-changed={source}");
        let status = Command::new("glslc")
            .args(["--target-env=vulkan1.3", "-O"])
            .args(defines)
            .args([&source, "-o"])
            .arg(out.join(output))
            .status()
            .expect("glslc from shaderc compiles the Vulkan shaders");
        assert!(status.success(), "glslc failed on {source}");
    }
}
