use crate::files::{Kind, Tree, Unit};
use crate::lex::T;
use crate::words::{Word, runs, words};
use crate::{Finding, Rule, policy};

const PHRASES: &[&[&str]] = &[
    &["leg", "acy"],
    &["depre", "cated"],
    &["for", "merly"],
    &["no lon", "ger"],
    &["us", "ed to"],
    &["was re", "moved"],
    &["has been re", "moved"],
    &["histor", "ical"],
    &["kept for compat", "ibility"],
    &["for compat", "ibility"],
    &["back", "ward compatib*"],
    &["back", "wards compatib*"],
    &["previ", "ously"],
    &["obso", "lete"],
    &["super", "seded"],
    &["sta", "nd in"],
    &["po", "rt plan"],
    &["ol", "d format"],
    &["rev", "iew %f"],
    &["vk", "g %n"],
    &["wor", "karound*"],
    &["work a", "round*"],
    &["ha", "ck*"],
    &["tempor", "ar*"],
    &["fo", "r now"],
    &["jus", "t in case"],
];
const ATTRIBUTIONS: &[&[&str]] = &[
    &["gemi", "ni ne", "on"],
    &["fab", "le"],
    &["ast", "ra"],
    &["cla", "ude"],
    &["tar", "get ne", "on"],
];
const BASE: &[&str] = &["base", "line"];
const ORIG: &[&str] = &["or", "ig"];

enum Pat {
    Exact(String),
    Prefix(String),
    Letter(char),
    Number,
}

impl Pat {
    fn hit(&self, w: &str) -> bool {
        match self {
            Pat::Exact(e) => w == e,
            Pat::Prefix(p) => w.starts_with(p.as_str()),
            Pat::Letter(c) => {
                w.starts_with(*c) && w.len() > 1 && w[1..].chars().all(|d| d.is_ascii_digit())
            }
            Pat::Number => !w.is_empty() && w.chars().all(|d| d.is_ascii_digit()),
        }
    }
}

fn compile(list: &[&[&str]]) -> Vec<Vec<Pat>> {
    list.iter()
        .map(|parts| {
            parts
                .concat()
                .split(' ')
                .map(|w| {
                    if w == "%n" {
                        Pat::Number
                    } else if let Some(c) = w.strip_prefix('%') {
                        Pat::Letter(c.chars().next().unwrap_or('f'))
                    } else if let Some(p) = w.strip_suffix('*') {
                        Pat::Prefix(p.to_string())
                    } else {
                        Pat::Exact(w.to_string())
                    }
                })
                .collect()
        })
        .collect()
}

fn hits(ws: &[Word], phrases: &[Vec<Pat>]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < ws.len() {
        let hit = phrases.iter().find(|p| {
            k + p.len() <= ws.len() && p.iter().zip(&ws[k..]).all(|(pat, w)| pat.hit(&w.text))
        });
        match hit {
            Some(p) => {
                out.push(ws[k].line);
                k += p.len();
            }
            None => k += 1,
        }
    }
    out
}

fn revision(run: &str) -> bool {
    (7..=40).contains(&run.len())
        && run
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        && run.chars().any(|c| c.is_ascii_digit())
        && run.chars().any(|c| c.is_ascii_alphabetic())
}

fn resolve(dir: &str, target: &str) -> Option<String> {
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

fn tokenized(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Rust
            | Kind::Js
            | Kind::Wgsl
            | Kind::C
            | Kind::Shell
            | Kind::Python
            | Kind::Toml
            | Kind::Css
    )
}

fn registry_names(tree: &Tree) -> Vec<Vec<String>> {
    let Some(xml) = tree.units.iter().find(|u| u.pinned) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (open, close) in [("name=\"", "\""), ("<name>", "</name>")] {
        let mut rest = xml.text.as_str();
        while let Some(at) = rest.find(open) {
            rest = &rest[at + open.len()..];
            let Some(end) = rest.find(close) else {
                break;
            };
            out.push(words(&rest[..end]).into_iter().map(|w| w.text).collect());
            rest = &rest[end..];
        }
    }
    out
}

fn from_registry(tree: &Tree, path: &str) -> bool {
    policy::generated(tree.repo)
        .iter()
        .any(|(g, i)| path.starts_with(g) && policy::VK_XML.starts_with(i))
}

fn registry_word(text: &str, names: &[Vec<String>]) -> bool {
    let ws: Vec<String> = words(text).into_iter().map(|w| w.text).collect();
    !ws.is_empty()
        && names
            .iter()
            .any(|n| n.windows(ws.len()).any(|w| w == ws.as_slice()))
}

fn phrase_lines(u: &Unit, phrases: &[Vec<Pat>], registry: Option<&[Vec<String>]>) -> Vec<u32> {
    if !tokenized(u.kind) {
        return hits(&words(&u.lexed.code), phrases);
    }
    u.lexed
        .tokens
        .iter()
        .filter(|x| x.kind == T::Ident || x.kind == T::Str)
        .flat_map(|x| {
            let found = hits(&words(&x.text), phrases);
            let pinned = !found.is_empty() && registry.is_some_and(|n| registry_word(&x.text, n));
            found
                .into_iter()
                .filter(move |_| !pinned)
                .map(move |l| x.line + l - 1)
        })
        .collect()
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    let mut phrases = compile(PHRASES);
    let names = compile(PHRASES);
    phrases.extend(compile(ATTRIBUTIONS));
    let base = BASE.concat();
    let orig = ORIG.concat();
    let registry = registry_names(tree);
    for u in &tree.units {
        if u.kind == Kind::Data || u.pinned || u.lockfile() {
            continue;
        }
        let pinned_names = from_registry(tree, &u.path).then_some(registry.as_slice());
        for line in phrase_lines(u, &phrases, pinned_names) {
            out.push(Finding::new(Rule::Gravestone, &u.path, line));
        }
        if u.kind != Kind::Markdown {
            continue;
        }
        for (run, line) in runs(&u.lexed.code) {
            if revision(&run) {
                out.push(Finding::new(Rule::Gravestone, &u.path, line));
            }
        }
        for (target, line) in &u.lexed.links {
            if target.is_empty()
                || target.starts_with('#')
                || target.contains("://")
                || target.starts_with("mailto:")
            {
                continue;
            }
            let file = target
                .split(['#', '?'])
                .next()
                .unwrap_or("")
                .replace("%20", " ");
            let file = file.trim_end_matches('/');
            let ok =
                resolve(u.dir(), file).is_some_and(|p| p.is_empty() || tree.entries.contains(&p));
            if !ok {
                out.push(Finding::new(Rule::Gravestone, &u.path, *line));
            }
        }
    }
    for entry in &tree.entries {
        let name = entry.rsplit('/').next().unwrap_or(entry);
        let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
        let ws = words(stem);
        let last_orig = ws.last().is_some_and(|w| w.text == orig) && name.contains('.');
        if !hits(&ws, &names).is_empty() || ws.iter().any(|w| w.text == base) || last_orig {
            out.push(Finding::new(Rule::Gravestone, entry, 0));
        }
    }
}
