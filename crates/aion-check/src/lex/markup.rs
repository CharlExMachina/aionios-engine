use super::{Lexed, Origin, Src, T, ident_char, js};

pub(crate) fn css(text: &str, line0: u32) -> Lexed {
    let mut s = Src::new(text);
    let mut i = 0;
    let mut line = line0;
    while i < s.len() {
        let ch = s.c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if s.starts(i, "/*") {
            let j = s.find(i + 2, "*/").map_or(s.len(), |k| k + 2);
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
            continue;
        }
        if ident_char(ch) || ch == '-' {
            let mut j = i;
            while j < s.len() && (ident_char(s.c[j]) || s.c[j] == '-') {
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

fn lower_starts(s: &Src, i: usize, p: &str) -> bool {
    p.chars()
        .enumerate()
        .all(|(k, ch)| s.at(i + k).to_ascii_lowercase() == ch)
}

const JS_TYPES: &[&str] = &[
    "",
    "module",
    "application/ecmascript",
    "application/javascript",
    "application/x-ecmascript",
    "application/x-javascript",
    "text/ecmascript",
    "text/javascript",
    "text/javascript1.0",
    "text/javascript1.1",
    "text/javascript1.2",
    "text/javascript1.3",
    "text/javascript1.4",
    "text/javascript1.5",
    "text/jscript",
    "text/livescript",
    "text/x-ecmascript",
    "text/x-javascript",
];

fn script_type(tag: &str) -> bool {
    let lower = tag.to_ascii_lowercase();
    let Some(at) = lower.find("type=") else {
        return true;
    };
    let rest = &lower[at + 5..];
    let value = match rest.chars().next() {
        Some(q @ ('"' | '\'')) => rest[1..].split(q).next().unwrap_or(""),
        _ => rest.split([' ', '>']).next().unwrap_or(""),
    };
    let essence = value.split(';').next().unwrap_or("").trim();
    JS_TYPES.contains(&essence)
}

pub(crate) fn markup(text: &str, origin: Origin) -> Lexed {
    let mut s = Src::new(text);
    let mut i = 0;
    let mut line = 1;
    while i < s.len() {
        let ch = s.c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if s.starts(i, "<!--") {
            let j = s.find(i + 4, "-->").map_or(s.len(), |k| k + 3);
            s.comment(i, j, line);
            line += s.lines(i, j);
            i = j;
            continue;
        }
        if s.starts(i, "<![CDATA[") {
            let j = s.find(i, "]]>").map_or(s.len(), |k| k + 3);
            line += s.lines(i, j);
            i = j;
            continue;
        }
        let tag = if lower_starts(&s, i, "<script") {
            "script"
        } else if lower_starts(&s, i, "<style") {
            "style"
        } else {
            ""
        };
        let after = s.at(i + 1 + tag.len());
        if !tag.is_empty() && (after == '>' || after.is_whitespace()) {
            let gt = s.find(i, ">").map_or(s.len(), |k| k + 1);
            let head = s.slice(i, gt);
            line += s.lines(i, gt);
            let close = format!("</{tag}");
            let end = (gt..s.len())
                .find(|&k| lower_starts(&s, k, &close))
                .unwrap_or(s.len());
            let body = s.slice(gt, end);
            let inner = if tag == "style" {
                Some(css(&body, line))
            } else if script_type(&head) {
                Some(js(&body, line, origin))
            } else {
                None
            };
            if let Some(inner) = inner {
                s.comments.extend(inner.comments);
                s.tokens.extend(inner.tokens);
                s.splice(gt, &inner.code);
            }
            line += s.lines(gt, end);
            i = end;
            continue;
        }
        i += 1;
    }
    s.done()
}

fn fence(line: &str) -> Option<(char, usize)> {
    let t = line.trim_start();
    if line.len() - t.len() > 3 {
        return None;
    }
    let ch = t.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let n = t.chars().take_while(|&c| c == ch).count();
    (n >= 3).then_some((ch, n))
}

fn link_target(raw: &str) -> String {
    let t = raw.trim();
    if let Some(rest) = t.strip_prefix('<') {
        return rest.split('>').next().unwrap_or("").to_string();
    }
    t.split_whitespace().next().unwrap_or("").to_string()
}

pub(crate) fn markdown(text: &str) -> Lexed {
    let mut s = Src::new(text);
    let mut open: Option<(char, usize)> = None;
    let mut i = 0;
    let mut line = 1;
    while i < s.len() {
        let mut end = s.eol(i);
        let row = s.slice(i, end);
        if let Some((ch, n)) = open {
            if fence(&row).is_some_and(|(c, m)| c == ch && m >= n) {
                open = None;
            }
            i = end + 1;
            line += 1;
            continue;
        }
        if let Some(f) = fence(&row) {
            open = Some(f);
            i = end + 1;
            line += 1;
            continue;
        }
        let t = row.trim_start();
        if t.starts_with('[')
            && let Some(close) = t.find("]:")
            && !t[..close].contains(']')
        {
            let target = link_target(&t[close + 2..]);
            s.links.push((target, line));
        }
        let mut j = i;
        while j < end {
            let ch = s.c[j];
            if ch == '`' {
                let mut n = 0;
                while s.at(j + n) == '`' {
                    n += 1;
                }
                let ticks: String = "`".repeat(n);
                match s.find(j + n, &ticks) {
                    Some(k) => {
                        line += s.lines(j, k);
                        j = k + n;
                        end = end.max(s.eol(j));
                    }
                    None => j += n,
                }
                continue;
            }
            if s.starts(j, "<!--") {
                let k = s.find(j + 4, "-->").map_or(s.len(), |k| k + 3);
                s.comment(j, k, line);
                line += s.lines(j, k);
                j = k;
                end = end.max(s.eol(j));
                continue;
            }
            if s.starts(j, "](") {
                let k = s.find(j + 2, ")").unwrap_or(end);
                let target = link_target(&s.slice(j + 2, k));
                s.links.push((target, line));
                j = k;
                continue;
            }
            j += 1;
        }
        line += 1;
        i = end + 1;
    }
    s.done()
}
