//! Parse the parts of `vk.xml` the generator needs into plain Rust data.
//!
//! Only elements whose `api` attribute is absent or lists `vulkan` are read, so
//! Vulkan SC variants never reach the output.

use std::collections::BTreeMap;

use roxmltree::Node;

/// True when an element applies to the `vulkan` API (not only `vulkansc`).
pub fn api_ok(node: Node) -> bool {
    match node.attribute("api") {
        None => true,
        Some(list) => list.split(',').any(|api| api == "vulkan"),
    }
}

/// A C declarator: `const char* const* name[4]` and friends.
#[derive(Clone, Debug)]
pub struct CType {
    /// Base type name as written in `<type>` (`uint32_t`, `VkFormat`, ...).
    pub base: String,
    /// `const` qualifies the base type.
    pub base_const: bool,
    /// One entry per `*`, left to right; `true` when a `const` follows it.
    pub ptrs: Vec<bool>,
    /// Array dimensions, outermost first; literal numbers or constant names.
    pub arrays: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Member {
    pub name: String,
    pub ty: CType,
    pub bitfield: Option<u32>,
    /// `values=` on `sType` members.
    pub values: Option<String>,
}

#[derive(Clone, Debug)]
pub enum TypeKind {
    /// `requires="vk_platform"` C scalar types.
    Primitive,
    /// Platform types from a system header (`wl_display` from `wayland-client.h`).
    External(String),
    /// `typedef X Name;`, or an opaque `struct Name;` when `None`.
    Basetype(Option<CType>),
    Bitmask {
        flags64: bool,
        bits: Option<String>,
    },
    Handle {
        dispatchable: bool,
        objtype: Option<String>,
    },
    Enum,
    Struct {
        members: Vec<Member>,
        union: bool,
        extends: Vec<String>,
    },
    FuncPointer {
        ret: CType,
        params: Vec<Member>,
    },
    Alias(String),
    /// `define` and `include` entries: not emitted.
    Other,
}

#[derive(Clone, Debug)]
pub struct TypeDef {
    pub name: String,
    pub kind: TypeKind,
}

#[derive(Clone, Debug)]
pub enum EnumVal {
    Int(i128),
    Alias(String),
}

#[derive(Clone, Debug)]
pub struct EnumEntry {
    pub name: String,
    pub val: EnumVal,
}

#[derive(Clone, Debug)]
pub struct EnumsBlock {
    pub bitmask: bool,
    pub bitwidth64: bool,
    pub entries: Vec<EnumEntry>,
}

#[derive(Clone, Debug)]
pub enum ApiConst {
    Value { ctype: String, value: String },
    Alias(String),
}

#[derive(Clone, Debug)]
pub enum Command {
    Def { ret: CType, params: Vec<Member> },
    Alias(String),
}

#[derive(Clone, Debug)]
pub enum ReqEnumKind {
    Offset {
        extnumber: Option<i128>,
        offset: i128,
        neg: bool,
    },
    Bitpos(u32),
    Value(String),
    Alias(String),
    /// A bare `<enum name="..."/>` reference to an existing constant.
    Ref,
}

#[derive(Clone, Debug)]
pub struct ReqEnum {
    pub name: String,
    pub extends: Option<String>,
    pub kind: ReqEnumKind,
}

#[derive(Clone, Debug, Default)]
pub struct Require {
    pub depends: Option<String>,
    pub types: Vec<String>,
    pub commands: Vec<String>,
    pub enums: Vec<ReqEnum>,
}

#[derive(Clone, Debug)]
pub struct Feature {
    pub name: String,
    pub requires: Vec<Require>,
}

#[derive(Clone, Debug)]
pub struct Extension {
    pub name: String,
    pub number: i128,
    pub instance: bool,
    pub supported: String,
    pub platform: Option<String>,
    pub depends: Option<String>,
    pub promoted_to: Option<String>,
    pub deprecated_by: Option<String>,
    pub requires: Vec<Require>,
}

#[derive(Debug, Default)]
pub struct Registry {
    pub header_version: u32,
    /// `VK_HEADER_VERSION_COMPLETE` as `(variant, major, minor)`; the patch is
    /// always `VK_HEADER_VERSION`.
    pub header_version_complete: Option<(u32, u32, u32)>,
    /// Registry order.
    pub types: Vec<TypeDef>,
    pub type_index: BTreeMap<String, usize>,
    pub enums: BTreeMap<String, EnumsBlock>,
    /// API constants, registry order.
    pub api_consts: Vec<(String, ApiConst)>,
    pub commands: BTreeMap<String, Command>,
    pub command_order: Vec<String>,
    pub features: Vec<Feature>,
    pub extensions: BTreeMap<String, Extension>,
    pub tags: Vec<String>,
}

impl Registry {
    pub fn ty(&self, name: &str) -> Option<&TypeDef> {
        self.type_index.get(name).map(|&i| &self.types[i])
    }
}

/// Parse a registry integer: decimal, or hex with `0x`/`0X`, optionally negative.
pub fn parse_int(s: &str) -> Result<i128, String> {
    let s = s.trim();
    let (neg, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let v = if let Some(hex) = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        i128::from_str_radix(hex, 16)
    } else {
        digits.parse::<i128>()
    }
    .map_err(|e| format!("bad integer {s:?}: {e}"))?;
    Ok(if neg { -v } else { v })
}

/// Parse a `<member>`, `<param>` or `<proto>` element into a declarator.
fn parse_decl(node: Node) -> Result<Member, String> {
    let mut pre = String::new();
    let mut base: Option<String> = None;
    let mut mid = String::new();
    let mut name: Option<String> = None;
    let mut post = String::new();
    for child in node.children() {
        if child.is_text() {
            let text = child.text().unwrap_or("");
            if base.is_none() {
                pre.push_str(text);
            } else if name.is_none() {
                mid.push_str(text);
            } else {
                post.push_str(text);
            }
        } else if child.is_element() {
            match child.tag_name().name() {
                "type" => base = Some(child.text().unwrap_or("").trim().to_string()),
                "name" => name = Some(child.text().unwrap_or("").trim().to_string()),
                "enum" => post.push_str(child.text().unwrap_or("")),
                "comment" => {}
                other => return Err(format!("unexpected <{other}> in declaration")),
            }
        }
    }
    let base = base.ok_or("declaration without <type>")?;
    let name = name.ok_or("declaration without <name>")?;
    let base_const = pre.split_whitespace().any(|w| w == "const");
    let mut ptrs: Vec<bool> = Vec::new();
    let mut rest = mid.as_str();
    while let Some(c) = rest.chars().next() {
        if c == '*' {
            ptrs.push(false);
            rest = &rest[1..];
        } else if let Some(r) = rest.strip_prefix("const") {
            let last = ptrs
                .last_mut()
                .ok_or_else(|| format!("`const` after base type in {name}"))?;
            *last = true;
            rest = r;
        } else if c.is_whitespace() {
            rest = &rest[c.len_utf8()..];
        } else {
            return Err(format!("cannot parse declarator {mid:?} for {name}"));
        }
    }
    let mut arrays = Vec::new();
    let mut bitfield = None;
    let mut rest = post.trim().trim_end_matches(';').trim_end();
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('[') {
            let end = r.find(']').ok_or_else(|| format!("unclosed [ in {name}"))?;
            arrays.push(r[..end].trim().to_string());
            rest = r[end + 1..].trim_start();
        } else if let Some(r) = rest.strip_prefix(':') {
            bitfield = Some(
                r.trim()
                    .parse::<u32>()
                    .map_err(|e| format!("bitfield {name}: {e}"))?,
            );
            rest = "";
        } else {
            return Err(format!("cannot parse suffix {post:?} for {name}"));
        }
    }
    Ok(Member {
        name,
        ty: CType {
            base,
            base_const,
            ptrs,
            arrays,
        },
        bitfield,
        values: node.attribute("values").map(str::to_string),
    })
}

fn parse_type(node: Node) -> Result<Option<TypeDef>, String> {
    let category = node.attribute("category");
    let name = node
        .attribute("name")
        .map(str::to_string)
        .or_else(|| {
            node.children()
                .find(|c| c.has_tag_name("name"))
                .and_then(|c| c.text())
                .map(|t| t.trim().to_string())
        })
        .or_else(|| {
            node.children()
                .find(|c| c.has_tag_name("proto"))
                .and_then(|p| p.children().find(|c| c.has_tag_name("name")))
                .and_then(|c| c.text())
                .map(|t| t.trim().to_string())
        });
    let Some(name) = name else {
        return Ok(None);
    };
    if let Some(alias) = node.attribute("alias") {
        return Ok(Some(TypeDef {
            name,
            kind: TypeKind::Alias(alias.to_string()),
        }));
    }
    let kind = match category {
        None => match node.attribute("requires") {
            Some("vk_platform") => TypeKind::Primitive,
            Some(header) => TypeKind::External(header.to_string()),
            None => TypeKind::Other,
        },
        Some("include") | Some("define") => TypeKind::Other,
        Some("basetype") => match node.children().find(|c| c.has_tag_name("type")) {
            None => TypeKind::Basetype(None),
            Some(_) => {
                let m = parse_decl(node)?;
                TypeKind::Basetype(Some(m.ty))
            }
        },
        Some("bitmask") => {
            let underlying = node
                .children()
                .find(|c| c.has_tag_name("type"))
                .and_then(|c| c.text())
                .unwrap_or("");
            TypeKind::Bitmask {
                flags64: underlying == "VkFlags64",
                bits: node
                    .attribute("requires")
                    .or_else(|| node.attribute("bitvalues"))
                    .map(str::to_string),
            }
        }
        Some("handle") => {
            let macro_name = node
                .children()
                .find(|c| c.has_tag_name("type"))
                .and_then(|c| c.text())
                .unwrap_or("");
            TypeKind::Handle {
                dispatchable: macro_name == "VK_DEFINE_HANDLE",
                objtype: node.attribute("objtypeenum").map(str::to_string),
            }
        }
        Some("enum") => TypeKind::Enum,
        Some(cat @ ("struct" | "union")) => {
            let mut members = Vec::new();
            for m in node.children().filter(|c| c.has_tag_name("member")) {
                if api_ok(m) {
                    members.push(parse_decl(m)?);
                }
            }
            TypeKind::Struct {
                members,
                union: cat == "union",
                extends: node
                    .attribute("structextends")
                    .map(|s| s.split(',').map(str::to_string).collect())
                    .unwrap_or_default(),
            }
        }
        Some("funcpointer") => {
            let proto = node
                .children()
                .find(|c| c.has_tag_name("proto"))
                .ok_or_else(|| format!("funcpointer {name} without <proto>"))?;
            let ret = parse_decl(proto)?.ty;
            let mut params = Vec::new();
            for p in node.children().filter(|c| c.has_tag_name("param")) {
                params.push(parse_decl(p)?);
            }
            TypeKind::FuncPointer { ret, params }
        }
        Some(other) => return Err(format!("unknown type category {other} for {name}")),
    };
    Ok(Some(TypeDef { name, kind }))
}

fn parse_require(node: Node) -> Result<Require, String> {
    let mut req = Require {
        depends: node.attribute("depends").map(str::to_string),
        ..Require::default()
    };
    for item in node.children().filter(|c| c.is_element()) {
        if !api_ok(item) {
            continue;
        }
        let Some(name) = item.attribute("name") else {
            continue;
        };
        match item.tag_name().name() {
            "type" => req.types.push(name.to_string()),
            "command" => req.commands.push(name.to_string()),
            "enum" => {
                // Beta (`protect=`) values never enter the bindings.
                if item.attribute("protect").is_some() {
                    continue;
                }
                let kind = if let Some(off) = item.attribute("offset") {
                    ReqEnumKind::Offset {
                        extnumber: item.attribute("extnumber").map(parse_int).transpose()?,
                        offset: parse_int(off)?,
                        neg: item.attribute("dir") == Some("-"),
                    }
                } else if let Some(bp) = item.attribute("bitpos") {
                    ReqEnumKind::Bitpos(bp.parse().map_err(|e| format!("bitpos {name}: {e}"))?)
                } else if let Some(v) = item.attribute("value") {
                    ReqEnumKind::Value(v.to_string())
                } else if let Some(a) = item.attribute("alias") {
                    ReqEnumKind::Alias(a.to_string())
                } else {
                    ReqEnumKind::Ref
                };
                req.enums.push(ReqEnum {
                    name: name.to_string(),
                    extends: item.attribute("extends").map(str::to_string),
                    kind,
                });
            }
            _ => {}
        }
    }
    Ok(req)
}

pub fn parse(xml: &str) -> Result<Registry, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("vk.xml: {e}"))?;
    let root = doc.root_element();
    let mut reg = Registry::default();

    for section in root.children().filter(|c| c.is_element()) {
        match section.tag_name().name() {
            "tags" => {
                for t in section.children().filter(|c| c.has_tag_name("tag")) {
                    if let Some(n) = t.attribute("name") {
                        reg.tags.push(n.to_string());
                    }
                }
            }
            "types" => {
                for t in section.children().filter(|c| c.has_tag_name("type")) {
                    if !api_ok(t) {
                        continue;
                    }
                    if t.attribute("category") == Some("define") {
                        let is_header_version = t.children().any(|c| {
                            c.has_tag_name("name") && c.text() == Some("VK_HEADER_VERSION")
                        });
                        let is_complete = t.children().any(|c| {
                            c.has_tag_name("name") && c.text() == Some("VK_HEADER_VERSION_COMPLETE")
                        });
                        if is_complete {
                            reg.header_version_complete = Some(parse_version_complete(t)?);
                        }
                        if is_header_version {
                            let text: String = t
                                .children()
                                .filter(|c| c.is_text())
                                .filter_map(|c| c.text())
                                .collect();
                            let digits: String =
                                text.chars().filter(|c| c.is_ascii_digit()).collect();
                            reg.header_version = digits
                                .parse()
                                .map_err(|e| format!("VK_HEADER_VERSION: {e}"))?;
                        }
                    }
                    if let Some(def) = parse_type(t)? {
                        if reg.type_index.contains_key(&def.name) {
                            // First `vulkan` definition wins.
                            continue;
                        }
                        reg.type_index.insert(def.name.clone(), reg.types.len());
                        reg.types.push(def);
                    }
                }
            }
            "enums" => {
                let block_name = section.attribute("name").unwrap_or("").to_string();
                match section.attribute("type") {
                    Some("constants") => {
                        for e in section.children().filter(|c| c.has_tag_name("enum")) {
                            if !api_ok(e) {
                                continue;
                            }
                            let name = e.attribute("name").ok_or("constant without name")?;
                            let c = if let Some(a) = e.attribute("alias") {
                                ApiConst::Alias(a.to_string())
                            } else {
                                ApiConst::Value {
                                    ctype: e.attribute("type").unwrap_or("uint32_t").to_string(),
                                    value: e.attribute("value").unwrap_or("").to_string(),
                                }
                            };
                            reg.api_consts.push((name.to_string(), c));
                        }
                    }
                    Some(kind @ ("enum" | "bitmask")) => {
                        let mut entries = Vec::new();
                        for e in section.children().filter(|c| c.has_tag_name("enum")) {
                            if !api_ok(e) || e.attribute("protect").is_some() {
                                continue;
                            }
                            let name = e.attribute("name").ok_or("enum without name")?;
                            let val = if let Some(v) = e.attribute("value") {
                                EnumVal::Int(parse_int(v)?)
                            } else if let Some(bp) = e.attribute("bitpos") {
                                let bp: u32 = bp.parse().map_err(|e| format!("{name}: {e}"))?;
                                EnumVal::Int(1i128 << bp)
                            } else if let Some(a) = e.attribute("alias") {
                                EnumVal::Alias(a.to_string())
                            } else {
                                return Err(format!("enum value {name} without value"));
                            };
                            entries.push(EnumEntry {
                                name: name.to_string(),
                                val,
                            });
                        }
                        reg.enums.insert(
                            block_name,
                            EnumsBlock {
                                bitmask: kind == "bitmask",
                                bitwidth64: section.attribute("bitwidth") == Some("64"),
                                entries,
                            },
                        );
                    }
                    _ => {}
                }
            }
            "commands" => {
                for c in section.children().filter(|c| c.has_tag_name("command")) {
                    if !api_ok(c) {
                        continue;
                    }
                    let (name, cmd) = if let Some(alias) = c.attribute("alias") {
                        let name = c.attribute("name").ok_or("command alias without name")?;
                        (name.to_string(), Command::Alias(alias.to_string()))
                    } else {
                        let proto = c
                            .children()
                            .find(|x| x.has_tag_name("proto"))
                            .ok_or("command without proto")?;
                        let proto = parse_decl(proto)?;
                        let mut params = Vec::new();
                        for p in c.children().filter(|x| x.has_tag_name("param")) {
                            if api_ok(p) {
                                params.push(parse_decl(p)?);
                            }
                        }
                        (
                            proto.name,
                            Command::Def {
                                ret: proto.ty,
                                params,
                            },
                        )
                    };
                    if !reg.commands.contains_key(&name) {
                        reg.command_order.push(name.clone());
                        reg.commands.insert(name, cmd);
                    }
                }
            }
            "feature" => {
                if !api_ok(section) {
                    continue;
                }
                let mut requires = Vec::new();
                for r in section.children().filter(|c| c.has_tag_name("require")) {
                    if api_ok(r) {
                        requires.push(parse_require(r)?);
                    }
                }
                if section
                    .children()
                    .any(|c| c.has_tag_name("remove") && api_ok(c))
                {
                    return Err(format!(
                        "feature {} has a <remove> block for vulkan; the generator does not handle removals",
                        section.attribute("name").unwrap_or("?")
                    ));
                }
                reg.features.push(Feature {
                    name: section.attribute("name").unwrap_or("").to_string(),
                    requires,
                });
            }
            "extensions" => {
                for e in section.children().filter(|c| c.has_tag_name("extension")) {
                    let name = e.attribute("name").ok_or("extension without name")?;
                    let mut requires = Vec::new();
                    for r in e.children().filter(|c| c.has_tag_name("require")) {
                        if api_ok(r) {
                            requires.push(parse_require(r)?);
                        }
                    }
                    reg.extensions.insert(
                        name.to_string(),
                        Extension {
                            name: name.to_string(),
                            number: parse_int(e.attribute("number").unwrap_or("0"))?,
                            instance: e.attribute("type") == Some("instance"),
                            supported: e.attribute("supported").unwrap_or("").to_string(),
                            platform: e.attribute("platform").map(str::to_string),
                            depends: e.attribute("depends").map(str::to_string),
                            promoted_to: e.attribute("promotedto").map(str::to_string),
                            deprecated_by: e.attribute("deprecatedby").map(str::to_string),
                            requires,
                        },
                    );
                }
            }
            _ => {}
        }
    }
    if reg.header_version == 0 {
        return Err("VK_HEADER_VERSION not found".into());
    }
    if reg.header_version_complete.is_none() {
        return Err("VK_HEADER_VERSION_COMPLETE not found".into());
    }
    Ok(reg)
}

/// `#define VK_HEADER_VERSION_COMPLETE VK_MAKE_API_VERSION(0, 1, 4, VK_HEADER_VERSION)`
/// -> `(0, 1, 4)`.
fn parse_version_complete(node: Node) -> Result<(u32, u32, u32), String> {
    let mut after_macro = false;
    let mut args = String::new();
    for c in node.children() {
        if c.has_tag_name("type") && c.text() == Some("VK_MAKE_API_VERSION") {
            after_macro = true;
        } else if after_macro && c.is_text() {
            args.push_str(c.text().unwrap_or(""));
        }
    }
    let bad = || format!("cannot parse VK_HEADER_VERSION_COMPLETE arguments {args:?}");
    let inner = args
        .trim()
        .strip_prefix('(')
        .and_then(|a| a.strip_suffix(')'))
        .ok_or_else(bad)?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    if parts.len() != 4 || parts[3] != "VK_HEADER_VERSION" {
        return Err(bad());
    }
    let num = |s: &str| s.parse::<u32>().map_err(|_| bad());
    Ok((num(parts[0])?, num(parts[1])?, num(parts[2])?))
}

/// Evaluate a registry `depends` expression (`A+B`, `A,B`, parentheses).
///
/// `+` binds tighter than `,`. Tokens of the form `Struct::member` name a
/// feature bit, which is a runtime question, so they count as satisfied.
pub fn eval_depends(expr: &str, enabled: &dyn Fn(&str) -> bool) -> Result<bool, String> {
    struct P<'a> {
        s: &'a [u8],
        i: usize,
    }
    fn or(p: &mut P, en: &dyn Fn(&str) -> bool) -> Result<bool, String> {
        let mut v = and(p, en)?;
        while p.i < p.s.len() && p.s[p.i] == b',' {
            p.i += 1;
            let r = and(p, en)?;
            v = v || r;
        }
        Ok(v)
    }
    fn and(p: &mut P, en: &dyn Fn(&str) -> bool) -> Result<bool, String> {
        let mut v = atom(p, en)?;
        while p.i < p.s.len() && p.s[p.i] == b'+' {
            p.i += 1;
            let r = atom(p, en)?;
            v = v && r;
        }
        Ok(v)
    }
    fn atom(p: &mut P, en: &dyn Fn(&str) -> bool) -> Result<bool, String> {
        if p.i < p.s.len() && p.s[p.i] == b'(' {
            p.i += 1;
            let v = or(p, en)?;
            if p.i >= p.s.len() || p.s[p.i] != b')' {
                return Err("unbalanced parenthesis in depends".into());
            }
            p.i += 1;
            return Ok(v);
        }
        let start = p.i;
        while p.i < p.s.len()
            && (p.s[p.i].is_ascii_alphanumeric() || p.s[p.i] == b'_' || p.s[p.i] == b':')
        {
            p.i += 1;
        }
        if start == p.i {
            return Err("empty token in depends".into());
        }
        let tok = std::str::from_utf8(&p.s[start..p.i]).map_err(|e| e.to_string())?;
        Ok(tok.contains("::") || en(tok))
    }
    let mut p = P {
        s: expr.as_bytes(),
        i: 0,
    };
    let v = or(&mut p, enabled)?;
    if p.i != p.s.len() {
        return Err(format!("trailing input in depends {expr:?}"));
    }
    Ok(v)
}
