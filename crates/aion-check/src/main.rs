use aion_check::{Finding, Repo, Rule, reach, scan, scan_built, unused_exemptions};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn repo(word: &str) -> Option<Repo> {
    match word {
        "engine" => Some(Repo::Engine),
        "game" => Some(Repo::Game),
        _ => None,
    }
}

fn report(findings: &[Finding], repo: Repo) -> ExitCode {
    for f in findings {
        println!("{f}");
    }
    for rule in Rule::ALL {
        let n = findings.iter().filter(|f| f.rule == rule).count();
        println!("{}\t{n}", rule.id());
    }
    for e in unused_exemptions(repo) {
        println!(
            "{}\texempt\t{}\tuntil {}",
            Rule::Unused.id(),
            e.prefix,
            e.until
        );
    }
    if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match words.as_slice() {
        ["reach", root, kind, coverage @ ..] if !coverage.is_empty() => repo(kind).map(|r| {
            let files: Vec<PathBuf> = coverage.iter().map(PathBuf::from).collect();
            (reach(Path::new(root), r, &files), r)
        }),
        [root, kind] => repo(kind).map(|r| (scan(Path::new(root), r), r)),
        [root, kind, built] => repo(kind).map(|r| {
            let found = scan(Path::new(root), r).and_then(|mut all| {
                all.extend(scan_built(Path::new(built))?);
                Ok(all)
            });
            (found, r)
        }),
        _ => None,
    };
    match result {
        Some((Ok(findings), r)) => report(&findings, r),
        Some((Err(e), _)) => {
            eprintln!("aion-check: {e}");
            ExitCode::from(2)
        }
        None => {
            eprintln!(
                "usage: aion-check <root> <engine|game> [built-dir]\n       aion-check reach <root> <engine|game> <llvm-cov.json>..."
            );
            ExitCode::from(2)
        }
    }
}
