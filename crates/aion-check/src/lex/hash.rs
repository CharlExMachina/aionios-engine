use super::{Lexed, Src, T, Word, ident_char, ident_start};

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

const RESERVED: [&str; 10] = [
    "!", "{", "do", "then", "else", "elif", "if", "while", "until", "time",
];
const SHELLS: [&str; 2] = ["sh", "bash"];

fn assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        let name = name.strip_suffix('+').unwrap_or(name);
        name.chars().next().is_some_and(ident_start) && name.chars().all(ident_char)
    })
}

#[derive(Default)]
struct Simple {
    expect: bool,
    shell: bool,
    runs: bool,
}

impl Simple {
    fn fresh() -> Simple {
        Simple {
            expect: true,
            ..Simple::default()
        }
    }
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
    cmd: Simple,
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

    fn word(&mut self, i: usize) {
        let mut j = i;
        while j < self.s.len() && !word_start(self.s.c[j]) {
            j += 1;
        }
        let text = self.s.slice(i, j);
        let command = self.cmd.expect && !RESERVED.contains(&text.as_str()) && !assignment(&text);
        if command {
            let name = text.rsplit('/').next().unwrap_or_default();
            self.cmd = Simple {
                expect: false,
                shell: SHELLS.contains(&name),
                runs: name == "eval",
            };
        } else if self.cmd.shell
            && text.starts_with('-')
            && !text.starts_with("--")
            && text.contains('c')
        {
            self.cmd.runs = true;
        }
        let line = self.line;
        self.s.words.push(Word {
            text,
            line,
            command,
        });
    }

    fn nested(&mut self, body: &str, line: u32) {
        if self.cmd.runs {
            let inner = shell_from(body, line, false);
            self.s.words.extend(inner.words);
        }
    }

    fn code(&mut self, i: usize, stop: Stop) -> usize {
        let outer = std::mem::replace(&mut self.cmd, Simple::fresh());
        let end = self.segment(i, stop);
        self.cmd = outer;
        end
    }

    fn segment(&mut self, mut i: usize, stop: Stop) -> usize {
        let start = i;
        let mut depth = 0i32;
        while i < self.s.len() {
            let ch = self.s.c[i];
            if ch == '\n' {
                self.line += 1;
                self.cmd = Simple::fresh();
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
            if !ch.is_whitespace()
                && !"#`;&|()<>".contains(ch)
                && (i == start || word_start(self.at(i - 1)))
            {
                self.word(i);
            }
            if ";&|()".contains(ch) {
                self.cmd = Simple::fresh();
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
                self.nested(&body, line);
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
                self.nested(&body, line);
                self.s.string(body, line, i);
                self.line += self.s.lines(i, j);
                i = (j + 1).min(self.s.len());
                continue;
            }
            if ch == '"' {
                let line = self.line;
                let (j, text) = self.expansions(i + 1, None);
                self.nested(&text, line);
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
            let option = ch == '-'
                && (i == 0 || word_start(self.at(i - 1)))
                && (self.at(i + 1) == '-' || ident_start(self.at(i + 1)));
            if option || ident_start(ch) {
                let mut j = i;
                while self.at(j) == '-' {
                    j += 1;
                }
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

fn shell_from(text: &str, line: u32, shebang: bool) -> Lexed {
    let s = Src::new(text);
    let start = if shebang && s.starts(0, "#!") {
        s.eol(0)
    } else {
        0
    };
    let mut sh = Shell {
        s,
        line,
        heredocs: Vec::new(),
        cmd: Simple::default(),
    };
    sh.code(start, Stop::Eof);
    sh.s.done()
}

pub(crate) fn shell(text: &str) -> Lexed {
    shell_from(text, 1, true)
}

fn scalar_end(s: &Src, i: usize, quote: char) -> usize {
    let mut j = i + 1;
    while j < s.len() {
        let ch = s.c[j];
        if quote == '"' && ch == '\\' {
            j += 2;
            continue;
        }
        if ch == quote {
            if quote == '\'' && s.at(j + 1) == '\'' {
                j += 2;
                continue;
            }
            return j + 1;
        }
        j += 1;
    }
    s.len()
}

fn block_indicator(word: &str) -> bool {
    let mut chars = word.chars();
    if !matches!(chars.next(), Some('|' | '>')) {
        return false;
    }
    let chomp = |c: &char| matches!(c, '+' | '-');
    let width = |c: &char| matches!(c, '1'..='9');
    match chars.collect::<Vec<char>>().as_slice() {
        [] => true,
        [a] => chomp(a) || width(a),
        [a, b] => (chomp(a) && width(b)) || (width(a) && chomp(b)),
        _ => false,
    }
}

fn block_key(head: &str) -> Option<(String, usize)> {
    let head = head.trim_end();
    let (rest, word) = head.rsplit_once([' ', '\t']).unwrap_or(("", head));
    if !block_indicator(word) {
        return None;
    }
    let mut col = head.len() - head.trim_start().len();
    let mut rest = rest.trim_start();
    let mut indent = col;
    while let Some(r) = rest.strip_prefix('-')
        && (r.is_empty() || r.starts_with([' ', '\t']))
    {
        indent = col;
        let t = r.trim_start();
        col += 1 + r.len() - t.len();
        rest = t;
    }
    if rest.is_empty() {
        return Some((String::new(), indent));
    }
    let key = rest.strip_suffix(':')?.trim_end();
    Some((key.trim_matches(['"', '\'']).to_string(), col))
}

fn quote(ch: char) -> bool {
    ch == '"' || ch == '\''
}

fn lead(row: &str) -> usize {
    row.chars().take_while(|&c| c == ' ').count()
}

fn deeper(s: &Src, from: usize, indent: usize) -> (usize, u32, usize) {
    let (mut next, mut b, mut rows) = (from, from, 0);
    while next < s.len() {
        let end = s.eol(next);
        let row = s.slice(next, end);
        if !row.trim().is_empty() && lead(&row) <= indent {
            break;
        }
        b = end;
        rows += 1;
        next = (end + 1).min(s.len());
    }
    (b, rows, next)
}

type Text = Vec<(char, Option<usize>)>;

fn source(s: &Src, a: usize, b: usize) -> Text {
    (a..b.min(s.len())).map(|k| (s.c[k], Some(k))).collect()
}

fn pad(s: &Src, a: usize) -> Text {
    let start = s.c[..a]
        .iter()
        .rposition(|&c| c == '\n')
        .map_or(0, |k| k + 1);
    vec![(' ', None); a - start]
}

fn unquote(s: &Src, a: usize) -> Text {
    let q = s.c[a];
    let end = scalar_end(s, a, q);
    let close = if end > a + 1 && s.at(end - 1) == q {
        end - 1
    } else {
        end
    };
    let mut out = pad(s, a + 1);
    let mut k = a + 1;
    while k < close {
        let ch = s.c[k];
        if q == '"' && ch == '\\' {
            let e = s.at(k + 1);
            out.push(if matches!(e, '"' | '\\' | '/' | '\n') {
                (e, Some(k + 1))
            } else {
                (' ', None)
            });
            k += 2;
        } else if q == '\'' && ch == '\'' {
            out.push((ch, Some(k + 1)));
            k += 2;
        } else {
            out.push((ch, Some(k)));
            k += 1;
        }
    }
    out
}

fn run_shell(s: &mut Src, text: &Text, line: u32) {
    let code: String = text.iter().map(|&(c, _)| c).collect();
    let inner = shell_from(&code, line, false);
    s.comments.extend(inner.comments);
    s.tokens.extend(inner.tokens);
    s.words.extend(inner.words);
    for (&(c, at), new) in text.iter().zip(inner.code.chars()) {
        if let Some(k) = at
            && c != new
        {
            s.blank(k, k + 1);
        }
    }
}

pub(crate) fn yaml(text: &str) -> Lexed {
    let mut s = Src::new(text);
    let mut i = 0;
    let mut line = 1;
    let mut flow = 0u32;
    let mut carry: Option<usize> = None;
    while i < s.len() {
        let start = i;
        let row = s.slice(start, s.eol(start));
        if row.trim().is_empty() {
            line += 1;
            i = s.eol(start) + 1;
            continue;
        }
        let mut run = carry.take().filter(|&col| lead(&row) > col);
        let mut fresh = true;
        let mut last = i;
        let mut scalar: Option<(usize, u32)> = None;
        while i < s.len() && s.c[i] != '\n' {
            let ch = s.c[i];
            if ch == ' ' || ch == '\t' {
                i += 1;
                continue;
            }
            if ch == '#' && (i == start || matches!(s.c[i - 1], ' ' | '\t')) {
                let j = s.eol(i);
                s.comment(i, j, line);
                i = j;
                break;
            }
            if fresh && quote(ch) {
                let j = scalar_end(&s, i, ch);
                scalar = Some((i, line));
                line += s.lines(i, j);
                i = j;
                last = j;
                fresh = false;
                continue;
            }
            let next = s.at(i + 1);
            let gap = next == '\0' || next.is_whitespace() || (flow > 0 && ",]}".contains(next));
            if gap && ch == ':' {
                if let Some((a, at)) = scalar.take() {
                    let key = s.slice(a, i);
                    let key = key.trim().trim_matches(['"', '\'']);
                    run = (flow == 0 && key == "run").then_some(a - start);
                    s.tok_at(T::Key, key.to_string(), at, a);
                }
                fresh = true;
            } else if gap && fresh && (ch == '-' || ch == '?') {
                fresh = true;
            } else if fresh && (ch == '[' || ch == '{') {
                flow += 1;
            } else if flow > 0 && ch == ',' {
                fresh = true;
            } else if flow > 0 && (ch == ']' || ch == '}') {
                flow -= 1;
                fresh = false;
            } else {
                if fresh {
                    scalar = Some((i, line));
                }
                fresh = false;
            }
            i += 1;
            last = i;
        }
        let mut next = (i + 1).min(s.len());
        let block = if flow == 0 {
            block_key(&s.slice(start, last))
        } else {
            None
        };
        if let Some((key, indent)) = block {
            let (b, rows, after) = deeper(&s, next, indent);
            if key == "run" && rows > 0 {
                let text = source(&s, next, b);
                run_shell(&mut s, &text, line + 1);
            }
            line += rows;
            next = after;
        } else if let Some(col) = run.filter(|_| flow == 0) {
            match scalar {
                Some((a, at)) if quote(s.c[a]) => {
                    let text = unquote(&s, a);
                    run_shell(&mut s, &text, at);
                }
                Some((a, at)) => {
                    let (b, rows, after) = deeper(&s, next, col);
                    let mut text = pad(&s, a);
                    text.extend(source(&s, a, last));
                    if rows > 0 {
                        text.extend(source(&s, s.eol(last), b));
                    }
                    run_shell(&mut s, &text, at);
                    line += rows;
                    next = after;
                }
                None => carry = Some(col),
            }
        }
        line += 1;
        i = next;
    }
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
