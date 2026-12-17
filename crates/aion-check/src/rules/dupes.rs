use super::resolved_deps;
use crate::files::{Kind, Tree};
use crate::words::runs;
use crate::{Finding, Repo, Rule, json, policy};
use std::collections::{BTreeMap, BTreeSet};

fn digest(run: &str) -> bool {
    run.len() >= 32 && run.chars().all(|c| c.is_ascii_hexdigit())
}

fn pin_fields(tree: &Tree) -> BTreeSet<(String, u32)> {
    let mut out = BTreeSet::new();
    if tree.repo != Repo::Game {
        return out;
    }
    for (u, d) in resolved_deps(tree) {
        let engine = d
            .git
            .as_deref()
            .is_some_and(|g| g.contains(policy::ENGINE_REPO));
        if let Some((_, line)) = d.rev.filter(|_| engine) {
            out.insert((u.path.clone(), line));
        }
    }
    for u in tree.units.iter().filter(|u| u.name() == "aionios.json") {
        if let Ok(parsed) = json::parse(&u.bytes)
            && let Some((_, line)) = parsed
                .value
                .get("toolchain")
                .and_then(|t| t.get("revision"))
                .and_then(json::Value::str)
        {
            out.insert((u.path.clone(), line));
        }
    }
    out
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    let pins = pin_fields(tree);
    let mut same: BTreeMap<&[u8], Vec<&str>> = BTreeMap::new();
    for u in &tree.units {
        same.entry(&u.bytes).or_default().push(&u.path);
    }
    for paths in same.values().filter(|p| p.len() > 1) {
        for p in paths {
            out.push(Finding::new(Rule::Duplicate, p, 0));
        }
    }
    let mut seen: BTreeMap<String, Vec<(&str, u32)>> = BTreeMap::new();
    for u in &tree.units {
        if u.kind == Kind::Data || u.pinned || u.lockfile() {
            continue;
        }
        let mut local: BTreeMap<String, u32> = BTreeMap::new();
        for (run, line) in runs(&u.text) {
            if digest(&run) && !pins.contains(&(u.path.clone(), line)) {
                local.entry(run.to_ascii_lowercase()).or_insert(line);
            }
        }
        for (d, line) in local {
            seen.entry(d).or_default().push((&u.path, line));
        }
    }
    let pairs = policy::generated(tree.repo);
    for holders in seen.values().filter(|h| h.len() > 1) {
        let generated = holders.len() == 2 && {
            let (a, b) = (holders[0].0, holders[1].0);
            pairs.iter().any(|(g, i)| {
                (a.starts_with(g) && b.starts_with(i)) || (b.starts_with(g) && a.starts_with(i))
            })
        };
        if generated {
            continue;
        }
        for (path, line) in holders {
            out.push(Finding::new(Rule::Duplicate, path, *line));
        }
    }
}
