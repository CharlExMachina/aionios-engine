//! ABI check against what a C compiler sees through the system Vulkan headers:
//!
//! - every generated struct/union: size, alignment, and for every non-bitfield
//!   member its offset, size and type;
//! - the bitfield struct (`VkAccelerationStructureInstanceKHR`): the bytes of
//!   the whole struct with every bitfield set to a test pattern;
//! - every handle/enum/bitmask type: size and alignment;
//! - every `PFN_*` command and callback type: its full signature;
//! - every enum and flag value and constant (floats by bit pattern).
//!
//! `tests/generated/abi_check.c` and `tests/generated/abi_layout.rs` are both
//! produced by the generator, from the same list. Member and signature types
//! are not taken from the generator: the test reads the Rust types the
//! compiler sees (`std::any::type_name`), spells them in C and has the C
//! compiler assert (`__builtin_types_compatible_p`) that each matches the
//! header's declaration. Rust `i8` may be C `char` or `signed char`, and an
//! array parameter (`*const [f32; 4]`) is compared as the pointer it decays to
//! in C.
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

/// What the Rust side checks: lines compared one to one with the C program's
/// output, and the Rust type of every member and `PFN_*`, which become C
/// type assertions.
struct RustSide {
    lines: Vec<String>,
    /// (C expression of the header's type, label, Rust `type_name`).
    types: Vec<(String, String, &'static str)>,
}

/// Record offset, size and type of one member. A function of its own so the
/// value it inspects lives in this frame only (one `layout!` per struct, all
/// inlined into one function, would otherwise need thousands of stack slots).
fn member<T, F>(
    out: &mut Vec<String>,
    types: &mut Vec<(String, String, &'static str)>,
    ty: &str,
    field: &str,
    offset: usize,
    project: fn(*const T) -> *const F,
) {
    let field = field.trim_start_matches("r#");
    out.push(format!("O {ty}.{field} {offset}"));
    let value = std::mem::MaybeUninit::<T>::uninit();
    // The projection reads nothing; it only computes the field's address.
    let _ = project(value.as_ptr());
    out.push(format!("M {ty}.{field} {}", size_of::<F>()));
    types.push((
        format!("__typeof__((({ty} *)0)->{field})"),
        format!("{ty}.{field}"),
        std::any::type_name::<F>(),
    ));
}

fn rust_side() -> RustSide {
    let mut out: Vec<String> = Vec::new();
    let mut types: Vec<(String, String, &'static str)> = Vec::new();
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
                member::<$t, _>(
                    &mut out,
                    &mut types,
                    stringify!($t),
                    stringify!($f),
                    offset_of!($t, $f),
                    // SAFETY: only the field's address is taken; nothing is read.
                    |p| unsafe { std::ptr::addr_of!((*p).$f) },
                );
            )*
        };
    }
    macro_rules! pfn {
        ($p:ident) => {
            types.push((
                stringify!($p).to_string(),
                stringify!($p).to_string(),
                std::any::type_name::<$p>(),
            ));
        };
    }
    macro_rules! bitfields {
        ($t:ident; $($f:ident = $v:literal),+) => {{
            let mut value = std::mem::MaybeUninit::<$t>::zeroed();
            let p = value.as_mut_ptr();
            // SAFETY: writes to fields of a zeroed, properly aligned value.
            $( unsafe { std::ptr::addr_of_mut!((*p).$f).write($v) }; )+
            // SAFETY: every byte is initialised (zeroed, then field writes).
            let bytes = unsafe {
                std::slice::from_raw_parts(value.as_ptr().cast::<u8>(), size_of::<$t>())
            };
            let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            out.push(format!("B {} {hex}", stringify!($t)));
        }};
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
            out.push(format!("F {} 0x{:08x}", stringify!($c), $c.to_bits()));
        };
    }
    macro_rules! ext_name {
        ($c:ident) => {
            out.push(format!("X {} {}", stringify!($c), $c.to_str().unwrap()));
        };
    }
    include!("generated/abi_layout.rs");
    RustSide { lines: out, types }
}

// Rust type names (`std::any::type_name`) turned back into C type names, so the
// C compiler can check each against the header's own declaration. This is
// independent of the generator: it reads the types the Rust compiler sees.

#[derive(Debug, Clone)]
enum CTy {
    Name(String),
    /// Pointer; `true` when the pointee is const (`*const T`).
    Ptr(bool, Box<CTy>),
    Array(Box<CTy>, String),
    Fn(Option<Box<CTy>>, Vec<CTy>),
}

struct TyParser<'a> {
    s: &'a str,
}

impl TyParser<'_> {
    fn eat(&mut self, p: &str) -> bool {
        match self.s.strip_prefix(p) {
            Some(rest) => {
                self.s = rest;
                true
            }
            None => false,
        }
    }

    fn ty(&mut self) -> Result<CTy, String> {
        if self.eat("*const ") {
            return Ok(CTy::Ptr(true, Box::new(self.ty()?)));
        }
        if self.eat("*mut ") {
            return Ok(CTy::Ptr(false, Box::new(self.ty()?)));
        }
        if self.eat("[") {
            let el = self.ty()?;
            if !self.eat("; ") {
                return Err(format!("expected `; ` in array at {:?}", self.s));
            }
            let n: String = self.s.chars().take_while(char::is_ascii_digit).collect();
            self.s = &self.s[n.len()..];
            if n.is_empty() || !self.eat("]") {
                return Err(format!("bad array length at {:?}", self.s));
            }
            return Ok(CTy::Array(Box::new(el), n));
        }
        if self.eat("core::option::Option<") {
            // Only nullable function pointers are `Option` in these bindings.
            let inner = self.ty()?;
            if !self.eat(">") {
                return Err(format!("unclosed Option at {:?}", self.s));
            }
            return match inner {
                f @ CTy::Ptr(false, _) if matches!(&f, CTy::Ptr(_, t) if matches!(**t, CTy::Fn(..))) => {
                    Ok(f)
                }
                other => Err(format!("Option of a non-function type {other:?}")),
            };
        }
        if self.eat("unsafe extern \"system\" fn(") {
            let mut params = Vec::new();
            if !self.eat(")") {
                loop {
                    params.push(self.ty()?);
                    if self.eat(")") {
                        break;
                    }
                    if !self.eat(", ") {
                        return Err(format!("expected `, ` in parameters at {:?}", self.s));
                    }
                }
            }
            let ret = if self.eat(" -> ") {
                Some(Box::new(self.ty()?))
            } else {
                None
            };
            return Ok(CTy::Ptr(false, Box::new(CTy::Fn(ret, params))));
        }
        let path: String = self
            .s
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == ':')
            .collect();
        if path.is_empty() {
            return Err(format!("unexpected type syntax at {:?}", self.s));
        }
        self.s = &self.s[path.len()..];
        Ok(CTy::Name(path.rsplit("::").next().unwrap().to_string()))
    }
}

fn parse_rust_type(name: &str) -> Result<CTy, String> {
    let mut p = TyParser { s: name };
    let t = p.ty()?;
    if !p.s.is_empty() {
        return Err(format!("trailing {:?}", p.s));
    }
    Ok(t)
}

/// The C spellings a Rust scalar may stand for. `i8` is both `c_char` and
/// `int8_t`, which C keeps apart (`char` vs `signed char`); likewise `u8` on
/// targets where `char` is unsigned.
fn c_names(rust: &str) -> Vec<String> {
    let one = |s: &str| vec![s.to_string()];
    match rust {
        "c_void" => one("void"),
        "i8" if cfg!(target_arch = "aarch64") => one("signed char"),
        "i8" => vec!["char".into(), "signed char".into()],
        "u8" if cfg!(target_arch = "aarch64") => vec!["uint8_t".into(), "char".into()],
        "u8" => one("uint8_t"),
        "i16" => one("int16_t"),
        "u16" => one("uint16_t"),
        "i32" => one("int32_t"),
        "u32" => one("uint32_t"),
        "i64" => one("int64_t"),
        "u64" => one("uint64_t"),
        "usize" => one("size_t"),
        "isize" => one("ptrdiff_t"),
        "f32" => one("float"),
        "f64" => one("double"),
        n if n.starts_with("wl_") => vec![format!("struct {n}")],
        n => one(n),
    }
}

fn cartesian(parts: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let mut out = vec![Vec::new()];
    for alts in parts {
        out = out
            .into_iter()
            .flat_map(|prefix| {
                alts.iter().map(move |a| {
                    let mut v = prefix.clone();
                    v.push(a.clone());
                    v
                })
            })
            .collect();
    }
    out
}

/// Every C abstract declarator for `t` (more than one when `i8`/`u8` occur),
/// wrapped around `decl`. `konst` qualifies the outermost level.
fn render(t: &CTy, konst: bool, decl: &str) -> Vec<String> {
    let q = if konst { "const " } else { "" };
    match t {
        CTy::Name(n) => c_names(n)
            .into_iter()
            .map(|c| format!("{q}{c} {decl}").trim_end().to_string())
            .collect(),
        CTy::Ptr(pointee_const, to) => {
            let mut d = format!("*{}{decl}", if konst { "const " } else { "" });
            if matches!(**to, CTy::Array(..) | CTy::Fn(..)) {
                d = format!("({d})");
            }
            render(to, *pointee_const, &d)
        }
        CTy::Array(el, n) => render(el, konst, &format!("{decl}[{n}]")),
        CTy::Fn(ret, params) => {
            let parts: Vec<Vec<String>> = params
                .iter()
                .map(|p| match p {
                    // C array parameters decay to a pointer to the element
                    // (`const float blendConstants[4]`); Rust keeps the length.
                    CTy::Ptr(c, to) => match &**to {
                        CTy::Array(el, _) => render(&CTy::Ptr(*c, el.clone()), false, ""),
                        _ => render(p, false, ""),
                    },
                    _ => render(p, false, ""),
                })
                .collect();
            let void = CTy::Name("c_void".into());
            let ret = ret.as_deref().unwrap_or(&void);
            cartesian(parts)
                .into_iter()
                .flat_map(|ps| {
                    let list = if ps.is_empty() {
                        "void".to_string()
                    } else {
                        ps.join(", ")
                    };
                    render(ret, false, &format!("{decl}({list})"))
                })
                .collect()
        }
    }
}

/// C file asserting that every header type equals the Rust type turned into C.
fn type_assertions(types: &[(String, String, &'static str)]) -> Result<String, String> {
    let mut c = String::from(
        "#include <stddef.h>\n#include <stdint.h>\n#include <vulkan/vulkan_core.h>\n#include <vulkan/vulkan_wayland.h>\n\n",
    );
    for (header_ty, label, rust) in types {
        let t = parse_rust_type(rust).map_err(|e| format!("{label}: cannot read `{rust}`: {e}"))?;
        let alts = render(&t, false, "");
        if alts.len() > 64 {
            return Err(format!("{label}: too many C spellings for `{rust}`"));
        }
        let test: Vec<String> = alts
            .iter()
            .map(|a| format!("__builtin_types_compatible_p({header_ty}, {a})"))
            .collect();
        let msg = format!("{label}: Rust `{rust}` is not C `{}`", alts[0]).replace('"', "\\\"");
        c.push_str(&format!(
            "_Static_assert({}, \"{msg}\");\n",
            test.join(" || ")
        ));
    }
    Ok(c)
}

/// Compile the type assertions; returns the failed assertions' messages.
fn check_types(types: &[(String, String, &'static str)]) -> Result<Vec<String>, String> {
    let src = out_dir().join("abi_types.c");
    std::fs::write(&src, type_assertions(types)?).expect("write abi_types.c");
    let out = compiler()?
        .arg("-fsyntax-only")
        .arg(&src)
        .output()
        .map_err(|e| format!("cannot run the C compiler: {e}"))?;
    if out.status.success() {
        return Ok(Vec::new());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let failed: Vec<String> = err
        .lines()
        .filter(|l| l.contains("static assertion failed") || l.contains("static_assert failed"))
        .map(|l| l.trim().to_string())
        .collect();
    if failed.is_empty() {
        return Err(format!("compiling {} failed:\n{err}", src.display()));
    }
    Ok(failed)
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

fn keyed(lines: &[String], side: &str) -> BTreeMap<String, String> {
    let map: BTreeMap<String, String> = lines
        .iter()
        .map(|l| {
            let mut it = l.splitn(3, ' ');
            let kind = it.next().unwrap_or("");
            let key = it.next().unwrap_or("");
            let rest = it.next().unwrap_or("");
            (format!("{kind} {key}"), rest.to_string())
        })
        .collect();
    // A repeated key would silently hide one of its values.
    assert_eq!(
        map.len(),
        lines.len(),
        "{side} side printed {} duplicate keys",
        lines.len() - map.len()
    );
    map
}

#[test]
fn rust_layouts_and_values_match_c_headers() {
    let required = support::env_flag(REQUIRE);
    if let Err(reason) = headers_match() {
        let by = required.then_some("AION_VK_ABI_REQUIRE=1");
        support::skip("ABI check", REQUIRE, by, &reason);
        return;
    }
    let rust = rust_side();
    let c = c_lines();
    assert_eq!(
        rust.lines.len(),
        c.len(),
        "Rust and C checked a different number of items"
    );
    let (r, c) = (keyed(&rust.lines, "Rust"), keyed(&c, "C"));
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
    let failed = check_types(&rust.types).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        failed.is_empty(),
        "{} of {} member/function types differ from the C headers:\n{}",
        failed.len(),
        rust.types.len(),
        failed.join("\n")
    );
    let count = |p: &str| r.keys().filter(|k| k.starts_with(p)).count();
    let pfns = rust
        .types
        .iter()
        .filter(|t| t.1.starts_with("PFN_"))
        .count();
    println!(
        "ABI check: {} type layouts, {} member offsets, {} member sizes, {} member types, {} function pointer types, {} bitfield byte patterns, {} enum/flag/constant values, {} float constants (bit patterns), {} extension names: all match C",
        count("S "),
        count("O "),
        count("M "),
        rust.types.len() - pfns,
        pfns,
        count("B "),
        count("V "),
        count("F "),
        count("X ")
    );
}
