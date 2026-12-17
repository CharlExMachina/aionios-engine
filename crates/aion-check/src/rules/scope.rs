use super::syntax::{attrs, skip_attrs};
use crate::files::{Tree, resolve};
use crate::lex::T;
use crate::policy;
use std::collections::BTreeSet;

fn includes(tree: &Tree) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for u in tree.rust() {
        let t = &u.lexed.tokens;
        for a in attrs(t) {
            let m = a.meta(t);
            let Some([target]) = m.value.filter(|_| m.path == "path") else {
                continue;
            };
            if target.kind != T::Str {
                continue;
            }
            let mut k = skip_attrs(t, a.end + 1);
            if t.get(k).is_some_and(|x| x.ident("pub")) {
                k += 1;
            }
            if t.get(k).is_some_and(|x| x.ident("mod"))
                && let Some(file) = resolve(u.dir(), &target.text)
            {
                out.push((u.path.clone(), file));
            }
        }
    }
    out
}

pub(crate) struct Scope {
    allowed: BTreeSet<String>,
}

impl Scope {
    pub(crate) fn new(tree: &Tree) -> Scope {
        let mut allowed: BTreeSet<String> = tree
            .rust()
            .filter(|u| policy::unsafe_location(tree.repo, &u.path))
            .map(|u| u.path.clone())
            .collect();
        let edges = includes(tree);
        loop {
            let denied: Vec<String> = edges
                .iter()
                .filter(|(from, to)| allowed.contains(to) && !allowed.contains(from))
                .map(|(_, to)| to.clone())
                .collect();
            if denied.is_empty() {
                break;
            }
            for d in denied {
                allowed.remove(&d);
            }
        }
        Scope { allowed }
    }

    pub(crate) fn allowed(&self, path: &str) -> bool {
        self.allowed.contains(path)
    }
}
