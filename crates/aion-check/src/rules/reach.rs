use super::crate_dir;
use super::scope::Scope;
use super::syntax::{close, main_fn, test_fns, test_mask};
use crate::files::{Kind, Tree, Unit};
use crate::json::{self, Value};
use crate::lex::{T, Tok};
use crate::{Error, Finding, Rule};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(crate) struct Site {
    key: String,
    line: u32,
    start: (u32, u32),
    end: (u32, u32),
    block: bool,
}

fn impl_name(t: &[Tok], k: usize) -> Option<String> {
    let mut angle = 0i32;
    let mut name = None;
    let mut j = k + 1;
    while let Some(x) = t.get(j) {
        if x.punct('{') || x.punct(';') || x.ident("where") {
            break;
        }
        if x.punct('<') {
            angle += 1;
        } else if x.punct('>') && !t[j - 1].punct('-') {
            angle -= 1;
        } else if angle == 0 && x.ident("for") {
            name = None;
        } else if angle == 0 && x.kind == T::Ident && !t[j - 1].punct('$') {
            name = Some(x.text.clone());
        }
        j += 1;
    }
    name
}

fn item_start(t: &[Tok], k: usize) -> bool {
    k == 0 || {
        let p = &t[k - 1];
        p.punct('}') || p.punct(';') || p.punct('{') || p.punct(']') || p.ident("unsafe")
    }
}

fn scope_name(t: &[Tok], k: usize) -> Option<String> {
    let x = &t[k];
    let named = |j: usize| {
        t.get(j)
            .filter(|y| y.kind == T::Ident)
            .map(|y| y.text.clone())
    };
    if x.ident("fn") || x.ident("mod") || x.ident("trait") {
        named(k + 1)
    } else if x.ident("macro_rules") && t.get(k + 1).is_some_and(|y| y.punct('!')) {
        named(k + 2)
    } else if x.ident("impl") && item_start(t, k) {
        impl_name(t, k)
    } else {
        None
    }
}

fn unsafe_fn(t: &[Tok], k: usize) -> Option<(String, usize)> {
    let mut j = k + 1;
    if t.get(j).is_some_and(|y| y.ident("extern")) {
        j += 1;
        if t.get(j).is_some_and(|y| y.kind == T::Str) {
            j += 1;
        }
    }
    let name = t
        .get(j + 1)
        .filter(|y| t[j].ident("fn") && y.kind == T::Ident)?;
    let mut b = j + 2;
    let mut inner = 0;
    while b < t.len() {
        if t[b].punct('(') || t[b].punct('[') {
            inner += 1;
        } else if t[b].punct(')') || t[b].punct(']') {
            inner -= 1;
        } else if inner == 0 && (t[b].punct('{') || t[b].punct(';')) {
            break;
        }
        b += 1;
    }
    t.get(b)
        .is_some_and(|y| y.punct('{'))
        .then(|| (name.text.clone(), b))
}

pub(crate) fn sites(u: &Unit) -> Vec<Site> {
    let t = &u.lexed.tokens;
    let mut out = Vec::new();
    let mut stack: Vec<(String, i32)> = Vec::new();
    let mut pending: Option<String> = None;
    let mut depth = 0i32;
    let mut nest = 0i32;
    for k in 0..t.len() {
        let x = &t[k];
        if let Some(name) = scope_name(t, k) {
            pending = Some(name);
        }
        let path = |extra: Option<&str>| {
            stack
                .iter()
                .map(|(n, _)| n.as_str())
                .chain(extra)
                .collect::<Vec<_>>()
                .join("::")
        };
        if x.ident("unsafe") {
            if t.get(k + 1).is_some_and(|y| y.punct('{')) {
                let end = &t[close(t, k + 1).min(t.len() - 1)];
                out.push(Site {
                    key: path(None),
                    line: x.line,
                    start: (x.line, x.col),
                    end: (end.line, end.col),
                    block: true,
                });
            } else if let Some((name, _)) = unsafe_fn(t, k) {
                out.push(Site {
                    key: path(Some(&name)),
                    line: x.line,
                    start: (x.line, x.col),
                    end: (x.line, x.col),
                    block: false,
                });
            }
        }
        if x.kind != T::Punct {
            continue;
        }
        match x.text.as_str() {
            "(" | "[" => nest += 1,
            ")" | "]" => nest -= 1,
            "{" => {
                depth += 1;
                if let Some(name) = pending.take() {
                    stack.push((name, depth));
                }
            }
            "}" => {
                if stack.last().is_some_and(|(_, d)| *d == depth) {
                    stack.pop();
                }
                depth -= 1;
            }
            ";" if nest == 0 => pending = None,
            _ => {}
        }
    }
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for s in &out {
        *count.entry(s.key.clone()).or_default() += 1;
    }
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for s in &mut out {
        if count[&s.key] > 1 {
            let n = seen.entry(s.key.clone()).or_default();
            *n += 1;
            s.key = format!("{}#{n}", s.key);
        }
    }
    out
}

struct MapEntry {
    file: String,
    key: String,
    test: String,
    line: u32,
}

fn site_map(u: &Unit) -> Vec<MapEntry> {
    let t = &u.lexed.tokens;
    let mut out = Vec::new();
    for k in 0..t.len() {
        let shape = t[k].punct('(')
            && t.get(k + 1).is_some_and(|x| x.kind == T::Str)
            && t.get(k + 2).is_some_and(|x| x.punct(','))
            && t.get(k + 3).is_some_and(|x| x.kind == T::Str)
            && t.get(k + 4).is_some_and(|x| x.punct(','))
            && t.get(k + 5).is_some_and(|x| x.kind == T::Str);
        if shape {
            out.push(MapEntry {
                file: t[k + 1].text.clone(),
                key: t[k + 3].text.clone(),
                test: t[k + 5].text.clone(),
                line: t[k + 1].line,
            });
        }
    }
    out
}

fn packages(tree: &Tree) -> Vec<String> {
    tree.manifests()
        .filter(|(_, m)| m.has_table("package"))
        .map(|(u, _)| crate_dir(u.dir()))
        .collect()
}

fn owner<'a>(dirs: &'a [String], path: &str) -> Option<&'a str> {
    dirs.iter()
        .filter(|d| path.starts_with(d.as_str()))
        .max_by_key(|d| d.len())
        .map(String::as_str)
}

fn runners(tree: &Tree, dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (u, m) in tree.manifests() {
        if crate_dir(u.dir()) != dir {
            continue;
        }
        let mut bounds: Vec<u32> = m.headers.iter().map(|(_, l)| *l).collect();
        bounds.push(u32::MAX);
        for (n, (header, line)) in m.headers.iter().enumerate() {
            if header != &["test"] {
                continue;
            }
            let next = bounds[n + 1];
            let field = |name: &str| {
                m.entries
                    .iter()
                    .find(|e| e.key == ["test", name] && e.line > *line && e.line < next)
            };
            let Some(name) = field("name").and_then(|e| e.val.str()) else {
                continue;
            };
            if !field("harness").is_some_and(|e| matches!(e.val, crate::manifest::Val::Bool(false)))
            {
                continue;
            }
            let path = field("path")
                .and_then(|e| e.val.str())
                .map_or_else(|| format!("{dir}tests/{name}.rs"), |p| format!("{dir}{p}"));
            if tree
                .rust()
                .any(|r| r.path == path && main_fn(&r.lexed.tokens))
            {
                out.push(name.to_string());
            }
        }
    }
    out
}

fn test_literals(tree: &Tree) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for u in &tree.units {
        let mask = if u.kind == Kind::Rust && !u.test {
            test_mask(&u.lexed.tokens)
        } else {
            vec![u.test; u.lexed.tokens.len()]
        };
        for (x, &m) in u.lexed.tokens.iter().zip(&mask) {
            if m && x.kind == T::Str {
                out.insert(x.text.clone());
            }
        }
    }
    out
}

fn literals(u: &Unit) -> Vec<(String, u32)> {
    let t = &u.lexed.tokens;
    let mask = if u.kind == Kind::Rust {
        test_mask(t)
    } else {
        vec![false; t.len()]
    };
    let mut out = Vec::new();
    for k in 0..t.len() {
        if mask[k] {
            continue;
        }
        let lit = match u.kind {
            Kind::Rust => {
                t[k].ident("fallback")
                    && k > 0
                    && (t[k - 1].punct('.') || t[k - 1].punct(':'))
                    && t.get(k + 1).is_some_and(|x| x.punct('('))
            }
            Kind::Js | Kind::Markup => {
                t[k].ident("reason") && t.get(k + 1).is_some_and(|x| x.punct(':') || x.punct('='))
            }
            _ => false,
        };
        if let Some(s) = t
            .get(k + 2)
            .filter(|x| lit && x.kind == T::Str && !x.text.is_empty())
        {
            out.push((s.text.clone(), s.line));
        }
    }
    out
}

fn site_units<'a>(tree: &'a Tree, scope: &Scope) -> Vec<&'a Unit> {
    tree.rust().filter(|u| scope.allowed(&u.path)).collect()
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    let scope = Scope::new(tree);
    let dirs = packages(tree);
    let mut by_crate: BTreeMap<&str, Vec<&Unit>> = BTreeMap::new();
    for u in site_units(tree, &scope) {
        match owner(&dirs, &u.path) {
            Some(dir) => by_crate.entry(dir).or_default().push(u),
            None => out.extend(
                sites(u)
                    .into_iter()
                    .map(|s| Finding::new(Rule::Reach, &u.path, s.line)),
            ),
        }
    }
    for (dir, units) in by_crate {
        let map_path = format!("{dir}tests/reach.rs");
        let map: Vec<MapEntry> = tree
            .units
            .iter()
            .filter(|u| u.path == map_path)
            .flat_map(site_map)
            .collect();
        let mut tests: BTreeSet<String> = tree
            .rust()
            .filter(|u| owner(&dirs, &u.path) == Some(dir))
            .flat_map(|u| test_fns(&u.lexed.tokens))
            .collect();
        tests.extend(runners(tree, dir));
        let mut keys: BTreeSet<(String, String)> = BTreeSet::new();
        for u in units {
            let rel = &u.path[dir.len()..];
            for s in sites(u) {
                if !map.iter().any(|e| e.file == rel && e.key == s.key) {
                    out.push(Finding::new(Rule::Reach, &u.path, s.line));
                }
                keys.insert((rel.to_string(), s.key));
            }
        }
        for e in &map {
            if !tests.contains(&e.test) || !keys.contains(&(e.file.clone(), e.key.clone())) {
                out.push(Finding::new(Rule::Reach, &map_path, e.line));
            }
        }
    }
    let named = test_literals(tree);
    for u in tree.units.iter().filter(|u| !u.test) {
        for (lit, line) in literals(u) {
            if !named.contains(&lit) {
                out.push(Finding::new(Rule::Reach, &u.path, line));
            }
        }
    }
}

struct Seg {
    at: (u32, u32),
    count: f64,
    counted: bool,
    gap: bool,
}

fn segments(file: &Value) -> Vec<Seg> {
    file.get("segments")
        .map(|s| s.items())
        .unwrap_or(&[])
        .iter()
        .filter_map(|seg| {
            let v = seg.items();
            Some(Seg {
                at: (v.first()?.num()? as u32, v.get(1)?.num()? as u32),
                count: v.get(2)?.num()?,
                counted: v.get(3)?.num()? != 0.0,
                gap: v.get(5).and_then(Value::num) == Some(1.0),
            })
        })
        .collect()
}

fn block_counts(segs: &[Seg], s: &Site) -> Vec<((u32, u32), f64)> {
    let mut out = Vec::new();
    if let Some(open) = segs
        .iter()
        .rev()
        .find(|g| g.at <= s.start && !g.gap)
        .filter(|g| g.counted)
    {
        out.push((s.start, open.count));
    }
    for g in segs
        .iter()
        .filter(|g| g.counted && !g.gap && g.at > s.start && g.at < s.end)
    {
        out.push((g.at, g.count));
    }
    out
}

fn tree_path(tree: &Tree, name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    tree.units
        .iter()
        .filter(|u| name == u.path || name.ends_with(&format!("/{}", u.path)))
        .max_by_key(|u| u.path.len())
        .map(|u| u.path.clone())
}

pub(crate) fn dynamic(tree: &Tree, coverage: &[PathBuf]) -> Result<Vec<Finding>, Error> {
    let mut files: BTreeMap<String, Vec<Vec<Seg>>> = BTreeMap::new();
    for path in coverage {
        let bytes = std::fs::read(path).map_err(|error| Error::Io {
            path: path.clone(),
            error,
        })?;
        let bad = || Error::Coverage { path: path.clone() };
        let parsed = json::parse(&bytes).map_err(|_| bad())?;
        let data = parsed.value.get("data").ok_or_else(bad)?;
        for export in data.items() {
            for file in export.get("files").map(Value::items).unwrap_or(&[]) {
                let Some((name, _)) = file.get("filename").and_then(Value::str) else {
                    continue;
                };
                let Some(rel) = tree_path(tree, name) else {
                    continue;
                };
                let mut segs = segments(file);
                segs.sort_by_key(|s| s.at);
                files.entry(rel).or_default().push(segs);
            }
        }
    }
    let scope = Scope::new(tree);
    let mut out = Vec::new();
    for u in site_units(tree, &scope) {
        let runs = files.get(&u.path).map(Vec::as_slice).unwrap_or(&[]);
        for s in sites(u).into_iter().filter(|s| s.block) {
            let mut best: BTreeMap<(u32, u32), f64> = BTreeMap::new();
            for run in runs {
                for (at, count) in block_counts(run, &s) {
                    let slot = best.entry(at).or_insert(0.0);
                    *slot = slot.max(count);
                }
            }
            if best.is_empty() || best.values().any(|&c| c <= 0.0) {
                out.push(Finding::new(Rule::Reach, &u.path, s.line));
            }
        }
    }
    Ok(out)
}
