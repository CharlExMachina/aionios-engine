use super::resolved_deps;
use crate::files::Tree;
use crate::lex::{T, Tok};
use crate::{Finding, Rule, policy};

fn transcendental(x: &Tok) -> bool {
    x.kind == T::Ident && policy::TRANSCENDENTALS.contains(&x.text.as_str())
}

fn float(x: &Tok) -> bool {
    x.ident("f32") || x.ident("f64")
}

fn std_call(t: &[Tok], k: usize) -> bool {
    if !transcendental(&t[k]) || k == 0 {
        return false;
    }
    if t[k - 1].punct('.') {
        return t.get(k + 1).is_some_and(|x| x.punct('('));
    }
    if k < 3 || !t[k - 1].punct(':') || !t[k - 2].punct(':') {
        return false;
    }
    float(&t[k - 3]) || (t[k - 3].punct('>') && k >= 4 && float(&t[k - 4]))
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    for u in tree.rust() {
        let t = &u.lexed.tokens;
        for k in 0..t.len() {
            if std_call(t, k) {
                out.push(Finding::new(Rule::Math, &u.path, t[k].line));
            }
        }
    }
    for (u, d) in resolved_deps(tree) {
        if !d.workspace
            && d.package == policy::GLAM
            && !d.features.iter().any(|f| f == policy::GLAM_LIBM)
        {
            out.push(Finding::new(Rule::Math, &u.path, d.line));
        }
    }
}
