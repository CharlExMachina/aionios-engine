mod emit;
pub mod registry;

use std::collections::{BTreeMap, BTreeSet};

use registry::{
    ApiConst, CType, Command, EnumEntry, EnumVal, Extension, Registry, ReqEnumKind, TypeKind,
    eval_depends, parse_int,
};

pub const EXTENSION_ALLOWLIST: &[&str] = &[
    "VK_KHR_surface",
    "VK_KHR_wayland_surface",
    "VK_KHR_swapchain",
    "VK_KHR_get_surface_capabilities2",
    "VK_KHR_surface_maintenance1",
    "VK_EXT_surface_maintenance1",
    "VK_KHR_swapchain_maintenance1",
    "VK_EXT_swapchain_maintenance1",
    "VK_EXT_swapchain_colorspace",
    "VK_EXT_hdr_metadata",
    "VK_KHR_present_id",
    "VK_KHR_present_wait",
    "VK_KHR_present_id2",
    "VK_KHR_present_wait2",
    "VK_EXT_present_timing",
    "VK_KHR_calibrated_timestamps",
    "VK_EXT_calibrated_timestamps",
    "VK_AMD_anti_lag",
    "VK_EXT_descriptor_heap",
    "VK_KHR_unified_image_layouts",
    "VK_KHR_pipeline_binary",
    "VK_EXT_physical_device_drm",
    "VK_EXT_debug_utils",
    "VK_KHR_external_memory_fd",
    "VK_EXT_external_memory_dma_buf",
    "VK_EXT_image_drm_format_modifier",
    "VK_KHR_external_semaphore_fd",
    "VK_EXT_mesh_shader",
    "VK_KHR_ray_query",
    "VK_KHR_acceleration_structure",
    "VK_KHR_deferred_host_operations",
];

const ALLOWED_PLATFORM: &str = "wayland";
const ALLOWED_HEADERS: &[&str] = &["vk_platform", "wayland-client.h"];

pub struct GeneratedFile {
    pub path: &'static str,
    pub contents: String,
}

#[derive(Clone, Debug)]
pub struct Source(pub String);

pub struct Selection<'r> {
    pub reg: &'r Registry,
    pub types: BTreeSet<String>,
    pub enum_values: BTreeMap<String, Vec<EnumEntry>>,
    pub consts: Vec<(String, String, String, Source)>,
    pub commands: Vec<(String, Vec<Source>)>,
    pub pfn_commands: BTreeSet<String>,
    pub extensions: Vec<&'r Extension>,
}

fn enabled_set(reg: &Registry) -> BTreeSet<String> {
    let mut set: BTreeSet<String> = reg.features.iter().map(|f| f.name.clone()).collect();
    set.extend(EXTENSION_ALLOWLIST.iter().map(|s| s.to_string()));
    set
}

fn ext_value(extnumber: i128, offset: i128, neg: bool) -> i128 {
    let v = 1_000_000_000 + (extnumber - 1) * 1000 + offset;
    if neg { -v } else { v }
}

pub fn rust_const_expr(ctype: &str, value: &str) -> Result<(String, String), String> {
    let v = value.trim();
    let rty = match ctype {
        "uint32_t" => "u32",
        "uint64_t" => "u64",
        "float" => "f32",
        other => return Err(format!("constant type {other}")),
    };
    let expr = if let Some(inner) = v.strip_prefix("(~").and_then(|s| s.strip_suffix(')')) {
        let digits: String = inner.chars().take_while(|c| c.is_ascii_digit()).collect();
        let suffix = &inner[digits.len()..];
        if digits.is_empty() || !["", "U", "UL", "ULL"].contains(&suffix) {
            return Err(format!("unsupported constant expression {v:?}"));
        }
        format!("!{digits}")
    } else if rty == "f32" {
        let f = v.trim_end_matches(['F', 'f']);
        if f.contains('.') {
            f.to_string()
        } else {
            format!("{f}.0")
        }
    } else {
        v.to_string()
    };
    Ok((rty.to_string(), expr))
}

fn promoted_into_core(reg: &Registry, ext: &Extension, is_core: &dyn Fn(&str) -> bool) -> bool {
    let mut cur = ext.promoted_to.as_deref();
    for _ in 0..8 {
        match cur {
            Some(p) if is_core(p) => return true,
            Some(p) => cur = reg.extensions.get(p).and_then(|e| e.promoted_to.as_deref()),
            None => return false,
        }
    }
    false
}

pub fn select(reg: &Registry) -> Result<Selection<'_>, String> {
    let enabled = enabled_set(reg);
    let is_enabled = |n: &str| enabled.contains(n);

    let mut extensions = Vec::new();
    for name in EXTENSION_ALLOWLIST {
        let ext = reg
            .extensions
            .get(*name)
            .ok_or_else(|| format!("allowlisted extension {name} is not in vk.xml"))?;
        if !ext.supported.split(',').any(|s| s == "vulkan") {
            return Err(format!(
                "{name} is not supported for the vulkan API ({})",
                ext.supported
            ));
        }
        if let Some(p) = &ext.platform
            && p != ALLOWED_PLATFORM
        {
            return Err(format!(
                "{name} is a `{p}` platform extension; only Wayland is generated"
            ));
        }
        if let Some(dep) = &ext.depends
            && !eval_depends(dep, &is_enabled)?
        {
            return Err(format!(
                "{name} depends on `{dep}`, which core 1.4 + the allowlist does not satisfy"
            ));
        }
        extensions.push(ext);
    }

    let mut wanted_types: Vec<(String, Source)> = Vec::new();
    let mut commands: Vec<(String, Vec<Source>)> = Vec::new();
    let mut command_pos: BTreeMap<String, usize> = BTreeMap::new();
    let mut added_values: Vec<(String, EnumEntry)> = Vec::new();
    let mut consts: Vec<(String, String, String, Source)> = Vec::new();
    let mut const_names: BTreeSet<String> = BTreeSet::new();
    let mut const_refs: Vec<(String, Source)> = Vec::new();
    let mut const_aliases: Vec<(String, String, Source)> = Vec::new();

    let mut blocks: Vec<(Source, Option<i128>, &registry::Require)> = Vec::new();
    for f in &reg.features {
        for r in &f.requires {
            blocks.push((Source(f.name.clone()), None, r));
        }
    }
    for ext in &extensions {
        for r in &ext.requires {
            blocks.push((Source(ext.name.clone()), Some(ext.number), r));
        }
    }
    let is_core = |n: &str| reg.features.iter().any(|f| f.name == n);
    for ext in reg.extensions.values() {
        if EXTENSION_ALLOWLIST.contains(&ext.name.as_str())
            || !promoted_into_core(reg, ext, &is_core)
            || !ext.supported.split(',').any(|s| s == "vulkan")
        {
            continue;
        }
        if let Some(p) = &ext.platform {
            return Err(format!(
                "{} is promoted to core but is a `{p}` platform extension",
                ext.name
            ));
        }
        for r in &ext.requires {
            let Some(dep) = &r.depends else { continue };
            if eval_depends(dep, &is_enabled)? && !eval_depends(dep, &is_core)? {
                blocks.push((Source(ext.name.clone()), Some(ext.number), r));
            }
        }
    }

    for (src, extnumber, req) in blocks {
        if let Some(dep) = &req.depends
            && !eval_depends(dep, &is_enabled)?
        {
            continue;
        }
        for t in &req.types {
            wanted_types.push((t.clone(), src.clone()));
        }
        for c in &req.commands {
            match command_pos.get(c) {
                Some(&i) => commands[i].1.push(src.clone()),
                None => {
                    command_pos.insert(c.clone(), commands.len());
                    commands.push((c.clone(), vec![src.clone()]));
                }
            }
        }
        for e in &req.enums {
            match (&e.extends, &e.kind) {
                (Some(target), kind) => {
                    let val = match kind {
                        ReqEnumKind::Offset {
                            extnumber: n,
                            offset,
                            neg,
                        } => {
                            let n = n.or(extnumber).ok_or_else(|| {
                                format!("{} has an offset but no extension number", e.name)
                            })?;
                            EnumVal::Int(ext_value(n, *offset, *neg))
                        }
                        ReqEnumKind::Bitpos(b) => EnumVal::Int(1i128 << b),
                        ReqEnumKind::Value(v) => {
                            EnumVal::Int(parse_int(v).map_err(|err| format!("{}: {err}", e.name))?)
                        }
                        ReqEnumKind::Alias(a) => EnumVal::Alias(a.clone()),
                        ReqEnumKind::Ref => continue,
                    };
                    added_values.push((
                        target.clone(),
                        EnumEntry {
                            name: e.name.clone(),
                            val,
                        },
                    ));
                }
                (None, ReqEnumKind::Value(v)) => {
                    if const_names.insert(e.name.clone()) {
                        if let Some(s) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                            consts.push((
                                e.name.clone(),
                                "&core::ffi::CStr".into(),
                                format!("c\"{s}\""),
                                src.clone(),
                            ));
                        } else {
                            let n = parse_int(v).map_err(|err| format!("{}: {err}", e.name))?;
                            consts.push((e.name.clone(), "u32".into(), n.to_string(), src.clone()));
                        }
                    }
                }
                (None, ReqEnumKind::Alias(a)) => {
                    const_aliases.push((e.name.clone(), a.clone(), src.clone()))
                }
                (None, ReqEnumKind::Ref) => const_refs.push((e.name.clone(), src.clone())),
                (None, other) => {
                    return Err(format!("unexpected free enum {} ({other:?})", e.name));
                }
            }
        }
    }

    let mut pfn_commands: BTreeSet<String> = BTreeSet::new();
    for (name, srcs) in &commands {
        let mut cur = name.clone();
        loop {
            pfn_commands.insert(cur.clone());
            match reg.commands.get(&cur) {
                Some(Command::Alias(t)) => cur = t.clone(),
                Some(Command::Def { ret, params }) => {
                    wanted_types.push((ret.base.clone(), srcs[0].clone()));
                    for p in params {
                        wanted_types.push((p.ty.base.clone(), srcs[0].clone()));
                    }
                    break;
                }
                None => return Err(format!("command {cur} not found")),
            }
        }
    }

    let mut bitmask_of: BTreeMap<String, String> = BTreeMap::new();
    for t in &reg.types {
        if let TypeKind::Bitmask { bits: Some(b), .. } = &t.kind {
            bitmask_of.insert(b.clone(), t.name.clone());
        }
    }

    let mut types: BTreeSet<String> = BTreeSet::new();
    let mut array_consts: BTreeSet<String> = BTreeSet::new();
    let mut work = wanted_types;
    work.reverse();
    while let Some((name, src)) = work.pop() {
        if types.contains(&name) {
            continue;
        }
        let def = reg
            .ty(&name)
            .ok_or_else(|| format!("type {name} (needed by {}) not found", src.0))?;
        types.insert(name.clone());
        let mut push = |n: &str| work.push((n.to_string(), src.clone()));
        let mut push_ctype = |c: &CType, arrays: &mut BTreeSet<String>| {
            push(&c.base);
            for a in &c.arrays {
                if !a.chars().all(|ch| ch.is_ascii_digit()) {
                    arrays.insert(a.clone());
                }
            }
        };
        match &def.kind {
            TypeKind::Alias(t) => push_ctype(
                &CType {
                    base: t.clone(),
                    base_const: false,
                    ptrs: vec![],
                    arrays: vec![],
                },
                &mut array_consts,
            ),
            TypeKind::Struct { members, .. } => {
                for m in members {
                    push_ctype(&m.ty, &mut array_consts);
                }
            }
            TypeKind::FuncPointer { ret, params } => {
                push_ctype(ret, &mut array_consts);
                for p in params {
                    push_ctype(&p.ty, &mut array_consts);
                }
            }
            TypeKind::Bitmask { bits: Some(b), .. } => push_ctype(
                &CType {
                    base: b.clone(),
                    base_const: false,
                    ptrs: vec![],
                    arrays: vec![],
                },
                &mut array_consts,
            ),
            TypeKind::Basetype(Some(c)) => push_ctype(c, &mut array_consts),
            TypeKind::Enum => {
                if let Some(bm) = bitmask_of.get(&name) {
                    work.push((bm.clone(), src.clone()));
                }
            }
            TypeKind::External(header) => {
                if !ALLOWED_HEADERS.contains(&header.as_str()) {
                    return Err(format!(
                        "type {name} from forbidden platform header {header} is required by {}",
                        src.0
                    ));
                }
            }
            TypeKind::Basetype(None) => {
                return Err(format!(
                    "opaque platform basetype {name} is required by {}; it is not generated",
                    src.0
                ));
            }
            _ => {}
        }
    }

    let mut enum_values: BTreeMap<String, Vec<EnumEntry>> = BTreeMap::new();
    for name in &types {
        if let Some(TypeKind::Enum) = reg.ty(name).map(|t| &t.kind) {
            let mut list = Vec::new();
            if let Some(block) = reg.enums.get(name) {
                list.extend(block.entries.iter().cloned());
            }
            enum_values.insert(name.clone(), list);
        }
    }
    for (target, entry) in added_values {
        if let Some(list) = enum_values.get_mut(&target)
            && !list.iter().any(|e| e.name == entry.name)
        {
            list.push(entry);
        }
    }

    let mut needed_values: Vec<(String, String)> = Vec::new();
    for name in &types {
        match reg.ty(name).map(|t| &t.kind) {
            Some(TypeKind::Handle {
                objtype: Some(o), ..
            }) => needed_values.push(("VkObjectType".into(), o.clone())),
            Some(TypeKind::Struct { members, .. }) => {
                if let Some(v) = members
                    .first()
                    .filter(|m| m.name == "sType")
                    .and_then(|m| m.values.clone())
                {
                    needed_values.push(("VkStructureType".into(), v));
                }
            }
            _ => {}
        }
    }
    for (target, value) in needed_values {
        let Some(list) = enum_values.get_mut(&target) else {
            continue;
        };
        if list.iter().any(|e| e.name == value) {
            continue;
        }
        let found = find_extension_value(reg, &target, &value)?
            .ok_or_else(|| format!("{target} value {value} is not defined anywhere in vk.xml"))?;
        list.push(found);
    }

    let mut wanted_consts: BTreeMap<String, Source> = BTreeMap::new();
    for (n, s) in &const_refs {
        wanted_consts.entry(n.clone()).or_insert(s.clone());
    }
    for n in &array_consts {
        wanted_consts
            .entry(n.clone())
            .or_insert(Source("array size".into()));
    }
    for (_, target, s) in &const_aliases {
        if !const_names.contains(target) {
            wanted_consts.entry(target.clone()).or_insert(s.clone());
        }
    }
    let mut api_out = Vec::new();
    for (name, c) in &reg.api_consts {
        let Some(src) = wanted_consts.get(name) else {
            continue;
        };
        match c {
            ApiConst::Value { ctype, value } => {
                let (rty, expr) = rust_const_expr(ctype, value)?;
                api_out.push((name.clone(), rty, expr, src.clone()));
                const_names.insert(name.clone());
            }
            ApiConst::Alias(t) => const_aliases.push((name.clone(), t.clone(), src.clone())),
        }
    }
    for n in wanted_consts.keys() {
        if !const_names.contains(n) && !reg.api_consts.iter().any(|(a, _)| a == n) {
            return Err(format!("constant {n} is referenced but not defined"));
        }
    }
    let mut all_consts = api_out;
    all_consts.extend(consts);
    let all_consts = resolve_const_aliases(all_consts, const_aliases)?;

    Ok(Selection {
        reg,
        types,
        enum_values,
        consts: all_consts,
        commands,
        pfn_commands,
        extensions,
    })
}

pub type Const = (String, String, String, Source);

pub fn resolve_const_aliases(
    mut all_consts: Vec<Const>,
    const_aliases: Vec<(String, String, Source)>,
) -> Result<Vec<Const>, String> {
    let mut pending = const_aliases;
    while !pending.is_empty() {
        let before = pending.len();
        let mut next = Vec::new();
        for (name, target, src) in pending {
            match all_consts.iter().find(|c| c.0 == target).cloned() {
                Some(t) => {
                    if !all_consts.iter().any(|c| c.0 == name) {
                        all_consts.push((name, t.1, target, src));
                    }
                }
                None => next.push((name, target, src)),
            }
        }
        if next.len() == before {
            let names: Vec<String> = next.iter().map(|(n, t, _)| format!("{n} -> {t}")).collect();
            return Err(format!(
                "constant aliases with no defined target: {}",
                names.join(", ")
            ));
        }
        pending = next;
    }
    Ok(all_consts)
}

fn find_extension_value(
    reg: &Registry,
    target: &str,
    name: &str,
) -> Result<Option<EnumEntry>, String> {
    let ext_blocks = reg
        .extensions
        .values()
        .flat_map(|e| e.requires.iter().map(move |r| (Some(e.number), r)));
    let feat_blocks = reg
        .features
        .iter()
        .flat_map(|f| f.requires.iter().map(|r| (None, r)));
    for (number, req) in feat_blocks.chain(ext_blocks) {
        for e in &req.enums {
            if e.name != name || e.extends.as_deref() != Some(target) {
                continue;
            }
            let val = match &e.kind {
                ReqEnumKind::Offset {
                    extnumber,
                    offset,
                    neg,
                } => {
                    let n = extnumber
                        .or(number)
                        .ok_or_else(|| format!("{name}: no extension number"))?;
                    EnumVal::Int(ext_value(n, *offset, *neg))
                }
                ReqEnumKind::Bitpos(b) => EnumVal::Int(1i128 << b),
                ReqEnumKind::Value(v) => EnumVal::Int(parse_int(v)?),
                ReqEnumKind::Alias(a) => EnumVal::Alias(a.clone()),
                ReqEnumKind::Ref => continue,
            };
            return Ok(Some(EnumEntry {
                name: name.to_string(),
                val,
            }));
        }
    }
    Ok(None)
}

pub fn generate(vk_xml: &str) -> Result<Vec<GeneratedFile>, String> {
    let reg = registry::parse(vk_xml)?;
    let sel = select(&reg)?;
    emit::emit(&sel)
}
