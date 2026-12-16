use super::{Lexed, Src, T, js};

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
            s.tok(T::Str, body, line);
            let end = (j + 1).min(s.len());
            line += s.lines(i, end);
            i = end;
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

fn script_type(tag: &str) -> bool {
    let lower = tag.to_ascii_lowercase();
    let Some(at) = lower.find("type=") else {
        return true;
    };
    let value: String = lower[at + 5..]
        .trim_start_matches(['"', '\''])
        .chars()
        .take_while(|c| !matches!(c, '"' | '\'' | ' ' | '>'))
        .collect();
    matches!(
        value.as_str(),
        "" | "module" | "text/javascript" | "application/javascript"
    )
}

pub(crate) fn markup(text: &str) -> Lexed {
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
                Some(js(&body, line))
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
        let end = s.eol(i);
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
        let stop = s.eol(j.min(s.len()));
        line += 1;
        i = stop + 1;
    }
    s.done()
}
