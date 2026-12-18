use crate::files::{Kind, Tree};
use crate::lex::{T, Tok, shell};
use crate::{Finding, Rule, json, policy};

fn named(x: &Tok, list: &[&str]) -> bool {
    x.kind == T::Ident && list.contains(&x.text.as_str())
}

fn colons(t: &[Tok], k: usize) -> bool {
    t.get(k).is_some_and(|x| x.punct(':')) && t.get(k + 1).is_some_and(|x| x.punct(':'))
}

fn opens(x: &Tok) -> bool {
    x.punct('(') || x.punct('[') || x.punct('{')
}

fn partners(t: &[Tok]) -> Vec<usize> {
    let mut out: Vec<usize> = (0..t.len()).collect();
    let mut stack = Vec::new();
    for (k, x) in t.iter().enumerate() {
        if opens(x) {
            stack.push(k);
        } else if (x.punct(')') || x.punct(']') || x.punct('}'))
            && let Some(open) = stack.pop()
        {
            out[open] = k;
            out[k] = open;
        }
    }
    out
}

fn arguments(t: &[Tok], open: usize, end: usize) -> usize {
    let mut depth = 0i32;
    let mut count = 0;
    let mut pending = false;
    for x in &t[open + 1..end.min(t.len())] {
        if opens(x) {
            depth += 1;
        } else if x.punct(')') || x.punct(']') || x.punct('}') {
            depth -= 1;
        } else if depth == 0 && x.punct(',') {
            count += usize::from(pending);
            pending = false;
            continue;
        }
        pending = true;
    }
    count + usize::from(pending)
}

fn rust_call(t: &[Tok], pairs: &[usize], k: usize) -> bool {
    let called = t.get(k + 1).is_some_and(|n| n.punct('('));
    if named(&t[k], policy::WAIT_CALLS) {
        return called || (k >= 2 && colons(t, k - 2));
    }
    t[k].ident(policy::WAIT_FOR) && called && arguments(t, k + 1, pairs[k + 1]) >= 2
}

fn clock(t: &[Tok], j: usize) -> bool {
    let now = named(&t[j], policy::CLOCKS)
        && colons(t, j + 1)
        && t.get(j + 3).is_some_and(|x| x.ident(policy::CLOCK_NOW));
    let elapsed = t[j].ident(policy::ELAPSED)
        && j > 0
        && (t[j - 1].punct('.') || t[j - 1].punct(':'))
        && t.get(j + 1).is_some_and(|x| x.punct('('));
    now || elapsed
}

fn loops(t: &[Tok], pairs: &[usize]) -> Vec<bool> {
    let mut mask = vec![false; t.len()];
    for k in 0..t.len() {
        let x = &t[k];
        if !(x.ident("loop") || x.ident("while") || x.ident("for")) {
            continue;
        }
        let mut depth = 0i32;
        let mut ranged = false;
        let mut body = None;
        for (j, y) in t.iter().enumerate().skip(k + 1) {
            if y.punct('(') || y.punct('[') {
                depth += 1;
            } else if y.punct(')') || y.punct(']') {
                depth -= 1;
            } else if depth == 0 && y.ident("in") {
                ranged = true;
            } else if depth == 0 && (y.punct('{') || y.punct(';')) {
                body = y.punct('{').then_some(j);
                break;
            }
        }
        if let Some(open) = body
            && (ranged || !x.ident("for"))
        {
            for slot in &mut mask[k..=pairs[open].max(open)] {
                *slot = true;
            }
        }
    }
    mask
}

fn comparison(t: &[Tok], k: usize) -> bool {
    let prev = k.checked_sub(1).map(|p| &t[p]);
    let next = t.get(k + 1);
    if t[k].punct('<') {
        !prev.is_some_and(|p| p.punct('<') || p.punct(':'))
            && !next.is_some_and(|n| n.punct('<') || n.punct('-'))
    } else if t[k].punct('>') {
        !prev.is_some_and(|p| p.punct('>') || p.punct('-') || p.punct('='))
            && !next.is_some_and(|n| n.punct('>'))
    } else {
        false
    }
}

fn value(x: &Tok) -> bool {
    matches!(x.kind, T::Ident | T::Num | T::Str | T::Char)
}

fn before(t: &[Tok], pairs: &[usize], k: usize) -> usize {
    let mut j = k;
    while let Some(p) = j.checked_sub(1) {
        let x = &t[p];
        if x.punct(')') || x.punct(']') {
            j = pairs[p];
        } else if x.punct('?') || x.punct('!') {
            j = p;
        } else if value(x) {
            j = p;
            if p >= 1 && (t[p - 1].punct('.') || t[p - 1].ident("as")) {
                j = p - 1;
            } else if p >= 2 && colons(t, p - 2) {
                j = p - 2;
            } else {
                break;
            }
        } else {
            break;
        }
    }
    j
}

fn after(t: &[Tok], pairs: &[usize], k: usize) -> usize {
    let mut j = k + 1;
    if t.get(j).is_some_and(|x| x.punct('=')) {
        j += 1;
    }
    while t
        .get(j)
        .is_some_and(|x| x.punct('!') || x.punct('-') || x.punct('*') || x.punct('&'))
    {
        j += 1;
    }
    while let Some(x) = t.get(j) {
        if x.punct('(') || x.punct('[') {
            j = pairs[j] + 1;
        } else if value(x) {
            j += 1;
        } else {
            break;
        }
        while let Some(y) = t.get(j) {
            if y.punct('?') || y.punct('!') {
                j += 1;
            } else if y.punct('(') || y.punct('[') {
                j = pairs[j] + 1;
            } else {
                break;
            }
        }
        if t.get(j).is_some_and(|y| y.punct('.') || y.ident("as")) {
            j += 1;
        } else if colons(t, j) {
            j += 2;
        } else {
            break;
        }
    }
    j
}

fn deadline(t: &[Tok], pairs: &[usize], k: usize) -> bool {
    comparison(t, k)
        && ((before(t, pairs, k)..k).any(|j| clock(t, j))
            || (k + 1..after(t, pairs, k).min(t.len())).any(|j| clock(t, j)))
}

fn rust(t: &[Tok]) -> Vec<u32> {
    let pairs = partners(t);
    let looped = loops(t, &pairs);
    (0..t.len())
        .filter(|&k| rust_call(t, &pairs, k) || (looped[k] && deadline(t, &pairs, k)))
        .map(|k| t[k].line)
        .collect()
}

fn js(t: &[Tok]) -> Vec<u32> {
    let option = |k: usize| {
        let x = &t[k];
        (x.kind == T::Ident || x.kind == T::Str)
            && x.text == policy::TIMEOUT_OPTION
            && t.get(k + 1).is_some_and(|c| c.punct(':'))
            && t.get(k + 2)
                .is_some_and(|n| n.kind == T::Num && n.text != "0")
    };
    (0..t.len())
        .filter(|&k| named(&t[k], policy::JS_WAITS) || option(k))
        .map(|k| t[k].line)
        .collect()
}

fn commands(t: &[Tok]) -> Vec<u32> {
    t.iter()
        .filter(|x| {
            named(x, policy::SHELL_WAITS)
                || (x.kind == T::Str && !commands(&shell(&x.text).tokens).is_empty())
        })
        .map(|x| x.line)
        .collect()
}

pub(crate) fn check(tree: &Tree, out: &mut Vec<Finding>) {
    if !policy::WAIT_REPOS.contains(&tree.repo) {
        return;
    }
    for u in &tree.units {
        let t = &u.lexed.tokens;
        let lines = match u.kind {
            Kind::Rust => rust(t),
            Kind::Js | Kind::Markup => js(t),
            Kind::Shell | Kind::Yaml => commands(t),
            Kind::Json if u.name() == "package.json" => json::parse(&u.bytes)
                .ok()
                .and_then(|p| match p.value.get("scripts") {
                    Some(json::Value::Obj(scripts)) => Some(
                        scripts
                            .iter()
                            .filter_map(|(_, v)| v.str())
                            .filter(|(text, _)| !commands(&shell(text).tokens).is_empty())
                            .map(|(_, line)| line)
                            .collect(),
                    ),
                    _ => None,
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        for line in lines {
            out.push(Finding::new(Rule::Wait, &u.path, line));
        }
    }
}
