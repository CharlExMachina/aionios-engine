//! ABI check: every generated struct/union (size, alignment, every non-bitfield
//! member offset), every handle/enum/bitmask type (size, alignment), every
//! enum and flag value, and every constant is compared with what a C compiler
//! sees through the system Vulkan headers.
//!
//! `tests/generated/abi_check.c` and `tests/generated/abi_layout.rs` are both
//! produced by the generator, from the same list.
//!
//! Linux only. The headers must be exactly the registry's version
//! (`VK_HEADER_VERSION_COMPLETE`, 1.4.363). Without a C compiler, without the
//! headers, or with headers of another version, the test is skipped with the
//! reason, unless `AION_VK_ABI_REQUIRE=1` (the Vulkan CI job), which turns
//! each of those into a failure. `AION_VK_INCLUDE_DIR=<dir>` makes the check
//! use `<dir>/vulkan/*.h` (searched before the system include path).

#![cfg(target_os = "linux")]
#![allow(non_snake_case)]

mod support;

use std::collections::BTreeMap;
use std::mem::{align_of, offset_of, size_of};
use std::path::{Path, PathBuf};
use std::process::Command;

use aion_vk_sys::*;

fn rust_lines() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    macro_rules! header {
        ($v:literal) => {
            assert_eq!(VK_HEADER_VERSION, $v);
            out.push(format!("H {}", $v));
        };
    }
    macro_rules! layout {
        ($t:ident; $($f:ident),*) => {
            out.push(format!("S {} {} {}", stringify!($t), size_of::<$t>(), align_of::<$t>()));
            $(
                out.push(format!(
                    "O {}.{} {}",
                    stringify!($t),
                    stringify!($f).trim_start_matches("r#"),
                    offset_of!($t, $f)
                ));
            )*
        };
    }
    macro_rules! value {
        ($t:ident, $v:ident, $c:ident) => {
            out.push(format!("V {} {}", stringify!($c), $t::$v.0 as i64));
        };
    }
    macro_rules! flag {
        ($t:ident, $v:ident, $c:ident) => {
            out.push(format!("V {} {}", stringify!($c), $t::$v.0 as u64));
        };
    }
    macro_rules! constant {
        ($c:ident) => {
            out.push(format!("V {} {}", stringify!($c), $c as u64));
        };
    }
    macro_rules! constant_f {
        ($c:ident) => {
            out.push(format!("F {} {}", stringify!($c), $c));
        };
    }
    macro_rules! ext_name {
        ($c:ident) => {
            out.push(format!("X {} {}", stringify!($c), $c.to_str().unwrap()));
        };
    }
    include!("generated/abi_layout.rs");
    out
}

const REQUIRE: &str = "AION_VK_ABI_REQUIRE";

fn target_triple() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "x86_64-unknown-linux-gnu"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64-unknown-linux-gnu"
    } else {
        "unsupported"
    }
}

fn out_dir() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aion-vk-sys-abi");
    std::fs::create_dir_all(&dir).expect("create tmp dir");
    dir
}

/// The C compiler, with `AION_VK_INCLUDE_DIR` first on the include path.
fn compiler() -> Result<Command, String> {
    if target_triple() == "unsupported" {
        return Err(format!(
            "the ABI check is wired up for Linux x86_64 and aarch64 only, not {}",
            std::env::consts::ARCH
        ));
    }
    let tool = cc::Build::new()
        .cargo_metadata(false)
        .cargo_warnings(false)
        .target(target_triple())
        .host(target_triple())
        .opt_level(0)
        .out_dir(out_dir())
        .std("c11")
        .try_get_compiler()
        .map_err(|e| format!("no C compiler: {e}"))?;
    let mut cmd = tool.to_command();
    if let Some(dir) = std::env::var_os("AION_VK_INCLUDE_DIR") {
        cmd.arg("-I").arg(dir);
    }
    Ok(cmd)
}

/// Compile and run `source`, returning its standard output.
fn compile_and_run(name: &str, source: &Path) -> Result<String, String> {
    let exe = out_dir().join(name);
    let out = compiler()?
        .arg(source)
        .arg("-o")
        .arg(&exe)
        .output()
        .map_err(|e| format!("cannot run the C compiler: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "compiling {} failed:\n{}",
            source.display(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let run = Command::new(&exe)
        .output()
        .map_err(|e| format!("cannot run {}: {e}", exe.display()))?;
    if !run.status.success() {
        return Err(format!("{} exited with {}", exe.display(), run.status));
    }
    String::from_utf8(run.stdout).map_err(|e| e.to_string())
}

fn version(v: u32) -> String {
    format!(
        "{}.{}.{} (variant {})",
        VK_API_VERSION_MAJOR(v),
        VK_API_VERSION_MINOR(v),
        VK_API_VERSION_PATCH(v),
        VK_API_VERSION_VARIANT(v)
    )
}

/// Find the Vulkan headers and check their complete version.
fn headers_match() -> Result<(), String> {
    if let Some(dir) = std::env::var_os("AION_VK_INCLUDE_DIR") {
        let core = Path::new(&dir).join("vulkan/vulkan_core.h");
        if !core.is_file() {
            return Err(format!(
                "AION_VK_INCLUDE_DIR is set but {} does not exist",
                core.display()
            ));
        }
    }
    let probe = out_dir().join("header_probe.c");
    std::fs::write(
        &probe,
        "#include <stdio.h>\n#include <vulkan/vulkan_core.h>\n#include <vulkan/vulkan_wayland.h>\n\
         int main(void) {\n\
         #ifdef VK_HEADER_VERSION_COMPLETE\n    printf(\"%u\\n\", (unsigned)VK_HEADER_VERSION_COMPLETE);\n\
         #else\n    printf(\"old %u\\n\", (unsigned)VK_HEADER_VERSION);\n#endif\n    return 0;\n}\n",
    )
    .expect("write header probe");
    let out = compile_and_run("header_probe", &probe).map_err(|e| {
        let first = e
            .lines()
            .find(|l| l.contains("error") || l.contains("fatal"))
            .unwrap_or(e.lines().next().unwrap_or(""))
            .trim()
            .to_string();
        format!(
            "the Vulkan C headers are not usable ({first}); install the headers for {} \
             (Arch: vulkan-headers, Debian/Ubuntu: libvulkan-dev of the same version)",
            version(VK_HEADER_VERSION_COMPLETE)
        )
    })?;
    let line = out.trim();
    let found: u32 = match line.strip_prefix("old ") {
        Some(patch) => {
            return Err(format!(
                "the installed Vulkan headers are too old (VK_HEADER_VERSION {patch}, no \
                 VK_HEADER_VERSION_COMPLETE); the bindings are {}",
                version(VK_HEADER_VERSION_COMPLETE)
            ));
        }
        None => line
            .parse()
            .map_err(|e| format!("header probe printed {line:?}: {e}"))?,
    };
    if found != VK_HEADER_VERSION_COMPLETE {
        return Err(format!(
            "the installed Vulkan headers are {}, the bindings are generated from {}",
            version(found),
            version(VK_HEADER_VERSION_COMPLETE)
        ));
    }
    Ok(())
}

fn c_lines() -> Vec<String> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/generated/abi_check.c");
    compile_and_run("abi_check", &src)
        .unwrap_or_else(|e| panic!("{e}"))
        .lines()
        .map(str::to_string)
        .collect()
}

fn keyed(lines: &[String]) -> BTreeMap<String, String> {
    lines
        .iter()
        .map(|l| {
            let mut it = l.splitn(3, ' ');
            let kind = it.next().unwrap_or("");
            let key = it.next().unwrap_or("");
            let rest = it.next().unwrap_or("");
            (format!("{kind} {key}"), rest.to_string())
        })
        .collect()
}

#[test]
fn rust_layouts_and_values_match_c_headers() {
    let required = support::env_flag(REQUIRE);
    if let Err(reason) = headers_match() {
        let by = required.then_some("AION_VK_ABI_REQUIRE=1");
        support::skip("ABI check", REQUIRE, by, &reason);
        return;
    }
    let rust = rust_lines();
    let c = c_lines();
    assert_eq!(
        rust.len(),
        c.len(),
        "Rust and C checked a different number of items"
    );
    let (r, c) = (keyed(&rust), keyed(&c));
    let mut mismatches = Vec::new();
    for (key, rv) in &r {
        match c.get(key) {
            Some(cv) if cv == rv => {}
            Some(cv) => mismatches.push(format!("{key}: rust {rv} vs C {cv}")),
            None => mismatches.push(format!("{key}: missing on the C side")),
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} ABI mismatches:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
    let count = |p: &str| r.keys().filter(|k| k.starts_with(p)).count();
    println!(
        "ABI check: {} type layouts, {} member offsets, {} enum/flag/constant values, {} float constants, {} extension names: all match C",
        count("S "),
        count("O "),
        count("V "),
        count("F "),
        count("X ")
    );
}
