use aion_check::{Repo, scan};
use std::path::{Path, PathBuf};
use std::process::Command;

const PENDING: &str = "crates/aion-check/tests/pending.tsv";

#[derive(Clone, Debug, PartialEq)]
struct Row {
    rule: String,
    prefix: String,
    count: usize,
}

struct Hit {
    rule: String,
    path: String,
    line: u32,
}

fn rows(text: &str) -> Vec<Row> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            assert_eq!(
                f.len(),
                3,
                "pending row needs rule, path prefix and count: {l}"
            );
            Row {
                rule: f[0].to_string(),
                prefix: f[1].to_string(),
                count: f[2].parse().expect("pending count"),
            }
        })
        .collect()
}

fn verdict(hits: &[Hit], current: &[Row], added: Option<&[Row]>) -> Vec<String> {
    let mut errors = Vec::new();
    let mut counts = vec![0; current.len()];
    for h in hits {
        let row = current
            .iter()
            .enumerate()
            .filter(|(_, r)| r.rule == h.rule && h.path.starts_with(&r.prefix))
            .max_by_key(|(_, r)| r.prefix.len());
        match row {
            Some((k, _)) => counts[k] += 1,
            None => errors.push(format!(
                "{}\t{}\t{}: not in pending.tsv",
                h.rule, h.path, h.line
            )),
        }
    }
    for (r, &actual) in current.iter().zip(&counts) {
        if actual < r.count {
            errors.push(format!(
                "{}\t{}: lower this row to {actual}",
                r.rule, r.prefix
            ));
        } else if actual > r.count {
            errors.push(format!(
                "{}\t{}: {actual} found, row allows {}",
                r.rule, r.prefix, r.count
            ));
        }
    }
    if let Some(added) = added {
        for r in current {
            let first = added
                .iter()
                .find(|a| a.rule == r.rule && a.prefix == r.prefix);
            match first {
                Some(a) if a.count >= r.count => {}
                Some(a) => errors.push(format!(
                    "{}\t{}: raised from {} after the check landed",
                    r.rule, r.prefix, a.count
                )),
                None => errors.push(format!(
                    "{}\t{}: added after the check landed",
                    r.rule, r.prefix
                )),
            }
        }
    }
    errors
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("git output")
}

fn added_rows(root: &Path) -> Option<Vec<Row>> {
    let log = git(
        root,
        &["log", "--diff-filter=A", "--format=%H", "--", PENDING],
    );
    let commit = log.lines().next()?;
    Some(rows(&git(root, &["show", &format!("{commit}:{PENDING}")])))
}

#[test]
fn engine_tree_matches_pending() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let hits: Vec<Hit> = scan(&root, Repo::Engine)
        .unwrap()
        .into_iter()
        .map(|f| Hit {
            rule: f.rule.id().to_string(),
            path: f.path.to_string_lossy().into_owned(),
            line: f.line,
        })
        .collect();
    let current = rows(&std::fs::read_to_string(root.join(PENDING)).unwrap());
    let added = if root.join(".git").exists() {
        added_rows(&root)
    } else {
        None
    };
    let errors = verdict(&hits, &current, added.as_deref());
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

fn row(rule: &str, prefix: &str, count: usize) -> Row {
    Row {
        rule: rule.to_string(),
        prefix: prefix.to_string(),
        count,
    }
}

fn hits(n: u32) -> Vec<Hit> {
    (1..=n)
        .map(|line| Hit {
            rule: "C2".to_string(),
            path: "crates/a/src/lib.rs".to_string(),
            line,
        })
        .collect()
}

#[test]
fn raised_row_fails() {
    let current = [row("C2", "crates/a/", 3)];
    let added = [row("C2", "crates/a/", 2)];
    assert_eq!(
        verdict(&hits(3), &current, Some(&added)),
        ["C2\tcrates/a/: raised from 2 after the check landed"]
    );
}

#[test]
fn added_row_fails() {
    let current = [row("C2", "crates/a/", 2), row("C7", "crates/a/", 0)];
    let added = [row("C2", "crates/a/", 2)];
    assert_eq!(
        verdict(&hits(2), &current, Some(&added)),
        ["C7\tcrates/a/: added after the check landed"]
    );
}

#[test]
fn row_above_tree_fails() {
    let current = [row("C2", "crates/a/", 3)];
    assert_eq!(
        verdict(&hits(2), &current, Some(&current)),
        ["C2\tcrates/a/: lower this row to 2"]
    );
}

#[test]
fn finding_outside_rows_fails() {
    let current = [row("C2", "crates/b/", 0)];
    assert_eq!(
        verdict(&hits(1), &current, None),
        ["C2\tcrates/a/src/lib.rs\t1: not in pending.tsv"]
    );
}

#[test]
fn row_lowered_with_tree_passes() {
    let current = [row("C2", "crates/a/", 2)];
    let added = [row("C2", "crates/a/", 3)];
    assert!(verdict(&hits(2), &current, Some(&added)).is_empty());
}
