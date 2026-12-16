use super::syntax::{close, test_mask};
use crate::files::{Kind, Tree, Unit};
use crate::lex::{T, Tok};
use crate::words::bounded;
use crate::{Finding, Rule, policy};
use std::collections::HashMap;

const ITEMS: &[&str] = &[
    "fn", "struct", "enum", "const", "type", "trait", "static", "union",
];
const QUALIFIERS: &[&str] = &["async", "unsafe", "extern", "default", "safe"];

fn rust_defs(t: &[Tok], mask: &[bool]) -> Vec<usize> {
    let mut out = Vec::new();
    for k in 0..t.len() {
        if !t[k].ident("pub") || mask[k] {
            continue;
        }
        let mut j = k + 1;
        if t.get(j).is_some_and(|x| x.punct('(')) {
            j = close(t, j) + 1;
        }
        loop {
            match t.get(j) {
                Some(x) if x.kind == T::Ident && QUALIFIERS.contains(&x.text.as_str()) => j += 1,
                Some(x) if x.kind == T::Str => j += 1,
                Some(x)
                    if x.ident("const")
                        && t.get(j + 1).is_some_and(|y| {
                            y.ident("fn") || QUALIFIERS.contains(&y.text.as_str())
                        }) =>
                {
                    j += 1
                }
                _ => break,
            }
        }
        let Some(kind) = t
            .get(j)
            .filter(|x| x.kind == T::Ident && ITEMS.contains(&x.text.as_str()))
        else {
            continue;
        };
        let mut n = j + 1;
        if kind.text == "static" && t.get(n).is_some_and(|x| x.ident("mut")) {
            n += 1;
        }
        if !t.get(n).is_some_and(|x| x.kind == T::Ident) {
            continue;
        }
        out.push(n);
        if kind.text == "enum" {
            let Some(open) = (n..t.len()).find(|&b| t[b].punct('{') || t[b].punct(';')) else {
                continue;
            };
            if !t[open].punct('{') {
                continue;
            }
            let end = close(t, open);
            let mut b = open + 1;
            let mut expect = true;
            while b < end {
                if t[b].punct('#') && t.get(b + 1).is_some_and(|x| x.punct('[')) {
                    b = close(t, b + 1) + 1;
                    continue;
                }
                if t[b].punct('(') || t[b].punct('{') || t[b].punct('[') {
                    b = close(t, b) + 1;
                    continue;
                }
                if t[b].punct(',') {
                    expect = true;
                } else if expect && t[b].kind == T::Ident {
                    out.push(b);
                    expect = false;
                }
                b += 1;
            }
        }
    }
    out
}

fn js_defs(t: &[Tok]) -> Vec<usize> {
    let mut out = Vec::new();
    for k in 0..t.len() {
        if !t[k].ident("export") {
            continue;
        }
        let mut j = k + 1;
        if t.get(j).is_some_and(|x| x.ident("async")) {
            j += 1;
        }
        let Some(x) = t.get(j) else {
            continue;
        };
        if !(x.ident("function")
            || x.ident("class")
            || x.ident("const")
            || x.ident("let")
            || x.ident("var"))
        {
            continue;
        }
        j += 1;
        if t.get(j).is_some_and(|x| x.punct('*')) {
            j += 1;
        }
        if t.get(j).is_some_and(|x| x.kind == T::Ident) {
            out.push(j);
        }
    }
    out
}

fn mask_of(u: &Unit) -> Vec<bool> {
    if u.test {
        vec![true; u.lexed.tokens.len()]
    } else if u.kind == Kind::Rust {
        test_mask(&u.lexed.tokens)
    } else {
        vec![false; u.lexed.tokens.len()]
    }
}

fn coded(u: &Unit) -> bool {
    matches!(u.kind, Kind::Rust | Kind::Js | Kind::Markup)
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    let mut uses: HashMap<&str, u32> = HashMap::new();
    let masks: Vec<Vec<bool>> = tree.units.iter().map(mask_of).collect();
    for (u, mask) in tree.units.iter().zip(&masks) {
        if !coded(u) {
            continue;
        }
        for (x, &m) in u.lexed.tokens.iter().zip(mask) {
            if x.kind == T::Ident && !m {
                *uses.entry(x.text.as_str()).or_default() += 1;
            }
        }
    }
    for (u, mask) in tree.units.iter().zip(&masks) {
        if !coded(u) || u.test || policy::in_flight(tree.repo, &u.path) {
            continue;
        }
        let t = &u.lexed.tokens;
        let defs = match u.kind {
            Kind::Rust => rust_defs(t, mask),
            _ => js_defs(t),
        };
        for d in defs {
            if uses.get(t[d].text.as_str()).copied().unwrap_or(0) <= 1 {
                out.push(Finding::new(Rule::Unused, &u.path, t[d].line));
            }
        }
    }
    features(tree, out);
}

fn features(tree: &Tree, out: &mut Vec<Finding>) {
    let manifests: Vec<_> = tree.manifests().collect();
    let lines: Vec<&str> = tree
        .units
        .iter()
        .filter(|u| u.kind != Kind::Data && !u.manifest() && !u.lockfile())
        .flat_map(|u| u.text.lines())
        .filter(|l| l.contains("--features") || l.contains("-F ") || l.contains("--all-features"))
        .collect();
    for (u, m) in &manifests {
        if policy::in_flight(tree.repo, &u.path) {
            continue;
        }
        let Some(package) = m.package() else {
            continue;
        };
        for e in &m.entries {
            if e.key.len() != 2 || e.key[0] != "features" {
                continue;
            }
            let name = e.key[1].as_str();
            if name == "default" {
                if e.val.strings().is_empty() {
                    out.push(Finding::new(Rule::Unused, &u.path, e.line));
                }
                continue;
            }
            let qualified = [format!("{package}/{name}"), format!("{package}?/{name}")];
            let local = m
                .entries
                .iter()
                .filter(|o| o.key.len() == 2 && o.key[0] == "features" && o.key[1] != name)
                .any(|o| o.val.strings().contains(&name));
            let remote = manifests.iter().any(|(_, o)| {
                o.entries
                    .iter()
                    .filter(|f| f.key.len() == 2 && f.key[0] == "features")
                    .any(|f| {
                        f.val
                            .strings()
                            .iter()
                            .any(|s| qualified.iter().any(|q| q == s))
                    })
                    || o.deps()
                        .iter()
                        .any(|d| d.package == package && d.features.iter().any(|f| f == name))
            });
            let built = lines
                .iter()
                .any(|l| l.contains("--all-features") || !bounded(l, name).is_empty());
            if !(local || remote || built) {
                out.push(Finding::new(Rule::Unused, &u.path, e.line));
            }
        }
    }
}
