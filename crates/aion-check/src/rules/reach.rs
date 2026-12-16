use super::syntax::{close, test_fns, test_mask};
use crate::files::{Kind, Tree, Unit};
use crate::json::{self, Value};
use crate::lex::T;
use crate::{Error, Finding, Repo, Rule, policy};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

pub(crate) struct Site {
    func: String,
    line: u32,
    end: u32,
    block: bool,
}

fn sites(u: &Unit) -> Vec<Site> {
    let t = &u.lexed.tokens;
    let mut out = Vec::new();
    let mut stack: Vec<(String, i32)> = Vec::new();
    let mut pending: Option<String> = None;
    let mut depth = 0i32;
    let mut nest = 0i32;
    for k in 0..t.len() {
        let x = &t[k];
        if (x.ident("fn") || (x.ident("macro_rules") && t.get(k + 1).is_some_and(|y| y.punct('!'))))
            && let Some(name) = t[k + 1..].iter().take(2).find(|y| y.kind == T::Ident)
        {
            pending = Some(name.text.clone());
        }
        if x.ident("unsafe") {
            let current = stack.last().map(|(n, _)| n.clone()).unwrap_or_default();
            if t.get(k + 1).is_some_and(|y| y.punct('{')) {
                let end = close(t, k + 1);
                out.push(Site {
                    func: current,
                    line: x.line,
                    end: t.get(end).map_or(x.line, |y| y.line),
                    block: true,
                });
            } else {
                let mut j = k + 1;
                if t.get(j).is_some_and(|y| y.ident("extern")) {
                    j += 1;
                    if t.get(j).is_some_and(|y| y.kind == T::Str) {
                        j += 1;
                    }
                }
                if t.get(j).is_some_and(|y| y.ident("fn"))
                    && let Some(name) = t.get(j + 1).filter(|y| y.kind == T::Ident)
                {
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
                    if t.get(b).is_some_and(|y| y.punct('{')) {
                        out.push(Site {
                            func: name.text.clone(),
                            line: x.line,
                            end: x.line,
                            block: false,
                        });
                    }
                }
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
    out
}

struct MapEntry {
    file: String,
    func: String,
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
                func: t[k + 3].text.clone(),
                test: t[k + 5].text.clone(),
                line: t[k + 1].line,
            });
        }
    }
    out
}

fn roots(repo: Repo) -> Vec<(&'static str, Option<&'static str>)> {
    match repo {
        Repo::Engine => policy::ENGINE_UNSAFE
            .iter()
            .map(|p| {
                if p.ends_with('/') {
                    (*p, None)
                } else {
                    (policy::INPUT_CRATE, Some(*p))
                }
            })
            .collect(),
        Repo::Game => Vec::new(),
    }
}

fn site_units<'a>(tree: &'a Tree, root: &str, only: Option<&str>) -> Vec<&'a Unit> {
    tree.rust()
        .filter(|u| u.path.starts_with(root) && u.path.ends_with(".rs"))
        .filter(|u| only.is_none_or(|o| u.path == o))
        .collect()
}

fn test_text(tree: &Tree) -> String {
    let mut text = String::new();
    for u in &tree.units {
        if u.test {
            text.push_str(&u.text);
            text.push('\n');
        } else if u.kind == Kind::Rust {
            let mask = test_mask(&u.lexed.tokens);
            for (x, &m) in u.lexed.tokens.iter().zip(&mask) {
                if m && x.kind == T::Str {
                    text.push_str(&x.text);
                    text.push('\n');
                }
            }
        }
    }
    text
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

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    for (root, only) in roots(tree.repo) {
        let units = site_units(tree, root, only);
        let map_path = format!("{root}tests/reach.rs");
        let map: Vec<MapEntry> = tree
            .units
            .iter()
            .filter(|u| u.path == map_path)
            .flat_map(site_map)
            .collect();
        let tests: BTreeSet<String> = tree
            .rust()
            .filter(|u| u.path.starts_with(root))
            .flat_map(|u| test_fns(&u.lexed.tokens))
            .collect();
        for u in units {
            let rel = &u.path[root.len()..];
            for s in sites(u) {
                if !map.iter().any(|e| e.file == rel && e.func == s.func) {
                    out.push(Finding::new(Rule::Reach, &u.path, s.line));
                }
            }
        }
        for e in &map {
            if !tests.contains(&e.test) {
                out.push(Finding::new(Rule::Reach, &map_path, e.line));
            }
        }
    }
    let named = test_text(tree);
    for u in tree.units.iter().filter(|u| !u.test) {
        for (lit, line) in literals(u) {
            if !named.contains(&lit) {
                out.push(Finding::new(Rule::Reach, &u.path, line));
            }
        }
    }
}

struct Seg {
    line: u32,
    count: f64,
    has: bool,
    start: bool,
}

fn segments(file: &Value) -> Vec<Seg> {
    file.get("segments")
        .map(|s| s.items())
        .unwrap_or(&[])
        .iter()
        .filter_map(|seg| {
            let v = seg.items();
            Some(Seg {
                line: v.first()?.num()? as u32,
                count: v.get(2)?.num()?,
                has: v.get(3)?.num()? != 0.0,
                start: v.get(4)?.num()? != 0.0 && v.get(5).and_then(Value::num) != Some(1.0),
            })
        })
        .collect()
}

fn line_state(segs: &[Seg], line: u32) -> Option<bool> {
    let wrapped = segs.iter().rev().find(|s| s.line < line);
    let starts: Vec<&Seg> = segs
        .iter()
        .filter(|s| s.line == line && s.has && s.start)
        .collect();
    let mut count = wrapped.filter(|w| w.has).map(|w| w.count);
    for s in &starts {
        count = Some(count.map_or(s.count, |c| c.max(s.count)));
    }
    count.map(|c| c > 0.0)
}

pub(crate) fn dynamic(tree: &Tree, coverage: &[PathBuf]) -> Result<Vec<Finding>, Error> {
    let mut files: HashMap<String, Vec<Vec<Seg>>> = HashMap::new();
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
                let Ok(rel) = std::path::Path::new(name).strip_prefix(&tree.root) else {
                    continue;
                };
                let mut segs = segments(file);
                segs.sort_by_key(|s| s.line);
                files
                    .entry(rel.to_string_lossy().into_owned())
                    .or_default()
                    .push(segs);
            }
        }
    }
    let mut out = Vec::new();
    for (root, only) in roots(tree.repo) {
        for u in site_units(tree, root, only) {
            for s in sites(u).into_iter().filter(|s| s.block) {
                let runs = files.get(&u.path).map(Vec::as_slice).unwrap_or(&[]);
                let mut mapped = false;
                let mut missed = false;
                for line in s.line..=s.end {
                    let states: Vec<bool> =
                        runs.iter().filter_map(|r| line_state(r, line)).collect();
                    if states.is_empty() {
                        continue;
                    }
                    mapped = true;
                    if !states.iter().any(|&e| e) {
                        missed = true;
                    }
                }
                if !mapped || missed {
                    out.push(Finding::new(Rule::Reach, &u.path, s.line));
                }
            }
        }
    }
    Ok(out)
}
