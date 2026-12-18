use super::crate_dir;
use super::syntax::{Meta, attrs, lists};
use crate::files::{Kind, Tree, Unit};
use crate::lex::{T, Tok, rust, shell};
use crate::{Finding, Rule, json, policy};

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

fn rerun_flag(x: &Tok) -> bool {
    x.kind == T::Ident
        && (policy::RERUN_FLAGS.contains(&x.text.as_str())
            || x.text.starts_with(policy::RERUN_FLAG_PREFIX))
}

fn rerun(x: &Tok) -> bool {
    rerun_flag(x) || (x.kind == T::Str && shell(&x.text).tokens.iter().any(rerun_flag))
}

fn test_js(u: &Unit) -> bool {
    u.kind == Kind::Js
        && (u.test
            || policy::TEST_RUNNER_CONFIGS
                .iter()
                .any(|c| u.name().starts_with(c)))
}

fn named(x: &Tok, list: &[&str], kinds: &[T]) -> bool {
    kinds.contains(&x.kind) && list.contains(&x.text.as_str())
}

fn opens(x: &Tok) -> bool {
    x.punct('(') || x.punct('[') || x.punct('{')
}

fn closes(x: &Tok) -> bool {
    x.punct(')') || x.punct(']') || x.punct('}')
}

fn span(t: &[Tok], from: usize) -> usize {
    let mut depth = 0;
    let mut k = from;
    while k < t.len() {
        if opens(&t[k]) {
            depth += 1;
        } else if closes(&t[k]) {
            if depth == 0 {
                return k;
            }
            depth -= 1;
        } else if depth == 0 && (t[k].punct(',') || t[k].punct(';')) {
            return k;
        }
        k += 1;
    }
    k
}

fn closer(t: &[Tok], open: usize) -> usize {
    let mut depth = 0;
    for (k, x) in t.iter().enumerate().skip(open + 1) {
        if opens(x) {
            depth += 1;
        } else if closes(x) {
            if depth == 0 {
                return k;
            }
            depth -= 1;
        }
    }
    t.len()
}

fn args(t: &[Tok], open: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut a = open + 1;
    loop {
        let e = span(t, a);
        if e > a {
            out.push((a, e));
        }
        if !t.get(e).is_some_and(|x| x.punct(',')) {
            return out;
        }
        a = e + 1;
    }
}

fn masks(t: &[Tok], k: usize) -> bool {
    let x = &t[k];
    let member = k > 0 && t[k - 1].punct('.');
    let keyed = t.get(k + 1).is_some_and(|n| n.punct(':'));
    let called = t.get(k + 1).is_some_and(|n| n.punct('('));
    let retry = named(x, policy::RETRY_PROPERTIES, &[T::Ident, T::Str])
        && ((keyed && !member) || (member && called));
    let skip = named(x, policy::SKIP_CALLS, &[T::Ident]) && member && called;
    retry || skip
}

fn skip_options(t: &[Tok], k: usize) -> Vec<u32> {
    if !named(&t[k], policy::TEST_CALLEES, &[T::Ident])
        || !t.get(k + 1).is_some_and(|x| x.punct('('))
    {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (a, b) in args(t, k + 1) {
        if !t[a].punct('{') || closer(t, a) + 1 != b {
            continue;
        }
        let mut depth = 0;
        for j in a + 1..b - 1 {
            let key = depth == 0
                && (j == a + 1 || t[j - 1].punct(','))
                && named(&t[j], policy::SKIP_OPTIONS, &[T::Ident, T::Str])
                && [':', ',', '}', '('].iter().any(|&c| t[j + 1].punct(c));
            if key {
                out.push(t[j].line);
            }
            if opens(&t[j]) {
                depth += 1;
            } else if closes(&t[j]) {
                depth -= 1;
            }
        }
    }
    out
}

fn masked(tree: &Tree, out: &mut Vec<Finding>) {
    for u in &tree.units {
        let t = &u.lexed.tokens;
        if test_js(u) {
            for k in 0..t.len() {
                if masks(t, k) {
                    out.push(Finding::new(Rule::Suppress, &u.path, t[k].line));
                }
                for line in skip_options(t, k) {
                    out.push(Finding::new(Rule::Suppress, &u.path, line));
                }
            }
        }
        if matches!(u.kind, Kind::Shell | Kind::Yaml) {
            for x in t.iter().filter(|x| rerun(x)) {
                out.push(Finding::new(Rule::Suppress, &u.path, x.line));
            }
        }
        if u.kind == Kind::Yaml && u.path.starts_with(policy::WORKFLOWS) {
            for x in t.iter().filter(|x| x.is(T::Key, policy::CONTINUE_ON_ERROR)) {
                out.push(Finding::new(Rule::Suppress, &u.path, x.line));
            }
        }
        if u.kind == Kind::Toml && u.name() == policy::NEXTEST_CONFIG {
            for (k, x) in t.iter().enumerate() {
                if named(x, &[policy::NEXTEST_RETRIES], &[T::Ident, T::Str])
                    && t.get(k + 1)
                        .is_some_and(|n| n.punct('=') || n.punct('.') || n.punct(']'))
                {
                    out.push(Finding::new(Rule::Suppress, &u.path, x.line));
                }
            }
        }
        if u.name() == "package.json"
            && let Ok(parsed) = json::parse(&u.bytes)
            && let Some(json::Value::Obj(scripts)) = parsed.value.get("scripts")
        {
            for (text, line) in scripts.iter().filter_map(|(_, v)| v.str()) {
                if shell(text).tokens.iter().any(rerun) {
                    out.push(Finding::new(Rule::Suppress, &u.path, line));
                }
            }
        }
    }
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    masked(tree, out);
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
