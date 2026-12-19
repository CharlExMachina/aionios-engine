use super::scope::Scope;
use super::syntax::{attrs, close, lists, same, skip_attrs};
use super::{crate_dir, resolved_deps};
use crate::files::{Tree, Unit};
use crate::lex::{T, Tok, rust};
use crate::{Finding, Repo, Rule, policy};

struct Exported {
    name: String,
    line: u32,
    approved: bool,
}

fn exported_unsafe_macros(u: &Unit) -> Vec<Exported> {
    let t = &u.lexed.tokens;
    let mut out = Vec::new();
    for a in attrs(t) {
        if a.inner || !a.meta(t).is_word("macro_export") {
            continue;
        }
        let k = skip_attrs(t, a.end + 1);
        let alone = k == a.end + 1 && (a.at == 0 || !t[a.at - 1].punct(']'));
        if !(t.get(k).is_some_and(|x| x.ident("macro_rules"))
            && t.get(k + 1).is_some_and(|x| x.punct('!')))
        {
            continue;
        }
        let open = k + 3;
        let end = close(t, open);
        let body = &t[open.min(end)..end];
        let unsafe_at: Vec<usize> = (0..body.len())
            .filter(|&n| body[n].ident("unsafe"))
            .collect();
        if unsafe_at.is_empty() {
            continue;
        }
        let approved_body = unsafe_at.iter().all(|&n| {
            n >= 2
                && body[n - 2].punct('#')
                && body[n - 1].punct('[')
                && body.get(n + 1).is_some_and(|x| x.punct('('))
                && body.get(n + 2).is_some_and(|x| x.ident("no_mangle"))
                && body.get(n + 3).is_some_and(|x| x.punct(')'))
                && body.get(n + 4).is_some_and(|x| x.punct(']'))
        });
        out.push(Exported {
            name: t.get(k + 2).map_or(String::new(), |x| x.text.clone()),
            line: t[k].line,
            approved: approved_body && alone,
        });
    }
    out
}

fn unsafe_lint_attrs(u: &Unit, apple_cfg: &[Tok]) -> Vec<u32> {
    let t = &u.lexed.tokens;
    let all = attrs(t);
    let mut out = Vec::new();
    let mut allowed = 0;
    for (n, a) in all.iter().enumerate() {
        let weakens = lists(a.body(t)).any(|m| {
            policy::REDUCED_LEVELS.contains(&m.path.as_str()) && m.names().contains(&"unsafe_code")
        });
        if !weakens {
            continue;
        }
        let exact = u.path == policy::INPUT_LIB
            && !a.inner
            && same(a.body(t), &rust("allow(unsafe_code)").tokens)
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
                    && t.get(k + 2).is_some_and(|x| x.punct(';'))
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
        for m in a.applied(t) {
            let last = m.path.rsplit("::").next().unwrap_or("");
            if policy::UNSAFE_ATTRS.contains(&last) {
                out.push(t[a.at].line);
            }
            if m.path == "derive" {
                for d in m.list.iter().flatten() {
                    let name = d.path.rsplit("::").next().unwrap_or("");
                    if policy::UNSAFE_DERIVES.contains(&name) {
                        out.push(d.line());
                    }
                }
            }
        }
    }
    out
}

fn wasm_boundary(tree: &Tree, found: Vec<(String, Exported)>, out: &mut Vec<Finding>) {
    if tree.repo != Repo::Engine {
        return;
    }
    let approved = |(path, e): &(String, Exported)| {
        path == policy::WASM_LIB && e.name == policy::WASM_MACRO && e.approved
    };
    if found.len() == 1 && approved(&found[0]) {
        return;
    }
    if found.is_empty() {
        out.push(Finding::new(Rule::Unsafe, policy::WASM_LIB, 0));
    }
    for (path, e) in found {
        out.push(Finding::new(Rule::Unsafe, &path, e.line));
    }
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    let scope = Scope::new(tree);
    let apple_cfg = rust(policy::INPUT_APPLE_CFG).tokens;
    let mut wasm_macros = Vec::new();
    for u in tree.rust() {
        if scope.allowed(&u.path) {
            for e in exported_unsafe_macros(u) {
                if u.path.starts_with(policy::WASM_CRATE) {
                    wasm_macros.push((u.path.clone(), e));
                } else {
                    out.push(Finding::new(Rule::Unsafe, &u.path, e.line));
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
    wasm_boundary(tree, wasm_macros, out);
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
                | ["workspace", "lints", "rust", "unsafe_code"]
                | ["lints", "rust", "unsafe_code", "level"]
                | ["workspace", "lints", "rust", "unsafe_code", "level"] => e.val.str(),
                _ => continue,
            };
            let fine = level == Some("forbid") || (input && level == Some("deny"));
            if !fine {
                out.push(Finding::new(Rule::Unsafe, &u.path, e.line));
            }
        }
    }
    let vulkan = tree.repo == Repo::Engine
        && tree.manifests().any(|(u, m)| {
            u.path == policy::VULKAN_MANIFEST && m.is(&["package", "name"], "aion-vulkan")
        });
    for (u, d) in resolved_deps(tree) {
        if d.package == policy::VK_SYS
            && !(vulkan
                && u.path == policy::VULKAN_MANIFEST
                && d.name == policy::VK_SYS
                && d.path.is_some_and(|(path, _)| path == "../aion-vk-sys")
                && d.git.is_none()
                && !d.workspace
                && !d.inherit)
        {
            out.push(Finding::new(Rule::Unsafe, &u.path, d.line));
        }
    }
}
