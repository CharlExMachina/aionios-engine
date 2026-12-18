use super::crate_dir;
use super::syntax::{attrs, close};
use crate::files::Tree;
use crate::lex::{T, Tok};
use crate::{Finding, Repo, Rule, policy};
use std::collections::BTreeSet;

fn dev_feature(t: &[Tok]) -> impl Iterator<Item = u32> + '_ {
    t.windows(3)
        .filter(|w| {
            w[0].ident("feature")
                && w[1].punct('=')
                && w[2].kind == T::Str
                && w[2].text == policy::DEV_FEATURE
        })
        .map(|w| w[0].line)
}

fn exempt(tree: &Tree, path: &str) -> bool {
    tree.repo == Repo::Engine && path.starts_with(policy::BUILD_CRATE)
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    for u in tree.rust().filter(|u| !exempt(tree, &u.path)) {
        let t = &u.lexed.tokens;
        let mut lines = BTreeSet::new();
        for a in attrs(t) {
            lines.extend(dev_feature(&t[a.open..a.end.min(t.len())]));
        }
        for k in 0..t.len() {
            if t[k].ident("cfg")
                && t.get(k + 1).is_some_and(|x| x.punct('!'))
                && t
                    .get(k + 2)
                    .is_some_and(|x| x.punct('(') || x.punct('[') || x.punct('{'))
            {
                lines.extend(dev_feature(&t[k + 2..close(t, k + 2).min(t.len())]));
            }
        }
        out.extend(
            lines
                .into_iter()
                .map(|l| Finding::new(Rule::Build, &u.path, l)),
        );
    }
    for (u, m) in tree.manifests() {
        if exempt(tree, &crate_dir(u.dir())) {
            continue;
        }
        if let Some(e) = m.get(&["features", policy::DEV_FEATURE])
            && !e.val.strings().contains(&policy::DEV_ENABLES)
        {
            out.push(Finding::new(Rule::Build, &u.path, e.line));
        }
    }
}
