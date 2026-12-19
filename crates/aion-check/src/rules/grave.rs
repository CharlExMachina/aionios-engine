use crate::files::{Kind, Tree, Unit, resolve};
use crate::lex::T;
use crate::words::{Word, runs, words};
use crate::{Finding, Repo, Rule, policy};
use std::collections::{BTreeMap, BTreeSet};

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

fn tokenized(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Rust | Kind::Js | Kind::Wgsl | Kind::C | Kind::Shell | Kind::Toml | Kind::Css
    )
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let at = tag.find(&key)? + key.len();
    tag[at..].split('"').next()
}

fn elements(xml: &str) -> impl Iterator<Item = &str> {
    xml.split('<')
        .skip(1)
        .map(|e| e.split('>').next().unwrap_or(""))
}

fn upper_words(camel: &str) -> Vec<String> {
    let c: Vec<char> = camel.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    for k in 0..c.len() {
        let boundary = k > 0 && {
            let (p, ch) = (c[k - 1], c[k]);
            (ch.is_ascii_uppercase() && (p.is_ascii_lowercase() || p.is_ascii_digit()))
                || (ch.is_ascii_digit() && p.is_ascii_alphabetic())
                || (ch.is_ascii_uppercase()
                    && p.is_ascii_uppercase()
                    && c.get(k + 1).is_some_and(|n| n.is_ascii_lowercase()))
        };
        if boundary && !cur.is_empty() {
            out.push(std::mem::take(&mut cur).to_ascii_uppercase());
        }
        cur.push(c[k]);
    }
    if !cur.is_empty() {
        out.push(cur.to_ascii_uppercase());
    }
    out
}

fn projection(ty: &str, value: &str, bitmask: bool, tags: &[&str]) -> String {
    let tag = tags
        .iter()
        .filter(|t| {
            ty.len() > t.len()
                && ty.ends_with(*t)
                && ty[..ty.len() - t.len()]
                    .chars()
                    .last()
                    .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
        .max_by_key(|t| t.len())
        .copied();
    let mut base = ty.strip_prefix("Vk").unwrap_or(ty).to_string();
    if let Some(t) = tag {
        base.truncate(base.len() - t.len());
    }
    let tw = upper_words(&base.replacen("FlagBits", "", 1));
    let mut vw: Vec<&str> = value.split('_').collect();
    if vw.first() == Some(&"VK") {
        vw.remove(0);
    }
    if tag.is_some_and(|t| vw.len() > 1 && vw.last() == Some(&t)) {
        vw.pop();
    }
    if bitmask && vw.len() > 1 && vw.last() == Some(&"BIT") {
        vw.pop();
    }
    let full = vw.len() > tw.len() && tw.iter().zip(&vw).all(|(a, b)| a == b);
    let rest = if full { &vw[tw.len()..] } else { &vw[..] };
    let name = rest.join("_");
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        let prefix = if full {
            tw.last().cloned().unwrap_or_default()
        } else {
            "VALUE".into()
        };
        return format!("{prefix}_{name}");
    }
    name
}

fn registry_symbols(tree: &Tree) -> BTreeSet<String> {
    let Some(xml) = tree.units.iter().find(|u| u.pinned) else {
        return BTreeSet::new();
    };
    let mut out = BTreeSet::new();
    for (open, close) in [("name=\"", "\""), ("<name>", "</name>")] {
        for piece in xml.text.split(open).skip(1) {
            if let Some((name, _)) = piece.split_once(close) {
                out.insert(name.to_string());
            }
        }
    }
    let tags: Vec<&str> = elements(&xml.text)
        .filter(|e| e.starts_with("tag "))
        .filter_map(|e| attr(e, "name"))
        .collect();
    let mut kinds: BTreeMap<&str, bool> = BTreeMap::new();
    for e in elements(&xml.text).filter(|e| e.starts_with("enums ")) {
        if let (Some(name), Some(kind @ ("enum" | "bitmask"))) = (attr(e, "name"), attr(e, "type"))
        {
            kinds.insert(name, kind == "bitmask");
        }
    }
    let mut block: Option<&str> = None;
    for e in elements(&xml.text) {
        if e.starts_with("enums ") {
            block = attr(e, "name");
        } else if e.starts_with("/enums") {
            block = None;
        } else if e.starts_with("enum ")
            && let Some(value) = attr(e, "name")
            && let Some(ty) = attr(e, "extends").or(block)
            && let Some(&bitmask) = kinds.get(ty)
        {
            out.insert(projection(ty, value, bitmask, &tags));
        }
    }
    out
}

fn phrase_lines(u: &Unit, phrases: &[Vec<Pat>], registry: Option<&BTreeSet<String>>) -> Vec<u32> {
    if !tokenized(u.kind) {
        return hits(&words(&u.lexed.code), phrases);
    }
    let tokens = u
        .lexed
        .tokens
        .iter()
        .filter(|x| x.kind == T::Ident || x.kind == T::Str)
        .filter(|x| !(x.kind == T::Ident && registry.is_some_and(|r| r.contains(&x.text))))
        .flat_map(|x| {
            hits(&words(&x.text), phrases)
                .into_iter()
                .map(move |l| x.line + l - 1)
        });
    let docs = u.lexed.docs.iter().flat_map(|d| {
        hits(&words(&d.text), phrases)
            .into_iter()
            .map(move |_| d.line)
    });
    tokens.chain(docs).collect()
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    let mut phrases = compile(PHRASES);
    let names = compile(PHRASES);
    phrases.extend(compile(ATTRIBUTIONS));
    let base = BASE.concat();
    let orig = ORIG.concat();
    let registry = registry_symbols(tree);
    let metal = BTreeSet::from([["MTLDeviceWas", "RemovedNotification"].concat()]);
    for u in &tree.units {
        if u.kind == Kind::Data || u.pinned || u.lockfile() {
            continue;
        }
        let pinned_names = match (tree.repo, u.path.as_str()) {
            (Repo::Engine, "crates/aion-metal/src/window/player/removal.rs") => Some(&metal),
            (Repo::Engine, name) if policy::VK_GENERATED_FILES.contains(&name) => Some(&registry),
            _ => None,
        };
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
