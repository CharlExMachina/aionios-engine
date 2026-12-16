use super::crate_dir;
use super::syntax::{attrs, close};
use crate::files::{Kind, Tree};
use crate::lex::{T, Tok, rust};
use crate::{Finding, Rule, policy};

const MISSING_DOCS: &str = concat!("missing", "_docs");
const DEPR_ATTR: &str = concat!("depre", "cated");

fn banned(name: &str) -> bool {
    matches!(
        name,
        "dead_code" | "unused" | "warnings" | "path_statements"
    ) || name.starts_with("unused_")
        || name.starts_with("unreachable_")
}

fn silences(t: &[Tok]) -> bool {
    (0..t.len()).any(|k| {
        (t[k].ident("allow") || t[k].ident("expect"))
            && t.get(k + 1).is_some_and(|x| x.punct('('))
            && {
                let end = close(t, k + 1);
                let group = &t[k + 2..end.min(t.len())];
                group.iter().enumerate().any(|(n, x)| {
                    x.kind == T::Ident
                        && banned(&x.text)
                        && !(n > 0 && group[n - 1].punct(':'))
                        && !group.get(n + 1).is_some_and(|y| y.punct(':'))
                })
            }
    })
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    for u in tree.rust() {
        let t = &u.lexed.tokens;
        for a in attrs(t) {
            let head = a.head(t);
            if head == Some("ignore") || head == Some(DEPR_ATTR) || silences(a.body(t)) {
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
            let (name, level) = match k.as_slice() {
                ["lints", _, name] | ["workspace", "lints", _, name] => (*name, e.val.str()),
                ["lints", _, name, "level"] | ["workspace", "lints", _, name, "level"] => {
                    (*name, e.val.str())
                }
                _ => continue,
            };
            if banned(name) && matches!(level, Some("allow" | "expect" | "warn")) {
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
