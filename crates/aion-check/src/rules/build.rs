use super::crate_dir;
use super::syntax::{attrs, close};
use crate::files::Tree;
use crate::lex::{T, Tok};
use crate::{Finding, Repo, Rule, policy};
use std::collections::BTreeSet;

fn banned_cfg(t: &[Tok], game: bool) -> impl Iterator<Item = u32> + '_ {
    t.windows(3)
        .filter(move |w| {
            w[1].punct('=')
                && (w[0].ident("feature") && w[2].is(T::Str, policy::DEV_FEATURE)
                    || game
                        && policy::GAME_BANNED_CFG
                            .iter()
                            .any(|(key, value)| w[0].ident(key) && w[2].is(T::Str, value)))
        })
        .map(|w| w[0].line)
}

fn exempt(tree: &Tree, path: &str) -> bool {
    tree.repo == Repo::Engine && path.starts_with(policy::BUILD_CRATE)
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    let game = tree.repo == Repo::Game;
    for u in tree.rust().filter(|u| !exempt(tree, &u.path)) {
        let t = &u.lexed.tokens;
        let mut lines = BTreeSet::new();
        for a in attrs(t) {
            let body = a.body(t);
            let cfg = body
                .first()
                .is_some_and(|x| x.ident("cfg") || x.ident("cfg_attr"));
            lines.extend(banned_cfg(body, game && cfg));
        }
        for k in 0..t.len() {
            if t[k].ident("cfg")
                && t.get(k + 1).is_some_and(|x| x.punct('!'))
                && t.get(k + 2)
                    .is_some_and(|x| x.punct('(') || x.punct('[') || x.punct('{'))
            {
                lines.extend(banned_cfg(&t[k + 2..close(t, k + 2).min(t.len())], game));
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
        if game {
            for e in &m.entries {
                if let [target, key] = e.key.as_slice()
                    && matches!(target.as_str(), "lib" | "example")
                    && matches!(key.as_str(), "crate-type" | "crate_type")
                    && e.val.strings().contains(&policy::GAME_BANNED_CRATE_TYPE)
                {
                    out.push(Finding::new(Rule::Build, &u.path, e.line));
                }
            }
        }
        if let Some(e) = m.get(&["features", policy::DEV_FEATURE])
            && !e.val.strings().contains(&policy::DEV_ENABLES)
        {
            out.push(Finding::new(Rule::Build, &u.path, e.line));
        }
    }
}
