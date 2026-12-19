use crate::lex::{self, Lexed, Origin};
use crate::{Error, Finding, Repo, Rule, policy, sha256};
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Rust,
    Js,
    Wgsl,
    C,
    Shell,
    Toml,
    Yaml,
    Json,
    Markup,
    Css,
    Dockerfile,
    GitFile,
    Markdown,
    Text,
    Data,
}

pub(crate) struct Unit {
    pub(crate) path: String,
    pub(crate) kind: Kind,
    pub(crate) bytes: Vec<u8>,
    pub(crate) text: String,
    pub(crate) lexed: Lexed,
    pub(crate) test: bool,
    pub(crate) pinned: bool,
    pub(crate) intact: bool,
}

impl Unit {
    pub(crate) fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    pub(crate) fn dir(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |(d, _)| d)
    }

    pub(crate) fn lockfile(&self) -> bool {
        matches!(self.name(), "Cargo.lock" | "package-lock.json")
    }

    pub(crate) fn manifest(&self) -> bool {
        self.name() == "Cargo.toml"
    }
}

pub(crate) struct Tree {
    pub(crate) repo: Repo,
    pub(crate) origin: Origin,
    pub(crate) units: Vec<Unit>,
    pub(crate) found: Vec<Finding>,
    pub(crate) entries: BTreeSet<String>,
}

fn kind_of(ext: &str) -> Option<Kind> {
    Some(match ext {
        "rs" => Kind::Rust,
        "js" | "mjs" => Kind::Js,
        "wgsl" => Kind::Wgsl,
        "c" | "metal" | "vert" | "frag" => Kind::C,
        "sh" => Kind::Shell,
        "toml" => Kind::Toml,
        "yml" | "yaml" => Kind::Yaml,
        "json" => Kind::Json,
        "html" | "xml" | "svg" => Kind::Markup,
        "css" => Kind::Css,
        "md" => Kind::Markdown,
        "txt" => Kind::Text,
        "bin" | "webp" | "png" | "csv" | "glb" | "ttf" | "motion" | "f64" => Kind::Data,
        _ => return None,
    })
}

fn classify(repo: Repo, path: &str) -> Option<Kind> {
    let name = path.rsplit('/').next().unwrap_or(path);
    if repo == Repo::Game && policy::GAME_BANNED_FILES.contains(&name) {
        return None;
    }
    match name {
        "Cargo.lock" => return Some(Kind::Toml),
        ".gitignore" | ".gitattributes" => return Some(Kind::GitFile),
        "Dockerfile" => return Some(Kind::Dockerfile),
        _ => {}
    }
    if name.ends_with(".Dockerfile") {
        return Some(Kind::Dockerfile);
    }
    let (stem, ext) = name.rsplit_once('.')?;
    let allowed = |ext: &str| repo != Repo::Game || !policy::GAME_BANNED_EXTENSIONS.contains(&ext);
    if stem.is_empty() || !allowed(ext) {
        return None;
    }
    if ext == "txt"
        && let Some(inner) = stem
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
        && let Some(k) = kind_of(&inner)
        && k != Kind::Data
        && k != Kind::Text
    {
        return allowed(&inner).then_some(k);
    }
    kind_of(ext)
}

pub(crate) fn lex(kind: Kind, text: &str, bytes: &[u8], origin: Origin) -> Result<Lexed, u32> {
    Ok(match kind {
        Kind::Rust => lex::rust(text),
        Kind::Js => lex::js(text, 1, origin),
        Kind::Wgsl => lex::clike(text, true, false, 1),
        Kind::C => lex::clike(text, false, true, 1),
        Kind::Shell => lex::shell(text),
        Kind::Toml => lex::toml(text),
        Kind::Yaml => lex::yaml(text),
        Kind::Json => {
            let parsed = crate::json::parse(bytes)?;
            Lexed {
                comments: parsed.comments,
                code: text.to_string(),
                ..Lexed::default()
            }
        }
        Kind::Markup => lex::markup(text, origin),
        Kind::Css => lex::css(text, 1),
        Kind::Dockerfile => lex::dockerfile(text),
        Kind::GitFile => lex::gitfile(text),
        Kind::Markdown => lex::markdown(text),
        Kind::Text => lex::text(text),
        Kind::Data => Lexed::default(),
    })
}

pub(crate) fn resolve(dir: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = if dir.is_empty() {
        Vec::new()
    } else {
        dir.split('/').collect()
    };
    for seg in target.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(parts.join("/"))
}

const NODE_TEST_EXTS: &[&str] = &["js", "mjs"];
const NODE_TEST_SUFFIXES: &[&str] = &[".test", "-test", "_test", ".spec"];

fn node_test(path: &str) -> bool {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    NODE_TEST_EXTS.contains(&ext)
        && (dir.split('/').any(|c| c == "test")
            || stem == "test"
            || stem.starts_with("test-")
            || NODE_TEST_SUFFIXES.iter().any(|x| stem.ends_with(x)))
}

fn is_test(path: &str) -> bool {
    path.split('/').any(|c| c == "tests") || node_test(path)
}

fn io(path: &Path, error: std::io::Error) -> Error {
    Error::Io {
        path: path.to_path_buf(),
        error,
    }
}

fn git_paths(root: &Path) -> Result<Vec<String>, Error> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()
        .map_err(|e| io(root, e))?;
    if !out.status.success() {
        return Err(Error::Git {
            root: root.to_path_buf(),
            detail: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }
    let mut paths: Vec<String> = out
        .stdout
        .split(|&b| b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}

fn walk(root: &Path, rel: &str, out: &mut Vec<String>) -> Result<(), Error> {
    let dir = root.join(rel);
    let entries = fs::read_dir(&dir).map_err(|e| io(&dir, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| io(&dir, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let ft = entry.file_type().map_err(|e| io(&entry.path(), e))?;
        if ft.is_dir() {
            if matches!(name.as_str(), "target" | "node_modules" | ".git") {
                continue;
            }
            walk(root, &path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

impl Tree {
    pub(crate) fn load(root: &Path, repo: Repo, origin: Origin) -> Result<Tree, Error> {
        let root = fs::canonicalize(root).map_err(|e| io(root, e))?;
        let paths = if root.join(".git").exists() {
            git_paths(&root)?
        } else {
            let mut out = Vec::new();
            walk(&root, "", &mut out)?;
            out.sort();
            out
        };
        let mut tree = Tree {
            repo,
            origin,
            units: Vec::new(),
            found: Vec::new(),
            entries: BTreeSet::new(),
        };
        for rel in paths {
            let full = root.join(&rel);
            let meta = match fs::symlink_metadata(&full) {
                Ok(m) => m,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(io(&full, e)),
            };
            if meta.is_dir() {
                continue;
            }
            tree.entries.insert(rel.clone());
            let mut dir = rel.as_str();
            while let Some((parent, _)) = dir.rsplit_once('/') {
                tree.entries.insert(parent.to_string());
                dir = parent;
            }
            if meta.file_type().is_symlink() {
                if !fs::canonicalize(&full).is_ok_and(|t| t.starts_with(&root)) {
                    tree.found.push(Finding::new(Rule::Classify, &rel, 0));
                }
                continue;
            }
            let Some(kind) = classify(repo, &rel) else {
                tree.found.push(Finding::new(Rule::Classify, &rel, 0));
                continue;
            };
            let bytes = match fs::read(&full) {
                Ok(b) => b,
                Err(e) if e.kind() == ErrorKind::PermissionDenied => {
                    tree.found.push(Finding::new(Rule::Classify, &rel, 0));
                    continue;
                }
                Err(e) => return Err(io(&full, e)),
            };
            tree.add(rel, kind, bytes)?;
        }
        Ok(tree)
    }

    pub(crate) fn add(&mut self, path: String, kind: Kind, bytes: Vec<u8>) -> Result<(), Error> {
        let (text, lexed) = if kind == Kind::Data {
            (String::new(), Lexed::default())
        } else {
            let text = String::from_utf8(bytes.clone()).map_err(|_| Error::Encoding {
                path: PathBuf::from(&path),
            })?;
            let lexed = lex(kind, &text, &bytes, self.origin).map_err(|line| Error::Lex {
                path: PathBuf::from(&path),
                line,
            })?;
            (text, lexed)
        };
        let pinned = self.repo == Repo::Engine && path == policy::VK_XML;
        let intact = !pinned || sha256::hex(&bytes) == policy::VK_XML_SHA256;
        self.units.push(Unit {
            test: is_test(&path),
            path,
            kind,
            bytes,
            text,
            lexed,
            pinned,
            intact,
        });
        Ok(())
    }

    pub(crate) fn rust(&self) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(|u| u.kind == Kind::Rust)
    }

    pub(crate) fn manifests(&self) -> impl Iterator<Item = (&Unit, crate::manifest::Manifest)> {
        self.units
            .iter()
            .filter(|u| u.manifest())
            .map(|u| (u, crate::manifest::parse(&u.lexed.tokens)))
    }
}
