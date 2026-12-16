use super::{Lexed, Src, T, ident_char, ident_start};

fn line_hash(text: &str, indent: bool) -> Lexed {
    let mut s = Src::new(text);
    let mut i = 0;
    let mut line = 1;
    while i < s.len() {
        let end = s.eol(i);
        let mut k = i;
        if indent {
            while k < end && s.c[k].is_whitespace() {
                k += 1;
            }
        }
        if s.at(k) == '#' && k < end {
            s.comment(k, end, line);
        }
        i = end + 1;
        line += 1;
    }
    s.done()
}

pub(crate) fn dockerfile(text: &str) -> Lexed {
    line_hash(text, true)
}

pub(crate) fn gitfile(text: &str) -> Lexed {
    line_hash(text, false)
}

pub(crate) fn text(text: &str) -> Lexed {
    line_hash(text, true)
}

fn word_start(ch: char) -> bool {
    ch == '\0' || ch.is_whitespace() || ";&|()<>".contains(ch)
}

pub(crate) fn shell(text: &str) -> Lexed {
    let mut s = Src::new(text);
    let mut i = 0;
    let mut line = 1;
    let mut heredocs: Vec<String> = Vec::new();
    if s.starts(0, "#!") {
        i = s.eol(0);
    }
    while i < s.len() {
        let ch = s.c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
            for delim in std::mem::take(&mut heredocs) {
                loop {
                    if i >= s.len() {
                        break;
                    }
                    let end = s.eol(i);
                    let row = s.slice(i, end);
                    i = (end + 1).min(s.len());
                    line += 1;
                    if row.trim() == delim {
                        break;
                    }
                }
            }
            continue;
        }
        if ch == '\\' {
            if s.at(i + 1) == '\n' {
                line += 1;
            }
            i += 2;
            continue;
        }
        if ch == '\'' {
            let j = s.find(i + 1, "'").map_or(s.len(), |k| k + 1);
            let body = s.slice(i + 1, j.saturating_sub(1));
            s.tok(T::Str, body, line);
            line += s.lines(i, j);
            i = j;
            continue;
        }
        if ch == '"' {
            let mut j = i + 1;
            while j < s.len() && s.c[j] != '"' {
                if s.c[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            let body = s.slice(i + 1, j);
            s.tok(T::Str, body, line);
            let end = (j + 1).min(s.len());
            line += s.lines(i, end);
            i = end;
            continue;
        }
        if ch == '$' {
            let (open, close) = match (s.at(i + 1), s.at(i + 2)) {
                ('{', _) => ('{', '}'),
                ('(', '(') => ('(', ')'),
                ('#', _) => {
                    i += 2;
                    continue;
                }
                _ => {
                    i += 1;
                    continue;
                }
            };
            let mut depth = 0;
            let mut j = i + 1;
            while j < s.len() {
                if s.c[j] == open {
                    depth += 1;
                } else if s.c[j] == close {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                j += 1;
            }
            let end = (j + 1).min(s.len());
            line += s.lines(i, end);
            i = end;
            continue;
        }
        if ch == '#' && (i == 0 || word_start(s.at(i - 1))) {
            let j = s.eol(i);
            s.comment(i, j, line);
            i = j;
            continue;
        }
        if s.starts(i, "<<") && !s.starts(i, "<<<") {
            let mut j = i + 2;
            if s.at(j) == '-' {
                j += 1;
            }
            while s.at(j) == ' ' || s.at(j) == '\t' {
                j += 1;
            }
            let mut k = j;
            while k < s.len() && !s.c[k].is_whitespace() && !";&|)<>".contains(s.c[k]) {
                k += 1;
            }
            let word: String = s
                .slice(j, k)
                .chars()
                .filter(|c| !matches!(c, '\'' | '"' | '\\'))
                .collect();
            if !word.is_empty() {
                heredocs.push(word);
            }
            i = k;
            continue;
        }
        if ident_start(ch) {
            let mut j = i;
            while j < s.len() && (ident_char(s.c[j]) || s.c[j] == '-') {
                j += 1;
            }
            let word = s.slice(i, j);
            s.tok(T::Ident, word, line);
            i = j;
            continue;
        }
        i += 1;
    }
    s.done()
}

fn py_prefix(s: &Src, i: usize) -> Option<usize> {
    let mut n = 0;
    while n < 2 && "rRbBuUfF".contains(s.at(i + n)) {
        n += 1;
    }
    (n > 0 && matches!(s.at(i + n), '"' | '\'')).then_some(i + n)
}

pub(crate) fn python(text: &str) -> Lexed {
    let mut s = Src::new(text);
    let mut i = 0;
    let mut line = 1;
    let mut depth = 0i32;
    let mut cont = false;
    if s.starts(0, "#!") {
        i = s.eol(0);
    }
    while i < s.len() {
        let ch = s.c[i];
        if ch == '\n' {
            if depth == 0 && !cont {
                s.tok(T::Newline, String::new(), line);
            }
            cont = false;
            line += 1;
            i += 1;
            continue;
        }
        if ch == '\\' && s.at(i + 1) == '\n' {
            cont = true;
            i += 1;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '#' {
            let j = s.eol(i);
            s.comment(i, j, line);
            i = j;
            continue;
        }
        let quote_at = if ch == '"' || ch == '\'' {
            Some(i)
        } else if ident_start(ch) {
            py_prefix(&s, i)
        } else {
            None
        };
        if let Some(q) = quote_at {
            let quote = s.c[q];
            let triple: String = std::iter::repeat_n(quote, 3).collect();
            let (body_start, close) = if s.starts(q, &triple) {
                (q + 3, triple)
            } else {
                (q + 1, quote.to_string())
            };
            let mut j = body_start;
            while j < s.len() && !s.starts(j, &close) {
                if s.c[j] == '\\' {
                    j += 1;
                }
                if close.len() == 1 && s.at(j) == '\n' {
                    break;
                }
                j += 1;
            }
            let body = s.slice(body_start, j);
            s.tok(T::Str, body, line);
            let end = (j + close.len()).min(s.len());
            line += s.lines(i, end);
            i = end;
            continue;
        }
        if ident_start(ch) {
            let mut j = i;
            while j < s.len() && ident_char(s.c[j]) {
                j += 1;
            }
            let word = s.slice(i, j);
            s.tok(T::Ident, word, line);
            i = j;
            continue;
        }
        if "([{".contains(ch) {
            depth += 1;
        } else if ")]}".contains(ch) {
            depth -= 1;
        }
        s.tok(T::Punct, ch.to_string(), line);
        i += 1;
    }
    let t = &s.tokens;
    let mut docs = Vec::new();
    let mut k = 0;
    while k < t.len() {
        let first = k == 0 || t[k - 1].kind == T::Newline || t[k - 1].punct(';');
        if t[k].kind == T::Str && first {
            let mut e = k;
            while t.get(e + 1).is_some_and(|x| x.kind == T::Str) {
                e += 1;
            }
            if t.get(e + 1)
                .is_none_or(|x| x.kind == T::Newline || x.punct(';'))
            {
                docs.push(t[k].line);
            }
            k = e + 1;
            continue;
        }
        k += 1;
    }
    s.comments.extend(docs);
    s.done()
}

pub(crate) fn toml(text: &str) -> Lexed {
    let mut s = Src::new(text);
    let mut i = 0;
    let mut line = 1;
    while i < s.len() {
        let ch = s.c[i];
        if ch == '\n' {
            s.tok(T::Newline, String::new(), line);
            line += 1;
            i += 1;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '#' {
            let j = s.eol(i);
            s.comment(i, j, line);
            i = j;
            continue;
        }
        if ch == '"' || ch == '\'' {
            let triple: String = std::iter::repeat_n(ch, 3).collect();
            let multi = s.starts(i, &triple);
            let (start, close) = if multi {
                (i + 3, triple)
            } else {
                (i + 1, ch.to_string())
            };
            let mut j = start;
            while j < s.len() && !s.starts(j, &close) {
                if ch == '"' && s.c[j] == '\\' {
                    j += 1;
                }
                if !multi && s.at(j) == '\n' {
                    break;
                }
                j += 1;
            }
            let body = s.slice(start, j);
            s.tok(T::Str, body, line);
            let end = (j + close.len()).min(s.len());
            line += s.lines(i, end);
            i = end;
            continue;
        }
        if "[]{}=,.".contains(ch) {
            s.tok(T::Punct, ch.to_string(), line);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < s.len() && !s.c[j].is_whitespace() && !"[]{}=,.#\"'".contains(s.c[j]) {
            j += 1;
        }
        let word = s.slice(i, j);
        s.tok(T::Ident, word, line);
        i = j.max(i + 1);
    }
    s.done()
}
