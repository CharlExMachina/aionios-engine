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

    pub(crate) fn head<'a>(&self, t: &'a [Tok]) -> Option<&'a str> {
        self.body(t)
            .first()
            .filter(|x| x.kind == T::Ident)
            .map(|x| x.text.as_str())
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

fn skip_attrs(t: &[Tok], mut k: usize) -> usize {
    while t.get(k).is_some_and(|x| x.punct('#')) && t.get(k + 1).is_some_and(|x| x.punct('[')) {
        k = close(t, k + 1) + 1;
    }
    k
}

pub(crate) fn test_mask(t: &[Tok]) -> Vec<bool> {
    let mut mask = vec![false; t.len()];
    for a in attrs(t) {
        let body = a.body(t);
        let cfg_test = body.len() == 4
            && body[0].ident("cfg")
            && body[1].punct('(')
            && body[2].ident("test")
            && body[3].punct(')');
        let test = body.len() == 1 && body[0].ident("test");
        if !cfg_test && !test {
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
        let body = a.body(t);
        if !(body.len() == 1 && body[0].ident("test")) {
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
