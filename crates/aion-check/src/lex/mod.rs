mod hash;
mod js;
mod markup;
mod rust;

pub(crate) use hash::{dockerfile, gitfile, shell, text, toml, yaml};
pub(crate) use js::js;
pub(crate) use markup::{css, markdown, markup};
pub(crate) use rust::rust;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    Source,
    Built,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum T {
    Ident,
    Key,
    Str,
    Char,
    Life,
    Num,
    Punct,
    Newline,
}

#[derive(Clone, Debug)]
pub(crate) struct Tok {
    pub(crate) kind: T,
    pub(crate) text: String,
    pub(crate) line: u32,
    pub(crate) col: u32,
}

impl Tok {
    pub(crate) fn is(&self, kind: T, text: &str) -> bool {
        self.kind == kind && self.text == text
    }

    pub(crate) fn punct(&self, ch: char) -> bool {
        self.kind == T::Punct && self.text.len() == ch.len_utf8() && self.text.starts_with(ch)
    }

    pub(crate) fn ident(&self, text: &str) -> bool {
        self.is(T::Ident, text)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Word {
    pub(crate) text: String,
    pub(crate) line: u32,
    pub(crate) command: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Doc {
    pub(crate) line: u32,
    pub(crate) text: String,
    pub(crate) next: usize,
    pub(crate) own_line: bool,
}

#[derive(Default)]
pub(crate) struct Lexed {
    pub(crate) comments: Vec<u32>,
    pub(crate) docs: Vec<Doc>,
    pub(crate) tokens: Vec<Tok>,
    pub(crate) code: String,
    pub(crate) links: Vec<(String, u32)>,
    pub(crate) words: Vec<Word>,
}

pub(crate) struct Src {
    pub(crate) c: Vec<char>,
    cols: Vec<u32>,
    code: Vec<char>,
    pub(crate) comments: Vec<u32>,
    pub(crate) docs: Vec<Doc>,
    pub(crate) tokens: Vec<Tok>,
    pub(crate) links: Vec<(String, u32)>,
    pub(crate) words: Vec<Word>,
}

impl Src {
    pub(crate) fn new(text: &str) -> Src {
        let c: Vec<char> = text.chars().collect();
        let mut cols = Vec::with_capacity(c.len() + 1);
        let mut col = 1u32;
        for &ch in &c {
            cols.push(col);
            col = if ch == '\n' {
                1
            } else {
                col + ch.len_utf8() as u32
            };
        }
        cols.push(col);
        Src {
            code: c.clone(),
            cols,
            c,
            comments: Vec::new(),
            docs: Vec::new(),
            tokens: Vec::new(),
            links: Vec::new(),
            words: Vec::new(),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.c.len()
    }

    pub(crate) fn at(&self, i: usize) -> char {
        self.c.get(i).copied().unwrap_or('\0')
    }

    pub(crate) fn col(&self, i: usize) -> u32 {
        self.cols[i.min(self.c.len())]
    }

    pub(crate) fn starts(&self, i: usize, p: &str) -> bool {
        p.chars().enumerate().all(|(k, ch)| self.at(i + k) == ch)
    }

    pub(crate) fn eol(&self, i: usize) -> usize {
        let mut j = i;
        while j < self.len() && self.c[j] != '\n' {
            j += 1;
        }
        j
    }

    pub(crate) fn find(&self, i: usize, p: &str) -> Option<usize> {
        (i..self.len()).find(|&j| self.starts(j, p))
    }

    pub(crate) fn lines(&self, a: usize, b: usize) -> u32 {
        let end = b.min(self.len());
        if a >= end {
            return 0;
        }
        self.c[a..end].iter().filter(|&&ch| ch == '\n').count() as u32
    }

    pub(crate) fn slice(&self, a: usize, b: usize) -> String {
        let end = b.min(self.len());
        if a >= end {
            return String::new();
        }
        self.c[a..end].iter().collect()
    }

    pub(crate) fn comment(&mut self, a: usize, b: usize, line: u32) {
        self.comments.push(line);
        self.blank(a, b);
    }

    pub(crate) fn blank(&mut self, a: usize, b: usize) {
        let end = b.min(self.len());
        for k in a..end {
            if self.code[k] != '\n' {
                self.code[k] = ' ';
            }
        }
    }

    pub(crate) fn splice(&mut self, a: usize, code: &str) {
        for (k, ch) in code.chars().enumerate() {
            if let Some(slot) = self.code.get_mut(a + k) {
                *slot = ch;
            }
        }
    }

    pub(crate) fn tok(&mut self, kind: T, text: String, line: u32) {
        self.tokens.push(Tok {
            kind,
            text,
            line,
            col: 0,
        });
    }

    pub(crate) fn tok_at(&mut self, kind: T, text: String, line: u32, at: usize) {
        let col = self.col(at);
        self.tokens.push(Tok {
            kind,
            text,
            line,
            col,
        });
    }

    pub(crate) fn string(&mut self, text: String, line: u32, at: usize) {
        self.tok_at(T::Str, text, line, at);
    }

    pub(crate) fn done(self) -> Lexed {
        Lexed {
            comments: self.comments,
            docs: self.docs,
            tokens: self.tokens,
            code: self.code.into_iter().collect(),
            links: self.links,
            words: self.words,
        }
    }
}

pub(crate) fn ident_start(ch: char) -> bool {
    ch == '_' || ch.is_alphabetic()
}

pub(crate) fn ident_char(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

pub(crate) fn quoted(s: &Src, start: usize, q: char) -> (usize, String) {
    let mut j = start;
    while j < s.len() && s.c[j] != q {
        if s.c[j] == '\\' {
            j += 1;
        }
        j += 1;
    }
    let body = s.slice(start, j);
    ((j + 1).min(s.len()), body)
}

pub(crate) fn block(s: &Src, i: usize, nested: bool) -> usize {
    let mut depth = 1;
    let mut j = i + 2;
    while j < s.len() && depth > 0 {
        if nested && s.starts(j, "/*") {
            depth += 1;
            j += 2;
        } else if s.starts(j, "*/") {
            depth -= 1;
            j += 2;
        } else {
            j += 1;
        }
    }
    j.min(s.len())
}

pub(crate) fn clike(text: &str, nested: bool, strings: bool, line0: u32) -> Lexed {
    let mut s = Src::new(text);
    let mut i = 0;
    let mut line = line0;
    let mut start = true;
    while i < s.len() {
        let ch = s.c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
            start = true;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if strings && start && ch == '#' {
            let j = s.eol(i);
            let directive = s.slice(i + 1, j);
            let rest = directive.trim_start();
            if let Some(after) = rest.strip_prefix("include")
                && after.trim_start().starts_with('<')
            {
                let open = s.find(i, "<").unwrap_or(j);
                i = s.find(open, ">").map_or(j, |k| k + 1).min(j);
                start = false;
                continue;
            }
        }
        start = false;
        if s.starts(i, "//") {
            let mut j = s.eol(i);
            while strings && j > i && s.at(j - 1) == '\\' && j < s.len() {
                j = s.eol(j + 1);
            }
            s.comment(i, j, line);
            line += s.lines(i, j);
            i = j;
            continue;
        }
        if s.starts(i, "/*") {
            let j = block(&s, i, nested);
            s.comment(i, j, line);
            line += s.lines(i, j);
            i = j;
            continue;
        }
        if strings && (ch == '"' || ch == '\'') {
            let (j, body) = quoted(&s, i + 1, ch);
            s.string(body, line, i);
            line += s.lines(i, j);
            i = j;
            continue;
        }
        if ident_start(ch) {
            let mut j = i;
            while j < s.len() && ident_char(s.c[j]) {
                j += 1;
            }
            let word = s.slice(i, j);
            s.tok_at(T::Ident, word, line, i);
            i = j;
            continue;
        }
        i += 1;
    }
    s.done()
}
