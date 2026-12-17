use super::{Lexed, Src, T, Tok, ident_char, ident_start};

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    Eof,
    Paren,
    Backtick,
}

struct Shell {
    s: Src,
    line: u32,
    heredocs: Vec<(String, bool)>,
}

impl Shell {
    fn at(&self, i: usize) -> char {
        self.s.at(i)
    }

    fn heredoc_bodies(&mut self, mut i: usize) -> usize {
        for (delim, expands) in std::mem::take(&mut self.heredocs) {
            while i < self.s.len() {
                let end = self.s.eol(i);
                let row = self.s.slice(i, end);
                if row.trim() == delim {
                    i = (end + 1).min(self.s.len());
                    self.line += 1;
                    break;
                }
                if expands {
                    self.expansions(i, Some(end));
                }
                i = (end + 1).min(self.s.len());
                self.line += 1;
            }
        }
        i
    }

    fn matching(&self, i: usize, open: char, close: char) -> usize {
        let mut depth = 0;
        let mut j = i;
        while j < self.s.len() {
            let ch = self.s.c[j];
            if ch == '\\' {
                j += 2;
                continue;
            }
            if ch == open {
                depth += 1;
            } else if ch == close {
                depth -= 1;
                if depth == 0 {
                    return j + 1;
                }
            }
            j += 1;
        }
        self.s.len()
    }

    fn dollar(&mut self, i: usize) -> Option<usize> {
        match (self.at(i + 1), self.at(i + 2)) {
            ('(', '(') => {
                let end = self.matching(i + 1, '(', ')');
                self.line += self.s.lines(i, end);
                Some(end)
            }
            ('(', _) => Some(self.code(i + 2, Stop::Paren)),
            ('{', _) => {
                let end = self.matching(i + 1, '{', '}');
                self.expansions(i + 2, Some(end.saturating_sub(1)));
                Some(end)
            }
            _ => None,
        }
    }

    fn expansions(&mut self, mut i: usize, end: Option<usize>) -> (usize, String) {
        let limit = end.unwrap_or(self.s.len());
        let mut text = String::new();
        while i < limit {
            let ch = self.s.c[i];
            if end.is_none() && ch == '"' {
                return (i + 1, text);
            }
            if ch == '\\' {
                if self.at(i + 1) == '\n' {
                    self.line += 1;
                } else {
                    text.push(self.at(i + 1));
                }
                i += 2;
                continue;
            }
            if ch == '\n' {
                self.line += 1;
                text.push(ch);
                i += 1;
                continue;
            }
            if ch == '`' {
                i = self.code(i + 1, Stop::Backtick);
                text.push(' ');
                continue;
            }
            if ch == '$'
                && let Some(j) = self.dollar(i)
            {
                i = j;
                text.push(' ');
                continue;
            }
            text.push(ch);
            i += 1;
        }
        (limit, text)
    }

    fn code(&mut self, mut i: usize, stop: Stop) -> usize {
        let mut depth = 0i32;
        while i < self.s.len() {
            let ch = self.s.c[i];
            if ch == '\n' {
                self.line += 1;
                i = self.heredoc_bodies(i + 1);
                continue;
            }
            if ch == '\\' {
                if self.at(i + 1) == '\n' {
                    self.line += 1;
                }
                i += 2;
                continue;
            }
            if stop == Stop::Backtick && ch == '`' {
                return i + 1;
            }
            if ch == '(' {
                depth += 1;
            }
            if ch == ')' {
                if stop == Stop::Paren && depth == 0 {
                    return i + 1;
                }
                depth -= 1;
            }
            if ch == '\'' {
                let j = self.s.find(i + 1, "'").map_or(self.s.len(), |k| k + 1);
                let body = self.s.slice(i + 1, j.saturating_sub(1));
                let line = self.line;
                self.s.string(body, line, i);
                self.line += self.s.lines(i, j);
                i = j;
                continue;
            }
            if ch == '$' && self.at(i + 1) == '\'' {
                let mut j = i + 2;
                while j < self.s.len() && self.s.c[j] != '\'' {
                    if self.s.c[j] == '\\' {
                        j += 1;
                    }
                    j += 1;
                }
                let body = self.s.slice(i + 2, j);
                let line = self.line;
                self.s.string(body, line, i);
                self.line += self.s.lines(i, j);
                i = (j + 1).min(self.s.len());
                continue;
            }
            if ch == '"' {
                let line = self.line;
                let (j, text) = self.expansions(i + 1, None);
                self.s.string(text, line, i);
                i = j;
                continue;
            }
            if ch == '`' {
                i = self.code(i + 1, Stop::Backtick);
                continue;
            }
            if ch == '$' {
                match self.dollar(i) {
                    Some(j) => i = j,
                    None => i += if self.at(i + 1) == '#' { 2 } else { 1 },
                }
                continue;
            }
            if ch == '#' && (i == 0 || word_start(self.at(i - 1))) {
                let j = self.s.eol(i);
                let line = self.line;
                self.s.comment(i, j, line);
                i = j;
                continue;
            }
            if self.s.starts(i, "<<") && !self.s.starts(i, "<<<") {
                let mut j = i + 2;
                if self.at(j) == '-' {
                    j += 1;
                }
                while self.at(j) == ' ' || self.at(j) == '\t' {
                    j += 1;
                }
                let mut k = j;
                while k < self.s.len()
                    && !self.s.c[k].is_whitespace()
                    && !";&|)<>".contains(self.s.c[k])
                {
                    k += 1;
                }
                let raw = self.s.slice(j, k);
                let word: String = raw
                    .chars()
                    .filter(|c| !matches!(c, '\'' | '"' | '\\'))
                    .collect();
                if !word.is_empty() {
                    let quoted = word.len() != raw.chars().count();
                    self.heredocs.push((word, !quoted));
                }
                i = k;
                continue;
            }
            if ident_start(ch) {
                let mut j = i;
                while j < self.s.len() && (ident_char(self.s.c[j]) || self.s.c[j] == '-') {
                    j += 1;
                }
                let word = self.s.slice(i, j);
                let line = self.line;
                self.s.tok_at(T::Ident, word, line, i);
                i = j;
                continue;
            }
            i += 1;
        }
        i
    }
}

pub(crate) fn shell(text: &str) -> Lexed {
    let s = Src::new(text);
    let start = if s.starts(0, "#!") { s.eol(0) } else { 0 };
    let mut sh = Shell {
        s,
        line: 1,
        heredocs: Vec::new(),
    };
    sh.code(start, Stop::Eof);
    sh.s.done()
}

fn py_prefix(s: &Src, i: usize) -> Option<usize> {
    let mut n = 0;
    while n < 2 && "rRbBuUfF".contains(s.at(i + n)) {
        n += 1;
    }
    (n > 0 && matches!(s.at(i + n), '"' | '\'')).then_some(i + n)
}

const COMPOUND: &[&str] = &[
    "if", "elif", "else", "for", "while", "try", "except", "finally", "with", "def", "class",
    "async", "match", "case",
];

fn starts(t: &[Tok]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut first = true;
    let mut compound = false;
    let mut lambdas = 0;
    for (k, x) in t.iter().enumerate() {
        if first {
            out.push(k);
            compound = x.kind == T::Ident && COMPOUND.contains(&x.text.as_str());
            lambdas = 0;
            first = false;
        }
        if x.kind == T::Newline || (depth == 0 && x.punct(';')) {
            first = true;
            continue;
        }
        if x.punct('(') || x.punct('[') || x.punct('{') {
            depth += 1;
        } else if x.punct(')') || x.punct(']') || x.punct('}') {
            depth -= 1;
        } else if depth == 0 && x.ident("lambda") {
            lambdas += 1;
        } else if depth == 0 && x.punct(':') {
            if lambdas > 0 {
                lambdas -= 1;
            } else if compound {
                compound = false;
                first = true;
            }
        }
    }
    out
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
    for k in starts(t) {
        let mut e = k;
        while t.get(e).is_some_and(|x| x.kind == T::Str) {
            e += 1;
        }
        if e > k
            && t.get(e)
                .is_none_or(|x| x.kind == T::Newline || x.punct(';'))
        {
            docs.push(t[k].line);
        }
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
