use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::registry::{CType, Command, EnumEntry, EnumVal, Member, TypeKind};
use super::{GeneratedFile, Selection};

const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen",
];

fn ident(name: &str) -> String {
    if KEYWORDS.contains(&name) {
        format!("r#{name}")
    } else {
        name.to_string()
    }
}

fn scalar(base: &str) -> String {
    match base {
        "void" => "c_void",
        "char" => "c_char",
        "int" => "c_int",
        "float" => "f32",
        "double" => "f64",
        "int8_t" => "i8",
        "uint8_t" => "u8",
        "int16_t" => "i16",
        "uint16_t" => "u16",
        "int32_t" => "i32",
        "uint32_t" => "u32",
        "int64_t" => "i64",
        "uint64_t" => "u64",
        "size_t" => "usize",
        other => other,
    }
    .to_string()
}

struct Ctx<'s, 'r> {
    sel: &'s Selection<'r>,
    tags: Vec<String>,
    value_names: BTreeMap<String, (String, String)>,
    flags_struct: BTreeMap<String, String>,
}

impl Ctx<'_, '_> {
    fn kind(&self, name: &str) -> Option<&TypeKind> {
        self.sel.reg.ty(name).map(|t| &t.kind)
    }

    fn is_funcptr(&self, name: &str) -> bool {
        match self.kind(name) {
            Some(TypeKind::FuncPointer { .. }) => true,
            Some(TypeKind::Alias(t)) => self.is_funcptr(t),
            _ => false,
        }
    }

    fn base(&self, c: &CType) -> String {
        let s = scalar(&c.base);
        if self.is_funcptr(&c.base) {
            format!("Option<{s}>")
        } else {
            s
        }
    }

    fn with_ptrs(&self, c: &CType) -> String {
        let mut t = self.base(c);
        let mut pointee_const = c.base_const;
        for &next_const in &c.ptrs {
            t = format!("*{} {t}", if pointee_const { "const" } else { "mut" });
            pointee_const = next_const;
        }
        t
    }

    fn field_type(&self, c: &CType) -> String {
        let mut t = self.with_ptrs(c);
        for dim in c.arrays.iter().rev() {
            t = format!("[{t}; {}]", dim_expr(dim));
        }
        t
    }

    fn param_type(&self, c: &CType) -> String {
        if c.arrays.is_empty() {
            return self.with_ptrs(c);
        }
        let mut t = self.with_ptrs(c);
        for dim in c.arrays.iter().rev() {
            t = format!("[{t}; {}]", dim_expr(dim));
        }
        format!("*{} {t}", if c.base_const { "const" } else { "mut" })
    }

    fn ret_type(&self, c: &CType) -> String {
        if c.base == "void" && c.ptrs.is_empty() {
            String::new()
        } else {
            format!(" -> {}", self.with_ptrs(c))
        }
    }

    fn needs_default(&self, name: &str) -> bool {
        match self.kind(name) {
            Some(TypeKind::Alias(t)) => self.needs_default(t),
            Some(TypeKind::Struct {
                members,
                union: false,
                ..
            }) => members.iter().any(|m| {
                (m.name == "sType" && m.values.is_some())
                    || (m.ty.ptrs.is_empty()
                        && m.bitfield.is_none()
                        && self.needs_default(&m.ty.base))
            }),
            _ => false,
        }
    }

    fn tag_of<'a>(&'a self, name: &str) -> Option<&'a str> {
        self.tags
            .iter()
            .filter(|t| {
                name.len() > t.len()
                    && name.ends_with(t.as_str())
                    && name[..name.len() - t.len()]
                        .chars()
                        .last()
                        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            })
            .max_by_key(|t| t.len())
            .map(String::as_str)
    }
}

fn dim_expr(dim: &str) -> String {
    if dim.chars().all(|c| c.is_ascii_digit()) {
        dim.to_string()
    } else {
        format!("{dim} as usize")
    }
}

fn words(camel: &str) -> Vec<String> {
    let chars: Vec<char> = camel.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev = if i > 0 { Some(chars[i - 1]) } else { None };
        let next = chars.get(i + 1).copied();
        let boundary = match prev {
            None => false,
            Some(p) => {
                (c.is_ascii_uppercase() && (p.is_ascii_lowercase() || p.is_ascii_digit()))
                    || (c.is_ascii_digit() && p.is_ascii_alphabetic())
                    || (c.is_ascii_uppercase()
                        && p.is_ascii_uppercase()
                        && next.is_some_and(|n| n.is_ascii_lowercase()))
            }
        };
        if boundary && !cur.is_empty() {
            out.push(cur.to_ascii_uppercase());
            cur.clear();
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur.to_ascii_uppercase());
    }
    out
}

fn value_const_name(ctx: &Ctx, ty: &str, value: &str, bitmask: bool) -> String {
    let tag = ctx.tag_of(ty);
    let mut base = ty.strip_prefix("Vk").unwrap_or(ty).to_string();
    if let Some(t) = tag {
        base.truncate(base.len() - t.len());
    }
    let base = base.replacen("FlagBits", "", 1);
    let tw = words(&base);
    let mut vw: Vec<&str> = value.split('_').collect();
    if vw.first() == Some(&"VK") {
        vw.remove(0);
    }
    if let Some(t) = tag
        && vw.len() > 1
        && vw.last() == Some(&t)
    {
        vw.pop();
    }
    if bitmask && vw.len() > 1 && vw.last() == Some(&"BIT") {
        vw.pop();
    }
    let full_match = vw.len() > tw.len() && tw.iter().zip(&vw).all(|(a, b)| a == b);
    let rest: Vec<&str> = if full_match {
        vw[tw.len()..].to_vec()
    } else {
        vw.clone()
    };
    let mut name = rest.join("_");
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        let prefix = if full_match {
            tw.last().cloned().unwrap_or_default()
        } else {
            "VALUE".into()
        };
        name = format!("{prefix}_{name}");
    }
    name
}

fn enum_is_bitmask(ctx: &Ctx, name: &str) -> bool {
    match ctx.sel.reg.enums.get(name) {
        Some(b) => b.bitmask,
        None => name.contains("FlagBits"),
    }
}

fn enum_is_64(ctx: &Ctx, name: &str) -> bool {
    ctx.sel.reg.enums.get(name).is_some_and(|b| b.bitwidth64)
}

type Resolved = Vec<(String, String, Result<i128, String>)>;

fn resolve_values(ctx: &Ctx, ty: &str, entries: &[EnumEntry]) -> Result<Resolved, String> {
    let bitmask = enum_is_bitmask(ctx, ty);
    let mut out: Resolved = Vec::new();
    let mut by_rust: BTreeMap<String, usize> = BTreeMap::new();
    let mut c_to_rust: BTreeMap<String, String> = BTreeMap::new();
    for e in entries {
        c_to_rust.insert(e.name.clone(), value_const_name(ctx, ty, &e.name, bitmask));
    }
    let lookup_int = |name: &str| -> Option<i128> {
        let mut cur = name.to_string();
        for _ in 0..8 {
            let e = entries.iter().find(|e| e.name == cur)?;
            match &e.val {
                EnumVal::Int(v) => return Some(*v),
                EnumVal::Alias(a) => cur = a.clone(),
            }
        }
        None
    };
    for e in entries {
        let rust = c_to_rust[&e.name].clone();
        let val = match &e.val {
            EnumVal::Int(v) => Ok(*v),
            EnumVal::Alias(a) => match c_to_rust.get(a) {
                Some(r) if *r != rust => Err(r.clone()),
                _ => Ok(lookup_int(a)
                    .ok_or_else(|| format!("{ty}: alias {} -> {a} unresolved", e.name))?),
            },
        };
        if let Some(&i) = by_rust.get(&rust) {
            let prev = &out[i].2;
            let same = match (prev, &val) {
                (Ok(a), Ok(b)) => a == b,
                _ => lookup_int(&out[i].0) == lookup_int(&e.name),
            };
            if same {
                continue;
            }
            return Err(format!(
                "{ty}: {} and {} both map to `{rust}` with different values",
                out[i].0, e.name
            ));
        }
        by_rust.insert(rust.clone(), out.len());
        out.push((e.name.clone(), rust, val));
    }
    Ok(out)
}

fn fmt_int(v: i128, bitmask: bool) -> String {
    if bitmask {
        format!("0x{v:x}")
    } else {
        v.to_string()
    }
}

pub fn emit(sel: &Selection) -> Result<Vec<GeneratedFile>, String> {
    let mut ctx = Ctx {
        sel,
        tags: sel.reg.tags.clone(),
        value_names: BTreeMap::new(),
        flags_struct: BTreeMap::new(),
    };
    for t in &sel.reg.types {
        if !sel.types.contains(&t.name) {
            continue;
        }
        if let TypeKind::Bitmask { bits: Some(b), .. } = &t.kind {
            ctx.flags_struct.insert(b.clone(), t.name.clone());
        }
    }
    let mut resolved: BTreeMap<String, Resolved> = BTreeMap::new();
    for (ty, entries) in &sel.enum_values {
        let r = resolve_values(&ctx, ty, entries)?;
        let owner = ctx
            .flags_struct
            .get(ty)
            .cloned()
            .unwrap_or_else(|| ty.clone());
        for (c, rust, _) in &r {
            ctx.value_names
                .insert(c.clone(), (owner.clone(), rust.clone()));
        }
        resolved.insert(ty.clone(), r);
    }

    let ordered: Vec<&str> = sel
        .reg
        .types
        .iter()
        .filter(|t| sel.types.contains(&t.name))
        .map(|t| t.name.as_str())
        .collect();

    let mut abi = Abi::default();

    let constants = emit_constants(&ctx, &mut abi);
    let basetypes = emit_basetypes(&ctx, &ordered);
    let handles = emit_handles(&ctx, &ordered, &mut abi)?;
    let enums = emit_enums(&ctx, &ordered, &resolved, &mut abi);
    let bitmasks = emit_bitmasks(&ctx, &ordered, &resolved, &mut abi);
    let mut nested = Vec::new();
    let structs = emit_structs(&ctx, &ordered, &mut abi, &mut nested)?;
    let aliases = emit_aliases(&ctx, &ordered);
    let funcpointers = emit_funcpointers(&ctx, &ordered, &mut abi);
    let commands = emit_commands(&ctx, &mut abi);
    let dispatch = emit_dispatch(&ctx)?;
    let extensions = emit_extensions(&ctx)?;

    let modules = [
        ("constants", "src/generated/constants.rs", constants),
        ("basetypes", "src/generated/basetypes.rs", basetypes),
        ("handles", "src/generated/handles.rs", handles),
        ("enums", "src/generated/enums.rs", enums),
        ("bitmasks", "src/generated/bitmasks.rs", bitmasks),
        ("structs", "src/generated/structs.rs", structs),
        ("aliases", "src/generated/aliases.rs", aliases),
        (
            "funcpointers",
            "src/generated/funcpointers.rs",
            funcpointers,
        ),
        ("commands", "src/generated/commands.rs", commands),
        ("dispatch", "src/generated/dispatch.rs", dispatch),
        ("extensions", "src/generated/extensions.rs", extensions),
    ];
    let defined: Vec<BTreeSet<String>> = modules.iter().map(|(_, _, b)| defined_names(b)).collect();
    let mut crate_names: BTreeSet<String> =
        CRATE_ROOT_NAMES.iter().map(|n| n.to_string()).collect();
    for d in &defined {
        crate_names.extend(d.iter().cloned());
    }
    let mut module = String::new();
    for (m, _, _) in &modules {
        writeln!(module, "mod {m};").unwrap();
    }
    module.push('\n');
    for (m, _, _) in &modules {
        writeln!(module, "pub use {m}::*;").unwrap();
    }
    let mut files = vec![GeneratedFile {
        path: "src/generated/mod.rs",
        contents: module,
    }];
    for ((_, path, body), own) in modules.into_iter().zip(&defined) {
        let imports_crate = identifiers(&body)
            .iter()
            .any(|id| crate_names.contains(*id) && !own.contains(*id));
        let contents = if imports_crate {
            format!("use crate::*;\n\n{body}")
        } else {
            body
        };
        files.push(GeneratedFile { path, contents });
    }

    let complete = sel
        .reg
        .header_version_complete
        .ok_or("VK_HEADER_VERSION_COMPLETE missing")?;
    let (abi_c, abi_rs) = abi.render(sel.reg.header_version, complete);

    files.extend([
        GeneratedFile {
            path: "tests/generated/abi_check.c",
            contents: abi_c,
        },
        GeneratedFile {
            path: "tests/generated/abi_layout.rs",
            contents: abi_rs,
        },
        GeneratedFile {
            path: "tests/generated/nested_defaults.rs",
            contents: render_nested(&nested),
        },
    ]);
    Ok(files)
}

const CRATE_ROOT_NAMES: &[&str] = &[
    "c_void",
    "c_char",
    "c_int",
    "VK_MAKE_API_VERSION",
    "GeneratedExtension",
    "ExtensionKind",
];

fn defined_names(body: &str) -> BTreeSet<String> {
    const STARTS: &[&str] = &[
        "pub struct ",
        "pub union ",
        "pub type ",
        "pub const ",
        "vk_handle!(",
        "vk_dispatchable_handle!(",
        "vk_enum!(",
        "vk_bitmask!(",
    ];
    body.lines()
        .filter_map(|line| STARTS.iter().find_map(|p| line.strip_prefix(p)))
        .map(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect()
        })
        .collect()
}

fn identifiers(body: &str) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'"' {
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' {
                i += if bytes[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.insert(&body[start..i]);
        } else {
            i += 1;
        }
    }
    out
}

fn render_nested(lines: &[String]) -> String {
    let mut r = String::from("{\n");
    for l in lines {
        writeln!(r, "    {l}").unwrap();
    }
    r.push_str("}\n");
    r
}

fn emit_constants(ctx: &Ctx, abi: &mut Abi) -> String {
    let mut s = String::new();
    writeln!(
        s,
        "pub const VK_HEADER_VERSION: u32 = {};",
        ctx.sel.reg.header_version
    )
    .unwrap();
    let (variant, major, minor) = ctx
        .sel
        .reg
        .header_version_complete
        .expect("checked by registry::parse");
    writeln!(
        s,
        "pub const VK_HEADER_VERSION_COMPLETE: u32 = VK_MAKE_API_VERSION({variant}, {major}, {minor}, VK_HEADER_VERSION);"
    )
    .unwrap();
    abi.lines
        .push("constant!(VK_HEADER_VERSION_COMPLETE);".into());
    abi.c.push("U(VK_HEADER_VERSION_COMPLETE)".into());
    for (name, rty, expr, _) in &ctx.sel.consts {
        let rty = if rty == "&core::ffi::CStr" {
            "&core::ffi::CStr".to_string()
        } else {
            rty.clone()
        };
        writeln!(s, "pub const {name}: {rty} = {expr};").unwrap();
        match rty.as_str() {
            "&core::ffi::CStr" => abi.lines.push(format!("ext_name!({name});")),
            "f32" => abi.lines.push(format!("constant_f!({name});")),
            _ => abi.lines.push(format!("constant!({name});")),
        }
        if rty == "&core::ffi::CStr" {
            abi.c.push(format!("STR({name})"));
        } else if rty == "f32" {
            abi.c.push(format!("F({name})"));
        } else {
            abi.c.push(format!("U({name})"));
        }
    }
    s
}

fn emit_basetypes(ctx: &Ctx, ordered: &[&str]) -> String {
    let mut s = String::new();
    for name in ordered {
        match ctx.kind(name) {
            Some(TypeKind::Basetype(Some(c))) => {
                writeln!(s, "pub type {name} = {};", ctx.field_type(c)).unwrap();
            }
            Some(TypeKind::External(header)) if header != "vk_platform" => {
                writeln!(s, "#[repr(C)]").unwrap();
                writeln!(s, "pub struct {name} {{").unwrap();
                writeln!(s, "    _opaque: [u8; 0],").unwrap();
                writeln!(s, "    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,").unwrap();
                writeln!(s, "}}").unwrap();
            }
            _ => {}
        }
    }
    s
}

fn emit_handles(ctx: &Ctx, ordered: &[&str], abi: &mut Abi) -> Result<String, String> {
    let mut s = String::new();
    for name in ordered {
        if let Some(TypeKind::Handle {
            dispatchable,
            objtype,
        }) = ctx.kind(name)
        {
            let obj = objtype
                .as_deref()
                .ok_or_else(|| format!("handle {name} without objtypeenum"))?;
            let (owner, rust) = ctx
                .value_names
                .get(obj)
                .ok_or_else(|| format!("{obj} not generated for handle {name}"))?;
            let mac = if *dispatchable {
                "vk_dispatchable_handle"
            } else {
                "vk_handle"
            };
            writeln!(s, "{mac}!({name}, {owner}::{rust});").unwrap();
            abi.layout(name, &[]);
        }
    }
    Ok(s)
}

fn emit_enums(
    ctx: &Ctx,
    ordered: &[&str],
    resolved: &BTreeMap<String, Resolved>,
    abi: &mut Abi,
) -> String {
    let mut s = String::new();
    for name in ordered {
        if !matches!(ctx.kind(name), Some(TypeKind::Enum)) || enum_is_bitmask(ctx, name) {
            continue;
        }
        let values = &resolved[*name];
        writeln!(s, "vk_enum!({name});").unwrap();
        writeln!(s, "impl {name} {{").unwrap();
        for (c, rust, v) in values {
            match v {
                Ok(n) => writeln!(
                    s,
                    "    pub const {rust}: Self = Self({});",
                    fmt_int(*n, false)
                )
                .unwrap(),
                Err(target) => writeln!(s, "    pub const {rust}: Self = Self::{target};").unwrap(),
            }
            abi.lines.push(format!("value!({name}, {rust}, {c});"));
            abi.c.push(format!("V({c})"));
        }
        writeln!(s, "    pub const fn name(self) -> Option<&'static str> {{").unwrap();
        writeln!(s, "        match self.0 {{").unwrap();
        let mut seen = BTreeSet::new();
        for (c, _, v) in values {
            if let Ok(n) = v
                && seen.insert(*n)
            {
                writeln!(s, "            {n} => Some(\"{c}\"),").unwrap();
            }
        }
        writeln!(s, "            _ => None,").unwrap();
        writeln!(s, "        }}").unwrap();
        writeln!(s, "    }}").unwrap();
        writeln!(s, "}}").unwrap();
        abi.layout(name, &[]);
    }
    s
}

fn emit_bitmasks(
    ctx: &Ctx,
    ordered: &[&str],
    resolved: &BTreeMap<String, Resolved>,
    abi: &mut Abi,
) -> String {
    let mut s = String::new();
    let mut emit_one = |s: &mut String, name: &str, inner: &str, bits: Option<&str>| {
        writeln!(s, "vk_bitmask!({name}: {inner});").unwrap();
        abi.layout(name, &[]);
        let Some(bits) = bits else { return };
        let values = resolved.get(bits).map(Vec::as_slice).unwrap_or(&[]);
        if !values.is_empty() {
            writeln!(s, "impl {name} {{").unwrap();
            for (c, rust, v) in values {
                match v {
                    Ok(n) => writeln!(
                        s,
                        "    pub const {rust}: Self = Self({});",
                        fmt_int(*n, true)
                    )
                    .unwrap(),
                    Err(target) => {
                        writeln!(s, "    pub const {rust}: Self = Self::{target};").unwrap()
                    }
                }
                abi.lines.push(format!("flag!({name}, {rust}, {c});"));
                abi.c.push(format!("U({c})"));
            }
            writeln!(s, "}}").unwrap();
        }
        if bits != name {
            writeln!(s, "pub type {bits} = {name};").unwrap();
        }
    };
    for name in ordered {
        match ctx.kind(name) {
            Some(TypeKind::Bitmask { flags64, bits }) => {
                let inner = if *flags64 { "VkFlags64" } else { "VkFlags" };
                emit_one(&mut s, name, inner, bits.as_deref());
            }
            Some(TypeKind::Enum)
                if enum_is_bitmask(ctx, name) && !ctx.flags_struct.contains_key(*name) =>
            {
                let inner = if enum_is_64(ctx, name) {
                    "VkFlags64"
                } else {
                    "VkFlags"
                };
                emit_one(&mut s, name, inner, Some(name));
            }
            _ => {}
        }
    }
    s
}

fn bitfield_groups(members: &[Member]) -> Result<Vec<Vec<&Member>>, String> {
    let mut out: Vec<Vec<&Member>> = Vec::new();
    let mut bits = 0;
    for m in members {
        match m.bitfield {
            None => {
                out.push(vec![m]);
                bits = 0;
            }
            Some(w) => {
                let continues = bits > 0
                    && bits + w <= 32
                    && out.last().is_some_and(|g| g[0].bitfield.is_some());
                if continues {
                    out.last_mut().unwrap().push(m);
                    bits += w;
                } else {
                    out.push(vec![m]);
                    bits = w;
                }
                if bits == 32 {
                    bits = 0;
                }
            }
        }
    }
    for g in &out {
        if g[0].bitfield.is_some() && g.iter().map(|m| m.bitfield.unwrap()).sum::<u32>() != 32 {
            return Err(format!(
                "bitfield group starting at {} is not 32 bits",
                g[0].name
            ));
        }
    }
    Ok(out)
}

fn emit_structs(
    ctx: &Ctx,
    ordered: &[&str],
    abi: &mut Abi,
    nested: &mut Vec<String>,
) -> Result<String, String> {
    let mut s = String::new();
    for name in ordered {
        let Some(TypeKind::Struct {
            members,
            union,
            extends,
        }) = ctx.kind(name)
        else {
            continue;
        };
        let kw = if *union { "union" } else { "struct" };
        writeln!(s, "#[repr(C)]").unwrap();
        if *union {
            writeln!(s, "#[derive(Copy, Clone)]").unwrap();
        } else {
            writeln!(s, "#[derive(Copy, Clone, Debug)]").unwrap();
        }
        writeln!(s, "pub {kw} {name} {{").unwrap();
        let mut checked: Vec<String> = Vec::new();
        let mut c_bits: Vec<String> = Vec::new();
        let mut rust_bits: Vec<String> = Vec::new();
        let mut pattern_seed: u32 = 0;
        for group in bitfield_groups(members)? {
            if group[0].bitfield.is_some() {
                let mut lo = 0;
                let mut packed: u64 = 0;
                for m in &group {
                    let w = m.bitfield.unwrap();
                    pattern_seed += 1;
                    let mask = if w == 32 { u32::MAX } else { (1u32 << w) - 1 };
                    let pattern = 0x9E37_79B9u32.rotate_left(pattern_seed * 5) & mask;
                    c_bits.push(format!("v_.{} = 0x{pattern:x};", m.name));
                    packed |= u64::from(pattern) << lo;
                    lo += w;
                }
                let fname = group
                    .iter()
                    .map(|m| m.name.as_str())
                    .collect::<Vec<_>>()
                    .join("_and_");
                rust_bits.push(format!("{fname} = 0x{packed:x}"));
                writeln!(s, "    pub {fname}: u32,").unwrap();
            } else {
                let m = group[0];
                writeln!(s, "    pub {}: {},", ident(&m.name), ctx.field_type(&m.ty)).unwrap();
                checked.push(ident(&m.name));
            }
        }
        writeln!(s, "}}").unwrap();
        if *union {
            writeln!(s, "vk_union_debug!({name});").unwrap();
        }
        let stype = members
            .first()
            .filter(|m| m.name == "sType")
            .and_then(|m| m.values.as_deref())
            .map(|v| v.split(',').next().unwrap_or(v));
        let mut inits = Vec::new();
        if !*union {
            for m in members {
                if m.bitfield.is_none() && m.ty.ptrs.is_empty() && ctx.needs_default(&m.ty.base) {
                    let mut init = "Default::default()".to_string();
                    for _ in &m.ty.arrays {
                        init = format!("core::array::from_fn(|_| {init})");
                    }
                    inits.push(format!("{} = {init}", ident(&m.name)));
                    nested.push(format!(
                        "nested_default!({name}, {}, {});",
                        ident(&m.name),
                        ctx.field_type(&m.ty)
                    ));
                }
            }
        }
        match stype {
            Some(v) => {
                let (owner, rust) = ctx
                    .value_names
                    .get(v)
                    .ok_or_else(|| format!("{name}: sType value {v} not generated"))?;
                let inits = if inits.is_empty() {
                    String::new()
                } else {
                    format!("; {}", inits.join(", "))
                };
                writeln!(s, "vk_tagged!({name}, {owner}::{rust}{inits});").unwrap();
            }
            None if inits.is_empty() => writeln!(s, "vk_zeroed_default!({name});").unwrap(),
            None => {
                return Err(format!(
                    "{name} has no sType but embeds structs that need their own Default ({}); an untagged struct can only get an all-zero Default",
                    inits.join(", ")
                ));
            }
        }
        for base in extends {
            if ctx.sel.types.contains(base) {
                writeln!(s, "vk_extends!({name}, {base});").unwrap();
            }
        }
        abi.layout(name, &checked);
        if !c_bits.is_empty() {
            abi.c.push(format!(
                "{{ {name} v_; memset(&v_, 0, sizeof v_); {} BYTES(\"{name}\", &v_, sizeof v_) }}",
                c_bits.join(" ")
            ));
            abi.lines
                .push(format!("bitfields!({name}; {});", rust_bits.join(", ")));
        }
    }
    Ok(s)
}

fn emit_aliases(ctx: &Ctx, ordered: &[&str]) -> String {
    let mut s = String::new();
    for name in ordered {
        if let Some(TypeKind::Alias(t)) = ctx.kind(name) {
            writeln!(s, "pub type {name} = {t};").unwrap();
        }
    }
    s
}

fn fn_sig(ctx: &Ctx, ret: &CType, params: &[Member]) -> String {
    let ps: Vec<String> = params
        .iter()
        .map(|p| format!("{}: {}", ident(&p.name), ctx.param_type(&p.ty)))
        .collect();
    format!(
        "unsafe extern \"system\" fn({}){}",
        ps.join(", "),
        ctx.ret_type(ret)
    )
}

fn emit_funcpointers(ctx: &Ctx, ordered: &[&str], abi: &mut Abi) -> String {
    let mut s = String::new();
    for name in ordered {
        if let Some(TypeKind::FuncPointer { ret, params }) = ctx.kind(name) {
            writeln!(s, "pub type {name} = {};", fn_sig(ctx, ret, params)).unwrap();
            abi.lines.push(format!("pfn!({name});"));
        }
    }
    s
}

fn emit_commands(ctx: &Ctx, abi: &mut Abi) -> String {
    let mut s = String::new();
    for name in &ctx.sel.reg.command_order {
        if !ctx.sel.pfn_commands.contains(name) {
            continue;
        }
        match &ctx.sel.reg.commands[name] {
            Command::Def { ret, params } => {
                writeln!(s, "pub type PFN_{name} = {};", fn_sig(ctx, ret, params)).unwrap();
            }
            Command::Alias(t) => {
                writeln!(s, "pub type PFN_{name} = PFN_{t};").unwrap();
            }
        }
        abi.lines.push(format!("pfn!(PFN_{name});"));
    }
    s
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Entry,
    Instance,
    Device,
}

fn level(ctx: &Ctx, name: &str) -> Result<Level, String> {
    let mut cur = name.to_string();
    let params = loop {
        match ctx.sel.reg.commands.get(&cur) {
            Some(Command::Alias(t)) => cur = t.clone(),
            Some(Command::Def { params, .. }) => break params,
            None => return Err(format!("command {cur} missing")),
        }
    };
    if name == "vkGetDeviceProcAddr" {
        return Ok(Level::Instance);
    }
    let first = params
        .first()
        .filter(|p| p.ty.ptrs.is_empty())
        .map(|p| p.ty.base.as_str());
    Ok(match first {
        Some("VkInstance" | "VkPhysicalDevice") => Level::Instance,
        Some("VkDevice" | "VkQueue" | "VkCommandBuffer") => Level::Device,
        _ => Level::Entry,
    })
}

fn emit_dispatch(ctx: &Ctx) -> Result<String, String> {
    let mut s = String::new();
    let tables = [
        (Level::Entry, "VkEntryFn"),
        (Level::Instance, "VkInstanceFn"),
        (Level::Device, "VkDeviceFn"),
    ];
    for (lvl, tname) in tables {
        let mut cmds = Vec::new();
        for (name, _) in &ctx.sel.commands {
            if level(ctx, name)? == lvl {
                cmds.push(name);
            }
        }
        writeln!(s, "#[derive(Copy, Clone)]").unwrap();
        writeln!(s, "pub struct {tname} {{").unwrap();
        for name in &cmds {
            writeln!(s, "    pub {name}: Option<PFN_{name}>,").unwrap();
        }
        writeln!(s, "}}").unwrap();
        writeln!(s, "impl {tname} {{").unwrap();
        writeln!(s, "    pub unsafe fn load(mut get: impl FnMut(&core::ffi::CStr) -> Option<PFN_vkVoidFunction>) -> Self {{").unwrap();
        writeln!(s, "        unsafe {{").unwrap();
        writeln!(s, "            Self {{").unwrap();
        for name in &cmds {
            writeln!(
                s,
                "                {name}: core::mem::transmute::<Option<PFN_vkVoidFunction>, Option<PFN_{name}>>(get(c\"{name}\")),"
            )
            .unwrap();
        }
        writeln!(s, "            }}").unwrap();
        writeln!(s, "        }}").unwrap();
        writeln!(s, "    }}").unwrap();
        writeln!(s, "}}").unwrap();
    }
    Ok(s)
}

fn emit_extensions(ctx: &Ctx) -> Result<String, String> {
    let mut s = String::new();
    writeln!(
        s,
        "pub const GENERATED_EXTENSIONS: &[GeneratedExtension] = &["
    )
    .unwrap();
    for ext in &ctx.sel.extensions {
        let find = |suffix: &str| {
            ctx.sel
                .consts
                .iter()
                .find(|c| c.3.0 == ext.name && c.0.ends_with(suffix))
                .map(|c| c.0.clone())
                .ok_or_else(|| format!("{}: no {suffix} constant", ext.name))
        };
        let name_c = find("_EXTENSION_NAME")?;
        let ver_c = find("_SPEC_VERSION")?;
        let promoted_to = match &ext.promoted_to {
            Some(v) => format!("Some(c\"{v}\")"),
            None => "None".into(),
        };
        writeln!(s, "    GeneratedExtension {{").unwrap();
        writeln!(s, "        name: {name_c},").unwrap();
        writeln!(s, "        spec_version: {ver_c},").unwrap();
        writeln!(
            s,
            "        kind: ExtensionKind::{},",
            if ext.instance { "Instance" } else { "Device" }
        )
        .unwrap();
        writeln!(s, "        promoted_to: {promoted_to},").unwrap();
        writeln!(s, "    }},").unwrap();
    }
    writeln!(s, "];").unwrap();
    Ok(s)
}

#[derive(Default)]
struct Abi {
    c: Vec<String>,
    lines: Vec<String>,
}

impl Abi {
    fn layout(&mut self, ty: &str, fields: &[String]) {
        self.c.push(format!("S({ty})"));
        for f in fields {
            let cname = f.trim_start_matches("r#");
            self.c.push(format!("O({ty}, {cname})"));
        }
        self.lines
            .push(format!("layout!({ty}; {});", fields.join(", ")));
    }

    fn render(&self, header_version: u32, complete: (u32, u32, u32)) -> (String, String) {
        let mut c = String::new();
        c.push_str("#include <stddef.h>\n#include <stdint.h>\n#include <stdio.h>\n#include <string.h>\n#include <vulkan/vulkan_core.h>\n#include <vulkan/vulkan_wayland.h>\n\n");
        let (variant, major, minor) = complete;
        writeln!(
            c,
            "#if !defined(VK_HEADER_VERSION_COMPLETE) || VK_HEADER_VERSION != {header_version}"
        )
        .unwrap();
        writeln!(
            c,
            "#error \"system Vulkan headers do not match the vendored vk.xml ({major}.{minor}.{header_version})\""
        )
        .unwrap();
        c.push_str("#endif\n");
        writeln!(
            c,
            "_Static_assert(VK_HEADER_VERSION_COMPLETE == VK_MAKE_API_VERSION({variant}, {major}, {minor}, {header_version}), \"system Vulkan headers do not match the vendored vk.xml ({major}.{minor}.{header_version})\");\n"
        )
        .unwrap();
        c.push_str("#define S(T) printf(\"S %s %zu %zu\\n\", #T, sizeof(T), _Alignof(T));\n");
        c.push_str("#define O(T, F) printf(\"O %s.%s %zu\\n\", #T, #F, offsetof(T, F)); printf(\"M %s.%s %zu\\n\", #T, #F, sizeof(((T *)0)->F));\n");
        c.push_str("#define V(N) printf(\"V %s %lld\\n\", #N, (long long)(N));\n");
        c.push_str("#define U(N) printf(\"V %s %llu\\n\", #N, (unsigned long long)(N));\n");
        c.push_str("#define F(N) { float f_ = (N); uint32_t u_; memcpy(&u_, &f_, sizeof u_); printf(\"F %s 0x%08x\\n\", #N, (unsigned)u_); }\n");
        c.push_str("#define BYTES(N, P, Z) { const unsigned char *b_ = (const unsigned char *)(P); printf(\"B %s \", N); for (size_t i_ = 0; i_ < (Z); i_++) printf(\"%02x\", b_[i_]); printf(\"\\n\"); }\n");
        c.push_str("#define STR(N) printf(\"X %s %s\\n\", #N, N);\n\n");
        c.push_str("int main(void) {\n");
        c.push_str("    printf(\"H %d\\n\", VK_HEADER_VERSION);\n");
        for line in &self.c {
            writeln!(c, "    {line}").unwrap();
        }
        c.push_str("    return 0;\n}\n");

        let mut r = String::from("{\n");
        writeln!(r, "    header!({header_version});").unwrap();
        for l in &self.lines {
            writeln!(r, "    {l}").unwrap();
        }
        r.push_str("}\n");
        (c, r)
    }
}
