use super::crate_dir;
use super::syntax::{Meta, attrs, lists};
use crate::files::{Kind, Tree};
use crate::lex::{T, Tok, rust};
use crate::{Finding, Rule, policy};

const MISSING_DOCS: &str = concat!("missing", "_docs");
const DEPR_ATTR: &str = concat!("depre", "cated");

fn reduces(m: &Meta<'_>) -> bool {
    policy::REDUCED_LEVELS.contains(&m.path.as_str())
        && m.list.iter().flatten().any(|lint| {
            let (tool, name) = policy::lint_path(&lint.path);
            policy::denied_lint(tool, name)
        })
}

fn silences(t: &[Tok]) -> bool {
    lists(t).any(|m| reduces(&m))
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    for u in tree.rust() {
        let t = &u.lexed.tokens;
        for a in attrs(t) {
            let marked = a
                .applied(t)
                .iter()
                .any(|m| m.path == "ignore" || m.path == DEPR_ATTR);
            if marked || silences(a.body(t)) {
                out.push(Finding::new(Rule::Suppress, &u.path, t[a.at].line));
            }
        }
        for x in t {
            if x.ident(MISSING_DOCS) {
                out.push(Finding::new(Rule::Suppress, &u.path, x.line));
            }
            if x.kind == T::Str
                && (x.text.contains(MISSING_DOCS) || silences(&rust(&x.text).tokens))
            {
                out.push(Finding::new(Rule::Suppress, &u.path, x.line));
            }
        }
    }
    for u in tree.units.iter().filter(|u| u.kind == Kind::Toml) {
        for x in &u.lexed.tokens {
            if (x.kind == T::Ident || x.kind == T::Str) && x.text == MISSING_DOCS {
                out.push(Finding::new(Rule::Suppress, &u.path, x.line));
            }
        }
    }
    for (u, m) in tree.manifests() {
        for e in &m.entries {
            let k: Vec<&str> = e.key.iter().map(String::as_str).collect();
            let (tool, name) = match k.as_slice() {
                ["lints", tool, name]
                | ["workspace", "lints", tool, name]
                | ["lints", tool, name, "level"]
                | ["workspace", "lints", tool, name, "level"] => (*tool, *name),
                _ => continue,
            };
            let tool = if tool == "rust" { "rustc" } else { tool };
            let reduced = e
                .val
                .str()
                .is_some_and(|l| policy::REDUCED_LEVELS.contains(&l));
            if reduced && policy::denied_lint(tool, name) {
                out.push(Finding::new(Rule::Suppress, &u.path, e.line));
            }
        }
        let dir = crate_dir(u.dir());
        let prefix: &[&str] = if m.has_table("workspace") {
            &["workspace", "lints", "rust"]
        } else if m.has_table("package")
            && (policy::own_lints(tree.repo, &dir)
                || (m.has_table("lints") && !m.is(&["lints", "workspace"], "true")))
        {
            &["lints", "rust"]
        } else {
            continue;
        };
        for lint in ["unused", "dead_code"] {
            let mut key = prefix.to_vec();
            key.push(lint);
            if m.get(&key).is_none() && !m.is(&[&key[..], &["level"]].concat(), "deny") {
                out.push(Finding::new(Rule::Suppress, &u.path, 0));
            }
        }
    }
}
