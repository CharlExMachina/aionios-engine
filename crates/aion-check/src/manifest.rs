use crate::lex::{T, Tok};

pub(crate) enum Val {
    Str(String),
    Bool(bool),
    Other,
    Arr(Vec<Val>),
}

impl Val {
    pub(crate) fn str(&self) -> Option<&str> {
        match self {
            Val::Str(s) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn strings(&self) -> Vec<&str> {
        match self {
            Val::Arr(items) => items.iter().filter_map(Val::str).collect(),
            Val::Str(s) => vec![s],
            _ => Vec::new(),
        }
    }
}

pub(crate) struct Entry {
    pub(crate) key: Vec<String>,
    pub(crate) val: Val,
    pub(crate) line: u32,
}

pub(crate) struct Dep {
    pub(crate) name: String,
    pub(crate) package: String,
    pub(crate) line: u32,
    pub(crate) git: Option<String>,
    pub(crate) rev: Option<(String, u32)>,
    pub(crate) moving: Option<u32>,
    pub(crate) path: Option<(String, u32)>,
    pub(crate) features: Vec<String>,
    pub(crate) dev: bool,
    pub(crate) workspace: bool,
    pub(crate) inherit: bool,
}

#[derive(Default)]
pub(crate) struct Manifest {
    pub(crate) entries: Vec<Entry>,
    pub(crate) headers: Vec<(Vec<String>, u32)>,
}

const DEP_TABLES: &[&str] = &["dependencies", "dev-dependencies", "build-dependencies"];

impl Manifest {
    pub(crate) fn get(&self, key: &[&str]) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| e.key.len() == key.len() && e.key.iter().zip(key).all(|(a, b)| a == b))
    }

    pub(crate) fn is(&self, key: &[&str], value: &str) -> bool {
        self.get(key).is_some_and(|e| match &e.val {
            Val::Str(s) => s == value,
            Val::Bool(b) => value == if *b { "true" } else { "false" },
            _ => false,
        })
    }

    pub(crate) fn has_table(&self, name: &str) -> bool {
        self.headers
            .iter()
            .any(|(k, _)| k.first().is_some_and(|f| f == name))
            || self
                .entries
                .iter()
                .any(|e| e.key.first().is_some_and(|f| f == name))
    }

    pub(crate) fn deps(&self) -> Vec<Dep> {
        let mut out: Vec<(Vec<String>, Dep)> = Vec::new();
        for e in &self.entries {
            let Some(at) = e.key.iter().position(|k| DEP_TABLES.contains(&k.as_str())) else {
                continue;
            };
            let workspace = e.key[0] == "workspace";
            let valid = at == 0 || (at == 2 && e.key[0] == "target") || (at == 1 && workspace);
            if !valid || e.key.len() <= at + 1 {
                continue;
            }
            let base: Vec<String> = e.key[..at + 2].to_vec();
            let field = e.key.get(at + 2).map(String::as_str);
            let slot = match out.iter().position(|(k, _)| *k == base) {
                Some(p) => p,
                None => {
                    let name = base[at + 1].clone();
                    out.push((
                        base.clone(),
                        Dep {
                            package: name.clone(),
                            name,
                            line: e.line,
                            git: None,
                            rev: None,
                            moving: None,
                            path: None,
                            features: Vec::new(),
                            dev: e.key[at] == "dev-dependencies",
                            workspace,
                            inherit: false,
                        },
                    ));
                    out.len() - 1
                }
            };
            let dep = &mut out[slot].1;
            match field {
                Some("package") => {
                    if let Some(p) = e.val.str() {
                        dep.package = p.to_string();
                    }
                }
                Some("git") => dep.git = e.val.str().map(str::to_string),
                Some("rev") => dep.rev = e.val.str().map(|r| (r.to_string(), e.line)),
                Some("branch" | "tag") => dep.moving = Some(e.line),
                Some("path") => {
                    dep.path = Some((e.val.str().unwrap_or_default().to_string(), e.line))
                }
                Some("workspace") => dep.inherit = matches!(e.val, Val::Bool(true)),
                Some("features") => {
                    dep.features = e.val.strings().into_iter().map(str::to_string).collect()
                }
                _ => {}
            }
        }
        out.into_iter().map(|(_, d)| d).collect()
    }
}

struct Parser<'a> {
    t: &'a [Tok],
    i: usize,
}

impl Parser<'_> {
    fn skip_lines(&mut self) {
        while self.t.get(self.i).is_some_and(|t| t.kind == T::Newline) {
            self.i += 1;
        }
    }

    fn key(&mut self) -> Vec<String> {
        let mut key = Vec::new();
        while let Some(t) = self.t.get(self.i) {
            match t.kind {
                T::Ident | T::Str => key.push(t.text.clone()),
                T::Punct if t.text == "." => {}
                _ => break,
            }
            self.i += 1;
        }
        key
    }

    fn value(&mut self, prefix: &[String], out: &mut Vec<Entry>) -> Val {
        self.skip_lines();
        let Some(t) = self.t.get(self.i) else {
            return Val::Other;
        };
        self.i += 1;
        match t.kind {
            T::Str => Val::Str(t.text.clone()),
            T::Ident if t.text == "true" => Val::Bool(true),
            T::Ident if t.text == "false" => Val::Bool(false),
            T::Punct if t.text == "[" => {
                let mut items = Vec::new();
                loop {
                    self.skip_lines();
                    match self.t.get(self.i) {
                        None => break,
                        Some(t) if t.punct(']') => {
                            self.i += 1;
                            break;
                        }
                        Some(t) if t.punct(',') => self.i += 1,
                        Some(_) => {
                            let mut ignored = Vec::new();
                            items.push(self.value(prefix, &mut ignored));
                        }
                    }
                }
                Val::Arr(items)
            }
            T::Punct if t.text == "{" => {
                loop {
                    self.skip_lines();
                    match self.t.get(self.i) {
                        None => break,
                        Some(t) if t.punct('}') => {
                            self.i += 1;
                            break;
                        }
                        Some(t) if t.punct(',') => self.i += 1,
                        Some(t) => {
                            let line = t.line;
                            let mut key = prefix.to_vec();
                            key.extend(self.key());
                            if !self.t.get(self.i).is_some_and(|t| t.punct('=')) {
                                self.i += 1;
                                continue;
                            }
                            self.i += 1;
                            let val = self.value(&key, out);
                            if !matches!(val, Val::Other) {
                                out.push(Entry { key, val, line });
                            }
                        }
                    }
                }
                Val::Other
            }
            _ => {
                while self
                    .t
                    .get(self.i)
                    .is_some_and(|t| t.punct('.') || t.kind == T::Ident || t.kind == T::Num)
                {
                    self.i += 1;
                }
                Val::Other
            }
        }
    }
}

pub(crate) fn parse(tokens: &[Tok]) -> Manifest {
    let mut m = Manifest::default();
    let mut p = Parser { t: tokens, i: 0 };
    let mut table: Vec<String> = Vec::new();
    loop {
        p.skip_lines();
        let Some(t) = p.t.get(p.i) else {
            break;
        };
        let line = t.line;
        if t.punct('[') {
            p.i += 1;
            if p.t.get(p.i).is_some_and(|t| t.punct('[')) {
                p.i += 1;
            }
            table = p.key();
            m.headers.push((table.clone(), line));
            while p.t.get(p.i).is_some_and(|t| t.kind != T::Newline) {
                p.i += 1;
            }
            continue;
        }
        let mut key = table.clone();
        key.extend(p.key());
        if !p.t.get(p.i).is_some_and(|t| t.punct('=')) {
            while p.t.get(p.i).is_some_and(|t| t.kind != T::Newline) {
                p.i += 1;
            }
            continue;
        }
        p.i += 1;
        let val = p.value(&key, &mut m.entries);
        m.entries.push(Entry { key, val, line });
    }
    m
}
