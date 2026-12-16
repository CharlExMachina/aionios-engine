pub(crate) struct Word {
    pub(crate) text: String,
    pub(crate) line: u32,
}

pub(crate) fn runs(code: &str) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    let mut line = 1;
    let mut cur = String::new();
    let mut at = 1;
    for ch in code.chars() {
        if ch.is_alphanumeric() {
            if cur.is_empty() {
                at = line;
            }
            cur.push(ch);
        } else if !cur.is_empty() {
            out.push((std::mem::take(&mut cur), at));
        }
        if ch == '\n' {
            line += 1;
        }
    }
    if !cur.is_empty() {
        out.push((cur, at));
    }
    out
}

fn camel(run: &str) -> Vec<String> {
    let c: Vec<char> = run.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    for k in 0..c.len() {
        let split = k > 0
            && c[k].is_uppercase()
            && (c[k - 1].is_lowercase()
                || (c[k - 1].is_uppercase() && c.get(k + 1).is_some_and(|n| n.is_lowercase())));
        if split && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        cur.extend(c[k].to_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub(crate) fn words(code: &str) -> Vec<Word> {
    runs(code)
        .into_iter()
        .flat_map(|(run, line)| camel(&run).into_iter().map(move |text| Word { text, line }))
        .collect()
}

pub(crate) fn bounded(text: &str, needle: &str) -> Vec<u32> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(needle) {
        let start = from + at;
        let end = start + needle.len();
        let before = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        let after = end >= bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if before && after {
            out.push(1 + text[..start].matches('\n').count() as u32);
        }
        from = end;
    }
    out
}
