use super::crate_dir;
use super::syntax::{attrs, close, same};
use crate::files::{Tree, Unit};
use crate::lex::{T, Tok, rust};
use crate::{Finding, Repo, Rule, policy};

fn exported_unsafe_macros(u: &Unit) -> Vec<u32> {
    let t = &u.lexed.tokens;
    let mut out = Vec::new();
    for a in attrs(t) {
        let body = a.body(t);
        if !(body.len() == 1 && body[0].ident("macro_export")) {
            continue;
        }
        let mut k = a.end + 1;
        while t.get(k).is_some_and(|x| x.punct('#')) {
            k = close(t, k + 1) + 1;
        }
        if !(t.get(k).is_some_and(|x| x.ident("macro_rules"))
            && t.get(k + 1).is_some_and(|x| x.punct('!')))
        {
            continue;
        }
        let open = k + 3;
        let end = close(t, open);
        if t[open.min(end)..end].iter().any(|x| x.ident("unsafe")) {
            out.push(t[k].line);
        }
    }
    out
}

fn unsafe_lint_attrs(u: &Unit, apple_cfg: &[Tok]) -> Vec<u32> {
    let t = &u.lexed.tokens;
    let all = attrs(t);
    let mut out = Vec::new();
    let mut allowed = 0;
    for (n, a) in all.iter().enumerate() {
        let body = a.body(t);
        let weakens = body.windows(3).any(|w| {
            (w[0].ident("allow") || w[0].ident("expect") || w[0].ident("warn"))
                && w[1].punct('(')
                && w[2].ident("unsafe_code")
        });
        if !weakens {
            continue;
        }
        let exact = u.path == policy::INPUT_LIB
            && !a.inner
            && same(body, &rust("allow(unsafe_code)").tokens)
            && n > 0
            && all[n - 1].end + 1 == a.at
            && same(all[n - 1].body(t), apple_cfg)
            && {
                let mut k = a.end + 1;
                if t.get(k).is_some_and(|x| x.ident("pub")) {
                    k += 1;
                }
                t.get(k).is_some_and(|x| x.ident("mod"))
                    && t.get(k + 1).is_some_and(|x| x.ident("apple"))
            };
        if exact && allowed == 0 {
            allowed += 1;
        } else {
            out.push(t[a.at].line);
        }
    }
    out
}

fn third_party(u: &Unit) -> Vec<u32> {
    let t = &u.lexed.tokens;
    let mut out = Vec::new();
    for k in 0..t.len() {
        if t[k].kind == T::Ident
            && policy::UNSAFE_MACROS.contains(&t[k].text.as_str())
            && t.get(k + 1).is_some_and(|x| x.punct('!'))
        {
            out.push(t[k].line);
        }
    }
    for a in attrs(t) {
        let body = a.body(t);
        let path_end = body
            .iter()
            .position(|x| !(x.kind == T::Ident || x.punct(':')))
            .unwrap_or(body.len());
        if body[..path_end]
            .iter()
            .any(|x| x.kind == T::Ident && policy::UNSAFE_ATTRS.contains(&x.text.as_str()))
        {
            out.push(t[a.at].line);
        }
        if a.head(t) == Some("derive") {
            for x in body {
                if x.kind == T::Ident && policy::UNSAFE_DERIVES.contains(&x.text.as_str()) {
                    out.push(x.line);
                }
            }
        }
    }
    out
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    let apple_cfg = rust(policy::INPUT_APPLE_CFG).tokens;
    let mut wasm_macros = Vec::new();
    for u in tree.rust() {
        let allowed = policy::unsafe_allowed(tree.repo, &u.path);
        if allowed {
            let lines = exported_unsafe_macros(u);
            if u.path.starts_with(policy::WASM_CRATE) {
                wasm_macros.extend(lines.into_iter().map(|l| (u.path.clone(), l)));
            } else {
                for l in lines {
                    out.push(Finding::new(Rule::Unsafe, &u.path, l));
                }
            }
        } else {
            for x in &u.lexed.tokens {
                if x.ident("unsafe") {
                    out.push(Finding::new(Rule::Unsafe, &u.path, x.line));
                }
            }
            for l in third_party(u) {
                out.push(Finding::new(Rule::Unsafe, &u.path, l));
            }
        }
        for l in unsafe_lint_attrs(u, &apple_cfg) {
            out.push(Finding::new(Rule::Unsafe, &u.path, l));
        }
    }
    if wasm_macros.len() > 1 {
        for (path, l) in wasm_macros {
            out.push(Finding::new(Rule::Unsafe, &path, l));
        }
    }
    for (u, m) in tree.manifests() {
        let dir = crate_dir(u.dir());
        let input = tree.repo == Repo::Engine && dir == policy::INPUT_CRATE;
        if m.has_table("workspace")
            && !m.is(&["workspace", "lints", "rust", "unsafe_code"], "forbid")
        {
            out.push(Finding::new(Rule::Unsafe, &u.path, 0));
        }
        if m.has_table("package") {
            let ok = if input {
                m.is(&["lints", "rust", "unsafe_code"], "deny")
            } else if policy::own_lints(tree.repo, &dir) {
                true
            } else {
                m.is(&["lints", "workspace"], "true")
            };
            if !ok {
                out.push(Finding::new(Rule::Unsafe, &u.path, 0));
            }
        }
        for e in &m.entries {
            let k: Vec<&str> = e.key.iter().map(String::as_str).collect();
            let level = match k.as_slice() {
                ["lints", "rust", "unsafe_code"]
                | ["workspace", "lints", "rust", "unsafe_code"] => e.val.str(),
                ["lints", "rust", "unsafe_code", "level"]
                | ["workspace", "lints", "rust", "unsafe_code", "level"] => e.val.str(),
                _ => continue,
            };
            let fine = level == Some("forbid") || (input && level == Some("deny"));
            if !fine {
                out.push(Finding::new(Rule::Unsafe, &u.path, e.line));
            }
        }
        if !policy::unsafe_allowed(tree.repo, &dir) {
            for d in m.deps() {
                if d.package == "aion-vk-sys" && !d.workspace {
                    out.push(Finding::new(Rule::Unsafe, &u.path, d.line));
                }
            }
        }
    }
}
