use crate::files::{Kind, Tree};
use crate::words::runs;
use crate::{Finding, Rule, policy};
use std::collections::BTreeMap;

fn digest(run: &str) -> bool {
    run.len() >= 32 && run.len() != 40 && run.chars().all(|c| c.is_ascii_hexdigit())
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    let mut same: BTreeMap<&[u8], Vec<&str>> = BTreeMap::new();
    for u in &tree.units {
        if u.name() != "pending.tsv" {
            same.entry(&u.bytes).or_default().push(&u.path);
        }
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
            if digest(&run) {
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
