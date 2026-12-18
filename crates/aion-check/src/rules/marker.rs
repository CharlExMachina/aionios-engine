use crate::files::{Kind, Tree};
use crate::lex::T;
use crate::words::{camel, runs};
use crate::{Finding, Rule};
use std::collections::BTreeSet;

const MARKERS: &[[&str; 2]] = &[
    ["to", "do"],
    ["fix", "me"],
    ["x", "xx"],
    ["ha", "ck"],
    ["t", "bd"],
];
const MACROS: &[&str] = &[concat!("to", "do"), "unimplemented"];

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    let markers: Vec<String> = MARKERS.iter().map(|m| m.concat()).collect();
    for u in &tree.units {
        if u.kind == Kind::Data || u.pinned {
            continue;
        }
        let mut lines = BTreeSet::new();
        for (run, line) in runs(&u.text) {
            if markers.contains(&run.to_lowercase()) {
                lines.insert(line);
            }
        }
        for x in u
            .lexed
            .tokens
            .iter()
            .filter(|x| matches!(x.kind, T::Ident | T::Key))
        {
            if camel(x.text.trim_start_matches('-'))
                .iter()
                .any(|p| markers.contains(p))
            {
                lines.insert(x.line);
            }
        }
        if u.kind == Kind::Rust {
            let t = &u.lexed.tokens;
            for k in 0..t.len() {
                if MACROS.iter().any(|m| t[k].ident(m))
                    && t.get(k + 1).is_some_and(|x| x.punct('!'))
                {
                    lines.insert(t[k].line);
                }
            }
        }
        out.extend(
            lines
                .into_iter()
                .map(|l| Finding::new(Rule::Marker, &u.path, l)),
        );
    }
}
