use super::resolved_deps;
use crate::files::{Kind, Tree, Unit};
use crate::json::Value;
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

const CATALOG: &[&str] = &["schema", "identity", "engine", "report", "seal"];
const IDENTITY: &[&str] = &["project", "experiment", "edition", "catalog"];
const REPORT: &[&str] = &["rules", "fixture", "reference", "variants"];
const DECISION: &[&str] = &[
    "previous",
    "hash",
    "edition",
    "seal",
    "engine",
    "platform",
    "unix_seconds",
    "author",
    "reason",
    "rollback",
    "variant",
    "fingerprint",
    "proof",
];

fn shaped(v: &Value, keys: &[&str]) -> bool {
    match v {
        Value::Obj(members) => {
            members.len() == keys.len() && keys.iter().all(|k| members.iter().any(|(m, _)| m == k))
        }
        _ => false,
    }
}

fn strings<'a>(v: &'a Value, out: &mut Vec<(&'a str, u32)>) {
    match v {
        Value::Str(s, line) => out.push((s, *line)),
        Value::Arr(items) => items.iter().for_each(|x| strings(x, out)),
        Value::Obj(members) => members.iter().for_each(|(_, x)| strings(x, out)),
        _ => {}
    }
}

fn attestations(u: &Unit) -> BTreeSet<(String, u32)> {
    let Some(parsed) = (u.kind == Kind::Json)
        .then(|| json::parse(&u.bytes).ok())
        .flatten()
    else {
        return BTreeSet::new();
    };
    let v = &parsed.value;
    let catalog = shaped(v, CATALOG)
        && v.get("identity").is_some_and(|i| shaped(i, IDENTITY))
        && v.get("report").is_some_and(|r| shaped(r, REPORT));
    let mut found = Vec::new();
    if catalog || shaped(v, DECISION) {
        found.extend(v.get("engine").and_then(Value::str));
        found.extend(v.get("seal").and_then(Value::str));
    }
    if let Some(fixture) = v
        .get("report")
        .and_then(|r| r.get("fixture"))
        .filter(|_| catalog)
    {
        strings(fixture, &mut found);
    }
    found
        .into_iter()
        .map(|(s, line)| (s.to_ascii_lowercase(), line))
        .collect()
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
    let mut seen: BTreeMap<String, Vec<(&str, u32, bool)>> = BTreeMap::new();
    for u in &tree.units {
        if u.kind == Kind::Data || u.pinned || u.lockfile() {
            continue;
        }
        let attested = attestations(u);
        let mut local: BTreeMap<String, (u32, bool)> = BTreeMap::new();
        for (run, line) in runs(&u.text) {
            if digest(&run) && !pins.contains(&(u.path.clone(), line)) {
                let run = run.to_ascii_lowercase();
                let attest = attested.contains(&(run.clone(), line));
                let entry = local.entry(run).or_insert((line, true));
                entry.1 &= attest;
            }
        }
        for (d, (line, attest)) in local {
            seen.entry(d).or_default().push((&u.path, line, attest));
        }
    }
    let pairs = policy::generated(tree.repo);
    for holders in seen.values().filter(|h| h.len() > 1) {
        if holders.iter().all(|h| h.2) {
            continue;
        }
        let generated = holders.len() == 2 && {
            let (a, b) = (holders[0].0, holders[1].0);
            pairs.iter().any(|(g, i)| {
                (a.starts_with(g) && b.starts_with(i)) || (b.starts_with(g) && a.starts_with(i))
            })
        };
        if generated {
            continue;
        }
        for (path, line, _) in holders.iter().filter(|h| !h.2) {
            out.push(Finding::new(Rule::Duplicate, path, *line));
        }
    }
}
