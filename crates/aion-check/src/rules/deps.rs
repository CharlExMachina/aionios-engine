use super::{crate_dir, resolved_deps};
use crate::files::{Kind, Tree, Unit};
use crate::lex::T;
use crate::{Finding, Repo, Rule, json, manifest, policy};
use std::collections::BTreeMap;

fn full_rev(rev: &str) -> bool {
    rev.len() == 40
        && rev
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

fn lock_source(source: &str) -> Option<(Option<&str>, Option<&str>)> {
    if !source.starts_with("git+") || !source.contains(policy::ENGINE_REPO) {
        return None;
    }
    let (url, commit) = match source.split_once('#') {
        Some((u, c)) => (u, Some(c)),
        None => (source, None),
    };
    let rev = url
        .split_once('?')
        .and_then(|(_, q)| q.split('&').find_map(|kv| kv.strip_prefix("rev=")));
    Some((rev, commit))
}

fn pins(tree: &Tree, out: &mut Vec<Finding>) {
    let mut revs: Vec<(String, &str, u32)> = Vec::new();
    for (u, m) in tree.manifests() {
        for (header, line) in &m.headers {
            if header
                .first()
                .is_some_and(|h| h == "patch" || h == "replace")
            {
                out.push(Finding::new(Rule::Dependency, &u.path, *line));
            }
        }
    }
    for (u, d) in resolved_deps(tree) {
        let engine = d
            .git
            .as_deref()
            .is_some_and(|g| g.contains(policy::ENGINE_REPO));
        if d.inherit {
            continue;
        }
        if tree.repo == Repo::Engine {
            if engine {
                out.push(Finding::new(Rule::Dependency, &u.path, d.line));
            }
            continue;
        }
        if let Some((_, line)) = d.path.filter(|_| d.package.starts_with("aion-")) {
            out.push(Finding::new(Rule::Dependency, &u.path, line));
        }
        if !engine {
            continue;
        }
        if let Some(line) = d.moving {
            out.push(Finding::new(Rule::Dependency, &u.path, line));
            continue;
        }
        match d.rev {
            Some((rev, line)) if full_rev(&rev) => revs.push((rev, &u.path, line)),
            Some((_, line)) => out.push(Finding::new(Rule::Dependency, &u.path, line)),
            None => out.push(Finding::new(Rule::Dependency, &u.path, d.line)),
        }
    }
    if tree.repo == Repo::Engine {
        return;
    }
    for u in &tree.units {
        if u.name() == "Cargo.lock" {
            for x in &u.lexed.tokens {
                let Some((rev, commit)) =
                    (x.kind == T::Str).then(|| lock_source(&x.text)).flatten()
                else {
                    continue;
                };
                match rev {
                    Some(rev) if full_rev(rev) && commit == Some(rev) => {
                        revs.push((rev.to_string(), &u.path, x.line))
                    }
                    _ => out.push(Finding::new(Rule::Dependency, &u.path, x.line)),
                }
            }
        }
        if u.name() == "aionios.json"
            && let Ok(parsed) = json::parse(&u.bytes)
        {
            let rev = parsed
                .value
                .get("toolchain")
                .and_then(|t| t.get("revision"))
                .and_then(json::Value::str);
            let root = u.path == "aionios.json";
            match rev {
                Some((rev, line)) if root && !full_rev(rev) => {
                    out.push(Finding::new(Rule::Dependency, &u.path, line))
                }
                Some((rev, line)) => revs.push((rev.to_string(), &u.path, line)),
                None if root => out.push(Finding::new(Rule::Dependency, &u.path, 0)),
                None => {}
            }
        }
    }
    let first = revs.first().map(|r| r.0.clone());
    if revs.iter().any(|r| Some(&r.0) != first.as_ref()) {
        for (_, path, line) in revs {
            out.push(Finding::new(Rule::Dependency, path, line));
        }
    }
}

fn banned_crate(repo: Repo, name: &str) -> bool {
    policy::BANNED_CRATES.contains(&name)
        || repo == Repo::Game && policy::GAME_BANNED_CRATES.contains(&name)
}

fn locks(tree: &Tree, out: &mut Vec<Finding>) {
    for u in tree.units.iter().filter(|u| u.name() == "Cargo.lock") {
        let m = manifest::parse(&u.lexed.tokens);
        let mut seen: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        for e in &m.entries {
            let Some(name) = e.val.str().filter(|_| e.key == ["package", "name"]) else {
                continue;
            };
            if banned_crate(tree.repo, name) {
                out.push(Finding::new(Rule::Dependency, &u.path, e.line));
            }
            if name.starts_with("aion-") || name.starts_with("whisker-") {
                seen.entry(name).or_default().push(e.line);
            }
        }
        for lines in seen.values().filter(|l| l.len() > 1) {
            for &line in lines {
                out.push(Finding::new(Rule::Dependency, &u.path, line));
            }
        }
    }
}

fn owner<'a>(dirs: &'a [String], path: &str) -> Option<&'a str> {
    dirs.iter()
        .filter(|d| path.starts_with(d.as_str()))
        .max_by_key(|d| d.len())
        .map(String::as_str)
}

fn declared(tree: &Tree, out: &mut Vec<Finding>) {
    let manifests: Vec<(&Unit, manifest::Manifest)> = tree.manifests().collect();
    let dirs: Vec<String> = manifests
        .iter()
        .filter(|(_, m)| m.has_table("package"))
        .map(|(u, _)| crate_dir(u.dir()))
        .collect();
    let readers: Vec<&Unit> = tree
        .units
        .iter()
        .filter(|u| u.kind != Kind::Data && !u.manifest() && !u.lockfile())
        .filter(|u| u.text.contains("metadata"))
        .collect();
    for (u, m) in &manifests {
        if !m.has_table("package") {
            continue;
        }
        if tree.repo == Repo::Game
            && let Some(e) = m.get(&["package", "name"])
            && e.val
                .str()
                .is_some_and(|name| policy::GAME_BANNED_CRATES.contains(&name))
        {
            out.push(Finding::new(Rule::Dependency, &u.path, e.line));
        }
        let dir = crate_dir(u.dir());
        let idents: Vec<&str> = tree
            .rust()
            .filter(|r| owner(&dirs, &r.path) == Some(dir.as_str()))
            .flat_map(|r| r.lexed.tokens.iter())
            .filter(|x| x.kind == T::Ident)
            .map(|x| x.text.as_str())
            .collect();
        for d in m.deps() {
            if d.workspace {
                continue;
            }
            let ident = d.name.replace('-', "_");
            let switch = d.dev
                && d.package == policy::BUILD_PACKAGE
                && d.features.iter().any(|f| f == policy::DEV_FEATURE);
            let used = switch
                || idents.contains(&ident.as_str())
                || readers.iter().any(|r| {
                    r.text.contains(&format!("\"{}\"", d.package))
                        || r.text.contains(&format!("'{}'", d.package))
                });
            if !used {
                out.push(Finding::new(Rule::Dependency, &u.path, d.line));
            }
        }
    }
}

fn banned(tree: &Tree, out: &mut Vec<Finding>) {
    for (u, d) in resolved_deps(tree) {
        if banned_crate(tree.repo, &d.package) {
            out.push(Finding::new(Rule::Dependency, &u.path, d.line));
        }
    }
}

fn glob(pattern: &str, path: &str) -> bool {
    let p: Vec<&str> = pattern.split('/').collect();
    let s: Vec<&str> = path.split('/').collect();
    fn seg(p: &str, s: &str) -> bool {
        match p.split_once('*') {
            None => p == s,
            Some((a, b)) => {
                s.len() >= a.len() + b.len() && s.starts_with(a) && seg_rest(b, &s[a.len()..])
            }
        }
    }
    fn seg_rest(b: &str, s: &str) -> bool {
        if !b.contains('*') {
            return s.ends_with(b);
        }
        (0..=s.len()).any(|k| s.is_char_boundary(k) && seg(b, &s[k..]))
    }
    fn walk(p: &[&str], s: &[&str]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some(&"**"), _) => walk(&p[1..], s) || (!s.is_empty() && walk(p, &s[1..])),
            (Some(a), Some(b)) => seg(a, b) && walk(&p[1..], &s[1..]),
            _ => false,
        }
    }
    walk(&p, &s)
}

fn scripts(tree: &Tree, out: &mut Vec<Finding>) {
    let mut globs: Vec<String> = Vec::new();
    for u in tree.units.iter().filter(|u| u.name() == "package.json") {
        let Ok(parsed) = json::parse(&u.bytes) else {
            continue;
        };
        let Some(json::Value::Obj(members)) = parsed.value.get("scripts") else {
            continue;
        };
        for (_, v) in members {
            for word in v.str().map_or("", |s| s.0).split_whitespace() {
                let word = word.trim_matches(['"', '\'']);
                if word.contains('*') {
                    globs.push(format!(
                        "{}{}",
                        crate_dir(u.dir()),
                        word.trim_start_matches("./")
                    ));
                }
            }
        }
    }
    for u in &tree.units {
        let ext = u.name().rsplit('.').next().unwrap_or("");
        if !matches!(ext, "mjs" | "sh") {
            continue;
        }
        let named = tree
            .units
            .iter()
            .any(|o| o.path != u.path && o.kind != Kind::Data && o.text.contains(u.name()))
            || globs.iter().any(|g| glob(g, &u.path));
        if !named {
            out.push(Finding::new(Rule::Dependency, &u.path, 0));
        }
    }
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    pins(tree, out);
    locks(tree, out);
    declared(tree, out);
    banned(tree, out);
    scripts(tree, out);
}
