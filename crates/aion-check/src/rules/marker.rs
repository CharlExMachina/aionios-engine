use crate::files::{Kind, Tree};
use crate::words::bounded;
use crate::{Finding, Rule};

const MARKERS: &[[&str; 2]] = &[
    ["TO", "DO"],
    ["FIX", "ME"],
    ["X", "XX"],
    ["HA", "CK"],
    ["T", "BD"],
];
const MACROS: &[&str] = &["todo", "unimplemented"];

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    for u in &tree.units {
        if u.kind == Kind::Data || u.pinned {
            continue;
        }
        for m in MARKERS {
            for line in bounded(&u.text, &m.concat()) {
                out.push(Finding::new(Rule::Marker, &u.path, line));
            }
        }
        if u.kind == Kind::Rust {
            let t = &u.lexed.tokens;
            for k in 0..t.len() {
                if MACROS.iter().any(|m| t[k].ident(m))
                    && t.get(k + 1).is_some_and(|x| x.punct('!'))
                {
                    out.push(Finding::new(Rule::Marker, &u.path, t[k].line));
                }
            }
        }
    }
}
