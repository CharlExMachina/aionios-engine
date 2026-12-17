use super::scope::Scope;
use super::syntax::skip_attrs;
use crate::files::{Tree, Unit};
use crate::lex::{Doc, T, Tok};
use crate::{Finding, Rule, policy};

fn public_unsafe_item(t: &[Tok], from: usize) -> bool {
    let mut k = skip_attrs(t, from);
    if !t.get(k).is_some_and(|x| x.ident("pub")) || t.get(k + 1).is_some_and(|x| x.punct('(')) {
        return false;
    }
    k += 1;
    while t
        .get(k)
        .is_some_and(|x| x.ident("const") || x.ident("async"))
    {
        k += 1;
    }
    if !t.get(k).is_some_and(|x| x.ident("unsafe")) {
        return false;
    }
    k += 1;
    if t.get(k).is_some_and(|x| x.ident("trait")) {
        return true;
    }
    if t.get(k).is_some_and(|x| x.ident("extern")) {
        k += 1;
        if t.get(k).is_some_and(|x| x.kind == T::Str) {
            k += 1;
        }
    }
    t.get(k).is_some_and(|x| x.ident("fn"))
}

fn safety_section(run: &[&Doc]) -> bool {
    let text = |d: &Doc| d.text.strip_prefix(' ').unwrap_or(&d.text).to_string();
    run.len() > 1
        && text(run[0]) == "# Safety"
        && run[1..]
            .iter()
            .all(|d| !d.text.trim_start().starts_with('#'))
        && run[1..].iter().any(|d| !d.text.trim().is_empty())
}

pub(crate) fn safety_docs(u: &Unit, scope: &Scope) -> Vec<u32> {
    if !scope.allowed(&u.path) {
        return Vec::new();
    }
    let docs = &u.lexed.docs;
    let mut out = Vec::new();
    let mut k = 0;
    while k < docs.len() {
        let mut e = k + 1;
        while e < docs.len() && docs[e].next == docs[k].next && docs[e].line == docs[e - 1].line + 1
        {
            e += 1;
        }
        let run: Vec<&Doc> = docs[k..e].iter().collect();
        if run.iter().all(|d| d.own_line)
            && safety_section(&run)
            && public_unsafe_item(&u.lexed.tokens, run[0].next)
        {
            out.extend(run.iter().map(|d| d.line));
        }
        k = e;
    }
    out
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    let scope = Scope::new(tree);
    for u in &tree.units {
        if !u.intact {
            out.push(Finding::new(Rule::Comment, &u.path, 0));
        }
        let mut lines = u.lexed.comments.clone();
        if u.name() == "Cargo.lock" && u.text.starts_with(policy::CARGO_HEADER) {
            for header in [1, 2] {
                if let Some(p) = lines.iter().position(|&l| l == header) {
                    lines.remove(p);
                }
            }
        }
        for line in safety_docs(u, &scope) {
            if let Some(p) = lines.iter().position(|&l| l == line) {
                lines.remove(p);
            }
        }
        out.extend(
            lines
                .into_iter()
                .map(|l| Finding::new(Rule::Comment, &u.path, l)),
        );
    }
}
