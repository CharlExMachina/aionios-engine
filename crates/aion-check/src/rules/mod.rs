mod build;
mod comment;
mod deps;
mod dupes;
mod grave;
mod marker;
mod math;
pub(crate) mod reach;
mod scope;
mod suppress;
pub(crate) mod syntax;
mod unsafety;
mod waits;

use crate::Finding;
use crate::files::{Tree, Unit};
use crate::manifest::Dep;

pub(crate) fn run(tree: &Tree, out: &mut Vec<Finding>) {
    comment::check(tree, out);
    unsafety::check(tree, out);
    reach::check(tree, out);
    suppress::check(tree, out);
    marker::check(tree, out);
    grave::check(tree, out);
    deps::check(tree, out);
    dupes::check(tree, out);
    math::check(tree, out);
    build::check(tree, out);
    waits::check(tree, out);
}

pub(crate) fn crate_dir(dir: &str) -> String {
    if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    }
}

pub(crate) fn resolved_deps(tree: &Tree) -> Vec<(&Unit, Dep)> {
    let manifests: Vec<_> = tree.manifests().collect();
    let roots: Vec<(String, Vec<Dep>)> = manifests
        .iter()
        .filter(|(_, m)| m.has_table("workspace"))
        .map(|(u, m)| {
            let deps = m.deps().into_iter().filter(|d| d.workspace).collect();
            (crate_dir(u.dir()), deps)
        })
        .collect();
    let mut out = Vec::new();
    for (u, m) in &manifests {
        let dir = crate_dir(u.dir());
        let root = roots
            .iter()
            .filter(|(r, _)| dir.starts_with(r.as_str()))
            .max_by_key(|(r, _)| r.len());
        for mut d in m.deps() {
            if d.inherit
                && let Some(w) = root.and_then(|(_, ds)| ds.iter().find(|w| w.name == d.name))
            {
                d.package = w.package.clone();
                d.git = w.git.clone();
                d.rev = w.rev.clone();
                d.moving = w.moving;
                d.path = w.path.clone();
                d.features.extend(w.features.iter().cloned());
            }
            out.push((*u, d));
        }
    }
    out
}
