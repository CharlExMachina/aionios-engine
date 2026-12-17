use crate::lex::{T, Tok};

pub(crate) fn close(t: &[Tok], open: usize) -> usize {
    let mut depth = 0i32;
    for (k, tok) in t.iter().enumerate().skip(open) {
        if tok.kind != T::Punct {
            continue;
        }
        match tok.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    return k;
                }
            }
            _ => {}
        }
    }
    t.len()
}

pub(crate) struct Meta<'a> {
    pub(crate) path: String,
    pub(crate) list: Option<Vec<Meta<'a>>>,
    pub(crate) value: Option<&'a [Tok]>,
    pub(crate) toks: &'a [Tok],
}

impl<'a> Meta<'a> {
    pub(crate) fn names(&self) -> Vec<&str> {
        self.list
            .iter()
            .flatten()
            .map(|m| m.path.as_str())
            .collect()
    }

    pub(crate) fn line(&self) -> u32 {
        self.toks.first().map_or(0, |x| x.line)
    }

    pub(crate) fn is_word(&self, name: &str) -> bool {
        self.path == name && self.list.is_none() && self.value.is_none()
    }

    pub(crate) fn applied(self) -> Vec<Meta<'a>> {
        match self.list {
            Some(list) if self.path == "cfg_attr" => {
                list.into_iter().skip(1).flat_map(Meta::applied).collect()
            }
            list => vec![Meta { list, ..self }],
        }
    }
}

fn split(t: &[Tok]) -> Vec<&[Tok]> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut from = 0;
    for (k, x) in t.iter().enumerate() {
        if x.punct('(') || x.punct('[') || x.punct('{') {
            depth += 1;
        } else if x.punct(')') || x.punct(']') || x.punct('}') {
            depth -= 1;
        } else if depth == 0 && x.punct(',') {
            out.push(&t[from..k]);
            from = k + 1;
        }
    }
    if from < t.len() {
        out.push(&t[from..]);
    }
    out
}

pub(crate) fn meta(t: &[Tok]) -> Meta<'_> {
    let mut k = 0;
    let mut path = String::new();
    loop {
        if t.get(k).is_some_and(|x| x.punct(':')) && t.get(k + 1).is_some_and(|x| x.punct(':')) {
            path.push_str("::");
            k += 2;
            continue;
        }
        match t.get(k) {
            Some(x) if x.kind == T::Ident && (path.is_empty() || path.ends_with("::")) => {
                path.push_str(&x.text);
                k += 1;
            }
            _ => break,
        }
    }
    let path = path.trim_start_matches("::").to_string();
    let mut list = None;
    let mut value = None;
    if !path.is_empty() {
        if t.get(k).is_some_and(|x| x.punct('(')) {
            let end = close(t, k).min(t.len());
            list = Some(split(&t[k + 1..end]).into_iter().map(meta).collect());
        } else if t.get(k).is_some_and(|x| x.punct('=')) {
            value = Some(&t[k + 1..]);
        }
    }
    Meta {
        path,
        list,
        value,
        toks: t,
    }
}

pub(crate) fn lists(t: &[Tok]) -> impl Iterator<Item = Meta<'_>> {
    (0..t.len())
        .filter(|&k| {
            t[k].kind == T::Ident
                && (k == 0 || !t[k - 1].punct(':'))
                && t.get(k + 1).is_some_and(|x| x.punct('('))
        })
        .map(|k| meta(&t[k..]))
}

pub(crate) struct Attr {
    pub(crate) at: usize,
    pub(crate) open: usize,
    pub(crate) end: usize,
    pub(crate) inner: bool,
}

impl Attr {
    pub(crate) fn body<'a>(&self, t: &'a [Tok]) -> &'a [Tok] {
        &t[(self.open + 1).min(self.end)..self.end]
    }

    pub(crate) fn meta<'a>(&self, t: &'a [Tok]) -> Meta<'a> {
        meta(self.body(t))
    }

    pub(crate) fn applied<'a>(&self, t: &'a [Tok]) -> Vec<Meta<'a>> {
        self.meta(t).applied()
    }
}

pub(crate) fn attrs(t: &[Tok]) -> Vec<Attr> {
    let mut out = Vec::new();
    for k in 0..t.len() {
        if !t[k].punct('#') {
            continue;
        }
        let inner = t.get(k + 1).is_some_and(|x| x.punct('!'));
        let open = if inner { k + 2 } else { k + 1 };
        if t.get(open).is_some_and(|x| x.punct('[')) {
            out.push(Attr {
                at: k,
                open,
                end: close(t, open),
                inner,
            });
        }
    }
    out
}

pub(crate) fn same(a: &[Tok], b: &[Tok]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.kind == y.kind && x.text == y.text)
}

pub(crate) fn item_end(t: &[Tok], from: usize) -> usize {
    let mut k = from;
    while k < t.len() {
        if t[k].punct(';') {
            return k + 1;
        }
        if t[k].punct('{') {
            return close(t, k) + 1;
        }
        if t[k].punct('(') || t[k].punct('[') {
            k = close(t, k) + 1;
            continue;
        }
        k += 1;
    }
    t.len()
}

pub(crate) fn skip_attrs(t: &[Tok], mut k: usize) -> usize {
    while t.get(k).is_some_and(|x| x.punct('#')) && t.get(k + 1).is_some_and(|x| x.punct('[')) {
        k = close(t, k + 1) + 1;
    }
    k
}

fn is_cfg_test(m: &Meta<'_>) -> bool {
    m.path == "cfg"
        && m.list
            .as_ref()
            .is_some_and(|l| l.len() == 1 && l[0].is_word("test"))
}

pub(crate) fn test_mask(t: &[Tok]) -> Vec<bool> {
    let mut mask = vec![false; t.len()];
    for a in attrs(t) {
        let m = a.meta(t);
        if !(is_cfg_test(&m) || m.is_word("test")) {
            continue;
        }
        let end = if a.inner {
            t.len()
        } else {
            item_end(t, skip_attrs(t, a.end + 1))
        };
        for slot in &mut mask[a.at..end.min(t.len())] {
            *slot = true;
        }
    }
    mask
}

pub(crate) fn test_fns(t: &[Tok]) -> Vec<String> {
    let mut out = Vec::new();
    for a in attrs(t) {
        if a.inner || !a.meta(t).is_word("test") {
            continue;
        }
        let mut k = skip_attrs(t, a.end + 1);
        while t
            .get(k)
            .is_some_and(|x| x.kind == T::Ident && !x.ident("fn"))
        {
            k += 1;
        }
        if let Some(name) = t
            .get(k + 1)
            .filter(|x| t[k].ident("fn") && x.kind == T::Ident)
        {
            out.push(name.text.clone());
        }
    }
    out
}

pub(crate) fn main_fn(t: &[Tok]) -> bool {
    (0..t.len()).any(|k| {
        t[k].ident("fn")
            && t.get(k + 1).is_some_and(|x| x.ident("main"))
            && (k == 0 || !t[k - 1].punct('.'))
    })
}
