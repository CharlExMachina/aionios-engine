//! ABI check: every generated struct/union (size, alignment, every non-bitfield
//! member offset), every handle/enum/bitmask type (size, alignment), every
//! enum and flag value, and every constant is compared with what a C compiler
//! sees through the system Vulkan headers (`/usr/include/vulkan`, which must be
//! the same version as the vendored registry; the C file `#error`s otherwise).
//!
//! `tests/generated/abi_check.c` and `tests/generated/abi_layout.rs` are both
//! produced by the generator, from the same list.

#![allow(non_snake_case)]

use std::collections::BTreeMap;
use std::mem::{align_of, offset_of, size_of};
use std::path::Path;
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

fn target_triple() -> &'static str {
    if cfg!(all(target_arch = "x86_64", target_os = "linux")) {
        "x86_64-unknown-linux-gnu"
    } else if cfg!(all(target_arch = "aarch64", target_os = "linux")) {
        "aarch64-unknown-linux-gnu"
    } else {
        panic!("ABI check is only wired up for Linux x86_64/aarch64")
    }
}

fn c_lines() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = root.join("tests/generated/abi_check.c");
    let out_dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aion-vk-sys-abi");
    std::fs::create_dir_all(&out_dir).expect("create tmp dir");
    let exe = out_dir.join("abi_check");
    let compiler = cc::Build::new()
        .cargo_metadata(false)
        .cargo_warnings(false)
        .target(target_triple())
        .host(target_triple())
        .opt_level(0)
        .out_dir(&out_dir)
        .std("c11")
        .get_compiler();
    let status = compiler
        .to_command()
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .status()
        .expect("run C compiler");
    assert!(status.success(), "compiling {} failed", src.display());
    let output = Command::new(&exe).output().expect("run abi_check");
    assert!(
        output.status.success(),
        "abi_check exited with {}",
        output.status
    );
    String::from_utf8(output.stdout)
        .expect("utf-8")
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
