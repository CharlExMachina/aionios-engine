use super::{Lexed, Origin, Src, T, block, clike};

const REGEX_AFTER: &str = "(,=:[!&|?{};+-*%<>~^";
const REGEX_WORDS: &[&str] = &[
    "return",
    "typeof",
    "instanceof",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "case",
    "do",
    "else",
    "yield",
    "await",
];
const GLSL_MARKS: &[&str] = &[
    "gl_Position",
    "gl_FragColor",
    "void main",
    "#version",
    "precision highp",
    "precision mediump",
    "precision lowp",
];
const WGSL_MARKS: &[&str] = &["@vertex", "@fragment", "@compute"];

enum Prev {
    Start,
    Punct(char),
    Word(String),
    Value,
}

struct Template {
    line: u32,
    tag: Option<String>,
    text: String,
    last: u32,
}

enum Frame {
    Brace,
    Template(Template),
}

fn ident_char(ch: char) -> bool {
    ch == '_' || ch == '$' || ch.is_alphanumeric()
}

fn piece(s: &Src, i: usize) -> (usize, bool, String) {
    let mut j = i;
    while j < s.len() {
        let ch = s.c[j];
        if ch == '\\' {
            j += 2;
            continue;
        }
        if ch == '`' {
            return (j + 1, true, s.slice(i, j));
        }
        if ch == '$' && s.at(j + 1) == '{' {
            return (j + 2, false, s.slice(i, j));
        }
        j += 1;
    }
    (s.len(), true, s.slice(i, s.len()))
}

fn finish(s: &mut Src, t: Template, origin: Origin) {
    let marked = |marks: &[&str]| marks.iter().any(|m| t.text.contains(m));
    let wgsl = marked(WGSL_MARKS);
    let shader = wgsl || marked(GLSL_MARKS);
    let nested = match t.tag.as_deref() {
        Some("glsl") => Some(false),
        Some("wgsl") => Some(true),
        _ if shader && origin == Origin::Built => Some(wgsl),
        _ => None,
    };
    match nested {
        Some(nested) => s
            .comments
            .extend(clike(&t.text, nested, false, t.line).comments),
        None if shader => s.comments.push(t.line),
        None => {}
    }
}

pub(crate) fn js(text: &str, line0: u32, origin: Origin) -> Lexed {
    let mut s = Src::new(text);
    let mut i = 0;
    let mut line = line0;
    let mut stack: Vec<Frame> = Vec::new();
    let mut prev = Prev::Start;
    if s.starts(0, "#!") {
        i = s.eol(0);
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
        if ch == '#' && s.at(i + 1) == '!' && i > 0 && s.at(i - 1) == '\n' {
            let j = s.eol(i);
            s.comment(i, j, line);
            i = j;
            continue;
        }
        if s.starts(i, "//") {
            let j = s.eol(i);
            s.comment(i, j, line);
            i = j;
            continue;
        }
        if s.starts(i, "/*") {
            let j = block(&s, i, false);
            s.comment(i, j, line);
            line += s.lines(i, j);
            i = j;
            continue;
        }
        if ch == '"' || ch == '\'' {
            let mut j = i + 1;
            while j < s.len() && s.c[j] != ch && s.c[j] != '\n' {
                if s.c[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            let body = s.slice(i + 1, j);
            s.string(body, line, i);
            let end = (j + 1).min(s.len());
            line += s.lines(i, end);
            i = end;
            prev = Prev::Value;
            continue;
        }
        if ch == '`' {
            let tag = match &prev {
                Prev::Word(w) if !REGEX_WORDS.contains(&w.as_str()) => Some(w.clone()),
                _ => None,
            };
            let (j, closed, text) = piece(&s, i + 1);
            s.string(text.clone(), line, i);
            let mut t = Template {
                line,
                tag,
                text,
                last: 0,
            };
            line += s.lines(i, j);
            i = j;
            if closed {
                finish(&mut s, t, origin);
                prev = Prev::Value;
            } else {
                t.text.push('0');
                t.last = line;
                stack.push(Frame::Template(t));
                prev = Prev::Punct('{');
            }
            continue;
        }
        if ch == '{' {
            stack.push(Frame::Brace);
            s.tok(T::Punct, "{".to_string(), line);
            prev = Prev::Punct('{');
            i += 1;
            continue;
        }
        if ch == '}' {
            match stack.pop() {
                Some(Frame::Template(mut t)) => {
                    for _ in t.last..line {
                        t.text.push('\n');
                    }
                    let (j, closed, text) = piece(&s, i + 1);
                    s.string(text.clone(), line, i);
                    t.text.push_str(&text);
                    line += s.lines(i, j);
                    i = j;
                    if closed {
                        finish(&mut s, t, origin);
                        prev = Prev::Value;
                    } else {
                        t.text.push('0');
                        t.last = line;
                        stack.push(Frame::Template(t));
                        prev = Prev::Punct('{');
                    }
                }
                _ => {
                    s.tok(T::Punct, "}".to_string(), line);
                    prev = Prev::Punct('}');
                    i += 1;
                }
            }
            continue;
        }
        if ch == '/' {
            let regex = match &prev {
                Prev::Start => true,
                Prev::Punct(p) => REGEX_AFTER.contains(*p),
                Prev::Word(w) => REGEX_WORDS.contains(&w.as_str()),
                Prev::Value => false,
            };
            if regex {
                let mut j = i + 1;
                let mut class = false;
                let mut ok = false;
                while j < s.len() && s.c[j] != '\n' {
                    let c = s.c[j];
                    if c == '\\' {
                        j += 2;
                        continue;
                    }
                    if c == '[' {
                        class = true;
                    } else if c == ']' {
                        class = false;
                    } else if c == '/' && !class {
                        ok = true;
                        break;
                    }
                    j += 1;
                }
                if ok {
                    j += 1;
                    while j < s.len() && s.c[j].is_alphabetic() {
                        j += 1;
                    }
                    i = j;
                    prev = Prev::Value;
                    continue;
                }
            }
        }
        let fraction = |k: usize| s.at(k) == '.' && s.at(k + 1).is_ascii_digit();
        if ident_char(ch) || (fraction(i) && !matches!(prev, Prev::Value | Prev::Word(_))) {
            let number = ch.is_ascii_digit() || ch == '.';
            let mut j = i;
            while j < s.len() && (ident_char(s.c[j]) || (number && fraction(j))) {
                j += 1;
            }
            let word = s.slice(i, j);
            if number {
                s.tok(T::Num, word, line);
                prev = Prev::Value;
            } else {
                s.tok(T::Ident, word.clone(), line);
                prev = Prev::Word(word);
            }
            i = j;
            continue;
        }
        s.tok(T::Punct, ch.to_string(), line);
        prev = if ch == ')' || ch == ']' {
            Prev::Value
        } else {
            Prev::Punct(ch)
        };
        i += 1;
    }
    s.done()
}
