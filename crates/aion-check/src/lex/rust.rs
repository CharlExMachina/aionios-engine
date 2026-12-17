use super::{Doc, Lexed, Src, T, block, ident_char, ident_start, quoted};

fn own_line(s: &Src, i: usize) -> bool {
    let mut k = i;
    while k > 0 && s.c[k - 1] != '\n' {
        k -= 1;
        if !s.c[k].is_whitespace() {
            return false;
        }
    }
    true
}

pub(crate) fn rust(text: &str) -> Lexed {
    let mut s = Src::new(text);
    let mut i = 0;
    let mut line = 1;
    if s.starts(0, "#!") {
        let mut k = 2;
        while s.at(k).is_whitespace() {
            k += 1;
        }
        if s.at(k) != '[' {
            let j = s.eol(0);
            s.comment(0, j, 1);
            i = j;
        }
    }
    while i < s.len() {
        let ch = s.c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if s.starts(i, "//") {
            let j = s.eol(i);
            if s.starts(i, "///") && !s.starts(i, "////") {
                let doc = Doc {
                    line,
                    text: s.slice(i + 3, j),
                    next: s.tokens.len(),
                    own_line: own_line(&s, i),
                };
                s.docs.push(doc);
            }
            s.comment(i, j, line);
            i = j;
            continue;
        }
        if s.starts(i, "/*") {
            let j = block(&s, i, true);
            s.comment(i, j, line);
            line += s.lines(i, j);
            i = j;
            continue;
        }
        if ch == '"' {
            let (j, body) = quoted(&s, i + 1, '"');
            s.string(body, line, i);
            line += s.lines(i, j);
            i = j;
            continue;
        }
        if ch == '\'' {
            i = quote(&mut s, i, line);
            continue;
        }
        if ident_start(ch) {
            if let Some(j) = prefixed(&mut s, i, line) {
                line += s.lines(i, j);
                i = j;
                continue;
            }
            let mut j = i;
            if s.starts(i, "r#") && ident_start(s.at(i + 2)) {
                j = i + 2;
            }
            let from = j;
            while j < s.len() && ident_char(s.c[j]) {
                j += 1;
            }
            let word = s.slice(from, j);
            s.tok_at(T::Ident, word, line, i);
            i = j;
            continue;
        }
        if ch.is_ascii_digit() {
            let mut j = i;
            while j < s.len()
                && (ident_char(s.c[j]) || (s.c[j] == '.' && s.at(j + 1).is_ascii_digit()))
            {
                j += 1;
            }
            let word = s.slice(i, j);
            s.tok_at(T::Num, word, line, i);
            i = j;
            continue;
        }
        s.tok_at(T::Punct, ch.to_string(), line, i);
        i += 1;
    }
    let mut docs = Vec::new();
    let t = &s.tokens;
    for k in 0..t.len() {
        if !t[k].punct('#') {
            continue;
        }
        let open = if t.get(k + 1).is_some_and(|x| x.punct('!')) {
            k + 2
        } else {
            k + 1
        };
        if t.get(open).is_some_and(|x| x.punct('['))
            && t.get(open + 1).is_some_and(|x| x.ident("doc"))
        {
            docs.push(t[k].line);
        }
    }
    s.comments.extend(docs);
    s.done()
}

fn quote(s: &mut Src, i: usize, line: u32) -> usize {
    if s.at(i + 1) == '\\' {
        let mut j = i + 3;
        while j < s.len() && s.c[j] != '\'' && s.c[j] != '\n' {
            j += 1;
        }
        let body = s.slice(i + 1, j);
        s.tok_at(T::Char, body, line, i);
        return (j + 1).min(s.len());
    }
    if s.at(i + 2) == '\'' && s.at(i + 1) != '\'' && s.at(i + 1) != '\n' {
        let body = s.at(i + 1).to_string();
        s.tok_at(T::Char, body, line, i);
        return i + 3;
    }
    let mut j = i + 1;
    while j < s.len() && ident_char(s.c[j]) {
        j += 1;
    }
    let body = s.slice(i + 1, j);
    s.tok_at(T::Life, body, line, i);
    j.max(i + 1)
}

fn prefixed(s: &mut Src, i: usize, line: u32) -> Option<usize> {
    for p in ["br", "cr", "r", "b", "c"] {
        if !s.starts(i, p) {
            continue;
        }
        let j = i + p.len();
        if p.ends_with('r') {
            let mut k = j;
            while s.at(k) == '#' {
                k += 1;
            }
            if s.at(k) != '"' {
                continue;
            }
            let hashes = k - j;
            let close: String = std::iter::once('"')
                .chain(std::iter::repeat_n('#', hashes))
                .collect();
            let end = s.find(k + 1, &close).unwrap_or(s.len());
            let body = s.slice(k + 1, end);
            s.string(body, line, i);
            return Some((end + close.len()).min(s.len()));
        }
        if s.at(j) == '"' {
            let (end, body) = quoted(s, j + 1, '"');
            s.string(body, line, i);
            return Some(end);
        }
        if p == "b" && s.at(j) == '\'' {
            return Some(quote(s, j, line));
        }
    }
    None
}
