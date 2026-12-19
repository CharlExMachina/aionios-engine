mod files;
mod json;
mod lex;
mod manifest;
mod policy;
mod rules;
mod sha256;
mod wasm;
mod words;

use lex::Origin;
use std::fmt;
use std::path::{Component, Path, PathBuf};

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
    Marker,
    Gravestone,
    Dependency,
    Duplicate,
    Math,
    Build,
    Wait,
}

impl Rule {
    pub const ALL: [Rule; 12] = [
        Rule::Classify,
        Rule::Comment,
        Rule::Unsafe,
        Rule::Reach,
        Rule::Suppress,
        Rule::Marker,
        Rule::Gravestone,
        Rule::Dependency,
        Rule::Duplicate,
        Rule::Math,
        Rule::Build,
        Rule::Wait,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Rule::Classify => "C1",
            Rule::Comment => "C2",
            Rule::Unsafe => "C3",
            Rule::Reach => "C4",
            Rule::Suppress => "C5",
            Rule::Marker => "C7",
            Rule::Gravestone => "C8",
            Rule::Dependency => "C9",
            Rule::Duplicate => "C10",
            Rule::Math => "C11",
            Rule::Build => "C12",
            Rule::Wait => "C13",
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
    Wasm {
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
            Error::Wasm { path } => write!(f, "{} is not a Wasm module", path.display()),
        }
    }
}

impl std::error::Error for Error {}

pub fn scan(root: &Path, repo: Repo) -> Result<Vec<Finding>, Error> {
    let tree = files::Tree::load(root, repo, Origin::Source)?;
    let mut out = tree.found.clone();
    rules::run(&tree, &mut out);
    out.sort();
    Ok(out)
}

pub fn scan_built(dir: &Path) -> Result<Vec<Finding>, Error> {
    let mut tree = files::Tree::load(dir, Repo::Engine, Origin::Built)?;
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
    let tree = files::Tree::load(root, repo, Origin::Source)?;
    let mut out = rules::reach::dynamic(&tree, coverage)?;
    out.sort();
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    Dev,
    Production,
    Review,
}

fn holds(bytes: &[u8], text: &[u8]) -> bool {
    bytes
        .iter()
        .enumerate()
        .filter(|(_, b)| **b == text[0])
        .any(|(at, _)| bytes[at..].starts_with(text))
}

#[derive(Clone, Copy)]
enum Mark {
    Dev,
    Offscreen,
    Player,
}

fn name(dir: Option<&Path>) -> Option<&str> {
    dir?.file_name()?.to_str()
}

fn resolved(artifact: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in std::path::absolute(artifact)
        .unwrap_or_else(|_| artifact.to_path_buf())
        .components()
    {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

fn bundled(path: &Path) -> bool {
    let mut dirs = path.ancestors().skip(1);
    policy::PLAYER_DIRS
        .iter()
        .all(|dir| name(dirs.next()) == Some(*dir))
        && name(dirs.next()).is_some_and(|app| {
            app.len() > policy::PLAYER_BUNDLE.len() && app.ends_with(policy::PLAYER_BUNDLE)
        })
}

fn named_in_place(path: &Path) -> Option<PathBuf> {
    Some(path.parent()?.canonicalize().ok()?.join(path.file_name()?))
}

fn bundle(artifact: &Path, bytes: &[u8]) -> Option<PathBuf> {
    if !policy::MACH_O_MAGICS
        .iter()
        .any(|magic| bytes.starts_with(magic))
    {
        return None;
    }
    [
        Some(resolved(artifact)),
        named_in_place(artifact),
        artifact.canonicalize().ok(),
    ]
    .into_iter()
    .flatten()
    .find(|path| bundled(path))
    .and_then(|path| path.ancestors().nth(3).map(Path::to_path_buf))
}

fn word(bytes: &[u8], at: usize, wide: bool) -> Option<usize> {
    let len = if wide { 8 } else { 4 };
    let raw = bytes.get(at..at.checked_add(len)?)?;
    usize::try_from(raw.iter().fold(0u64, |n, b| (n << 8) | u64::from(*b))).ok()
}

fn slices(bytes: &[u8]) -> Option<Vec<&[u8]>> {
    let wide = match bytes.get(..4)? {
        magic if magic == policy::FAT_32 => false,
        magic if magic == policy::FAT_64 => true,
        _ => return Some(vec![bytes]),
    };
    let entry = if wide { 32 } else { 20 };
    let count = word(bytes, 4, false)?;
    let all = (0..count)
        .map(|n| {
            let at = 8 + n * entry;
            let offset = word(bytes, at + 8, wide)?;
            let size = word(bytes, at + if wide { 16 } else { 12 }, wide)?;
            bytes.get(offset..offset.checked_add(size)?)
        })
        .collect::<Option<Vec<&[u8]>>>()?;
    (!all.is_empty()).then_some(all)
}

pub fn scan_build(artifact: &Path, build: Build) -> Result<Vec<Finding>, Error> {
    let bytes = std::fs::read(artifact).map_err(|error| Error::Io {
        path: artifact.to_path_buf(),
        error,
    })?;
    let bundle = bundle(artifact, &bytes);
    let dev = build == Build::Dev;
    let marks: Vec<(Mark, &str)> = [
        (policy::DEV_STRINGS, Mark::Dev),
        (policy::OFFSCREEN_STRINGS, Mark::Offscreen),
        (policy::PLAYER_STRINGS, Mark::Player),
    ]
    .into_iter()
    .flat_map(|(texts, mark)| texts.iter().map(move |text| (mark, *text)))
    .collect();
    let notes = marks.len() as u32 + 1;
    let mut found: Vec<u32> = marks
        .into_iter()
        .zip(1..)
        .filter(|((mark, text), _)| {
            let held = holds(&bytes, text.as_bytes());
            match mark {
                Mark::Dev => held != dev,
                Mark::Offscreen => held && !dev,
                Mark::Player => {
                    bundle.is_some()
                        && !slices(&bytes).is_some_and(|all| {
                            all.iter().all(|slice| holds(slice, text.as_bytes()))
                        })
                }
            }
        })
        .map(|(_, line)| line)
        .collect();
    if let Some(app) = &bundle
        && !dev
        && app.join(policy::PROJECT_NOTES).is_file() != (build == Build::Review)
    {
        found.push(notes);
    }
    Ok(found
        .into_iter()
        .map(|line| Finding {
            rule: Rule::Build,
            path: artifact.to_path_buf(),
            line,
        })
        .collect())
}

pub fn scan_wasm(module: &Path) -> Result<Vec<Finding>, Error> {
    let bytes = std::fs::read(module).map_err(|error| Error::Io {
        path: module.to_path_buf(),
        error,
    })?;
    let mut found: Vec<(String, u8)> = wasm::exports(&bytes)
        .ok_or_else(|| Error::Wasm {
            path: module.to_path_buf(),
        })?
        .into_iter()
        .map(|e| (e.name, e.kind))
        .collect();
    found.sort();
    let mut allowed: Vec<(String, u8)> = policy::WASM_EXPORTS
        .iter()
        .map(|(n, k)| (n.to_string(), *k))
        .collect();
    allowed.sort();
    Ok(if found == allowed {
        Vec::new()
    } else {
        vec![Finding {
            rule: Rule::Unsafe,
            path: module.to_path_buf(),
            line: 0,
        }]
    })
}
