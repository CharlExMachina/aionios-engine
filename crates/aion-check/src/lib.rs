mod files;
mod json;
mod lex;
mod manifest;
mod policy;
mod rules;
mod sha256;
mod words;

use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repo {
    Engine,
    Game,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    Classify,
    Comment,
    Unsafe,
    Reach,
    Suppress,
    Unused,
    Marker,
    Gravestone,
    Dependency,
    Duplicate,
}

impl Rule {
    pub const ALL: [Rule; 10] = [
        Rule::Classify,
        Rule::Comment,
        Rule::Unsafe,
        Rule::Reach,
        Rule::Suppress,
        Rule::Unused,
        Rule::Marker,
        Rule::Gravestone,
        Rule::Dependency,
        Rule::Duplicate,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Rule::Classify => "C1",
            Rule::Comment => "C2",
            Rule::Unsafe => "C3",
            Rule::Reach => "C4",
            Rule::Suppress => "C5",
            Rule::Unused => "C6",
            Rule::Marker => "C7",
            Rule::Gravestone => "C8",
            Rule::Dependency => "C9",
            Rule::Duplicate => "C10",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Finding {
    pub rule: Rule,
    pub path: PathBuf,
    pub line: u32,
}

impl Finding {
    pub(crate) fn new(rule: Rule, path: &str, line: u32) -> Finding {
        Finding {
            rule,
            path: PathBuf::from(path),
            line,
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}\t{}\t{}",
            self.rule.id(),
            self.path.display(),
            self.line
        )
    }
}

#[derive(Debug)]
pub enum Error {
    Io {
        path: PathBuf,
        error: std::io::Error,
    },
    Git {
        root: PathBuf,
        detail: String,
    },
    Encoding {
        path: PathBuf,
    },
    Lex {
        path: PathBuf,
        line: u32,
    },
    Coverage {
        path: PathBuf,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, error } => write!(f, "cannot read {}: {error}", path.display()),
            Error::Git { root, detail } => {
                write!(f, "git ls-files failed in {}: {detail}", root.display())
            }
            Error::Encoding { path } => write!(f, "{} is not UTF-8 text", path.display()),
            Error::Lex { path, line } => write!(f, "cannot lex {}:{line}", path.display()),
            Error::Coverage { path } => {
                write!(f, "{} is not llvm-cov JSON export", path.display())
            }
        }
    }
}

impl std::error::Error for Error {}

pub struct Exemption {
    pub prefix: &'static str,
    pub until: &'static str,
}

pub fn unused_exemptions(repo: Repo) -> Vec<Exemption> {
    policy::in_flight_list(repo)
        .iter()
        .map(|f| Exemption {
            prefix: f.prefix,
            until: f.until,
        })
        .collect()
}

pub fn scan(root: &Path, repo: Repo) -> Result<Vec<Finding>, Error> {
    let tree = files::Tree::load(root, repo)?;
    let mut out = tree.found.clone();
    rules::run(&tree, &mut out);
    out.sort();
    Ok(out)
}

pub fn scan_built(dir: &Path) -> Result<Vec<Finding>, Error> {
    let mut tree = files::Tree::load(dir, Repo::Game)?;
    tree.units.retain(|u| u.path.ends_with(".html"));
    let mut out: Vec<Finding> = tree
        .units
        .iter()
        .flat_map(|u| {
            u.lexed
                .comments
                .iter()
                .map(|&line| Finding::new(Rule::Comment, &u.path, line))
        })
        .collect();
    out.sort();
    Ok(out)
}

pub fn reach(root: &Path, repo: Repo, coverage: &[PathBuf]) -> Result<Vec<Finding>, Error> {
    let tree = files::Tree::load(root, repo)?;
    let mut out = rules::reach::dynamic(&tree, coverage)?;
    out.sort();
    Ok(out)
}
