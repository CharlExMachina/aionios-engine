use crate::files::Tree;
use crate::{Finding, Rule, policy};

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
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
        out.extend(
            lines
                .into_iter()
                .map(|l| Finding::new(Rule::Comment, &u.path, l)),
        );
    }
}
