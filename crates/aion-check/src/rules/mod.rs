mod comment;
mod deps;
mod dupes;
mod grave;
mod marker;
pub(crate) mod reach;
mod suppress;
mod syntax;
mod unsafety;
mod unused;

use crate::Finding;
use crate::files::Tree;

pub(crate) fn run(tree: &Tree, out: &mut Vec<Finding>) {
    comment::check(tree, out);
    unsafety::check(tree, out);
    reach::check(tree, out);
    suppress::check(tree, out);
    unused::check(tree, out);
    marker::check(tree, out);
    grave::check(tree, out);
    deps::check(tree, out);
    dupes::check(tree, out);
}

pub(crate) fn crate_dir(dir: &str) -> String {
    if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    }
}
