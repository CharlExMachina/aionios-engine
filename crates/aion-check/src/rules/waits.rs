use crate::files::{Kind, Tree};
use crate::lex::{T, Tok, Word, shell};
use crate::{Finding, Rule, json, policy};

const KEYWORDS: [&str; 12] = [
    "if", "while", "match", "return", "let", "else", "in", "for", "loop", "break", "continue",
    "move",
];

fn colons(t: &[Tok], k: usize) -> bool {
    t.get(k).is_some_and(|x| x.punct(':')) && t.get(k + 1).is_some_and(|x| x.punct(':'))
}

fn partners(t: &[Tok]) -> Vec<usize> {
    let mut out: Vec<usize> = (0..t.len()).collect();
    let mut stack = Vec::new();
    for (k, x) in t.iter().enumerate() {
        if x.punct('(') || x.punct('[') || x.punct('{') {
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

fn prefixed(name: &str, list: &[&str]) -> bool {
    list.iter().any(|w| name.starts_with(w))
}

fn parent<'a>(t: &'a [Tok], pairs: &[usize], k: usize) -> Option<&'a str> {
    if k >= 2 && colons(t, k - 2) {
        return t.get(k.checked_sub(3)?).map(|x| x.text.as_str());
    }
    let mut j = k.checked_sub(1)?;
    while t[j].punct(',') || t[j].kind == T::Ident {
        j = j.checked_sub(1)?;
    }
    (t[j].punct('{') && pairs[j] > k && j >= 2 && colons(t, j - 2))
        .then(|| t.get(j.checked_sub(3)?).map(|x| x.text.as_str()))
        .flatten()
}

fn call(t: &[Tok], pairs: &[usize], k: usize) -> bool {
    let x = &t[k];
    if x.kind != T::Ident {
        return false;
    }
    let path = parent(t, pairs, k).is_some_and(|p| {
        policy::WAIT_PATHS
            .iter()
            .any(|(module, names)| p == *module && names.contains(&x.text.as_str()))
    });
    let method = prefixed(&x.text, policy::WAIT_METHODS)
        && (t.get(k + 1).is_some_and(|n| n.punct('(')) || (k >= 2 && colons(t, k - 2)));
    path || method
}

struct Local {
    name: String,
    from: usize,
    to: usize,
}

fn scope_end(t: &[Tok], pairs: &[usize], k: usize) -> usize {
    let mut p = k;
    while p > 0 {
        p -= 1;
        if t[p].punct('}') {
            p = pairs[p];
        } else if t[p].punct('{') {
            return pairs[p];
        }
    }
    t.len()
}

fn statement_end(t: &[Tok], pairs: &[usize], k: usize) -> usize {
    let mut j = k;
    while let Some(x) = t.get(j) {
        if x.punct('(') || x.punct('[') || x.punct('{') {
            j = pairs[j].max(j) + 1;
        } else if x.punct(';') || x.punct(')') || x.punct(']') || x.punct('}') {
            break;
        } else {
            j += 1;
        }
    }
    j
}

fn uses(t: &[Tok], locals: &[Local], j: usize) -> bool {
    let x = &t[j];
    x.kind == T::Ident
        && !(j > 0 && (t[j - 1].punct('.') || t[j - 1].punct(':')))
        && !t.get(j + 1).is_some_and(|n| n.punct('(') || n.punct(':'))
        && locals
            .iter()
            .any(|l| l.name == x.text && l.from < j && j < l.to)
}

fn valued(
    t: &[Tok],
    pairs: &[usize],
    from: usize,
    end: usize,
    reads: impl Fn(usize) -> bool,
) -> bool {
    let mut j = from;
    let mut read = false;
    while j < end {
        let x = &t[j];
        if (x.punct('(') || x.punct('[')) && pairs[j] != j {
            j = pairs[j] + 1;
            continue;
        }
        let operand =
            (x.kind == T::Ident && !KEYWORDS.contains(&x.text.as_str())) || x.kind == T::Num;
        if !operand
            && ![':', '.', '+', '-', '*', '/', '%', '?']
                .iter()
                .any(|&c| x.punct(c))
        {
            return false;
        }
        read |= reads(j);
        j += 1;
    }
    read
}

fn bound(t: &[Tok], pairs: &[usize], reads: impl Fn(usize, &[Local]) -> bool) -> Vec<Local> {
    let mut out: Vec<Local> = Vec::new();
    for k in 0..t.len() {
        if !t[k].ident("let") {
            continue;
        }
        let at = k + 1 + usize::from(t.get(k + 1).is_some_and(|x| x.ident("mut")));
        let Some(name) = t.get(at).filter(|x| x.kind == T::Ident) else {
            continue;
        };
        let end = statement_end(t, pairs, at);
        let to = scope_end(t, pairs, k);
        let tainted = (at..end)
            .find(|&j| {
                t[j].punct('=')
                    && !t.get(j + 1).is_some_and(|n| n.punct('=') || n.punct('>'))
                    && !t[j - 1].punct('=')
            })
            .is_some_and(|eq| valued(t, pairs, eq + 1, end, |j| reads(j, &out)));
        let mut resumed = Vec::new();
        for l in out
            .iter_mut()
            .filter(|l| l.name == name.text && l.from <= k && k < l.to)
        {
            if to < l.to {
                resumed.push(Local {
                    name: l.name.clone(),
                    from: to,
                    to: l.to,
                });
            }
            l.to = end;
        }
        out.extend(resumed);
        if tainted {
            out.push(Local {
                name: name.text.clone(),
                from: end,
                to,
            });
        }
    }
    out
}

fn clock(t: &[Tok], j: usize) -> bool {
    let now = t[j].kind == T::Ident
        && policy::CLOCKS.contains(&t[j].text.as_str())
        && colons(t, j + 1)
        && t.get(j + 3).is_some_and(|x| x.ident(policy::CLOCK_NOW));
    let read = t[j].kind == T::Ident
        && policy::CLOCK_READS.contains(&t[j].text.as_str())
        && j > 0
        && (t[j - 1].punct('.') || t[j - 1].punct(':'))
        && t.get(j + 1).is_some_and(|x| x.punct('('));
    now || read
}

fn joined(a: &Tok, b: &Tok) -> bool {
    a.line == b.line && b.col == a.col + 1
}

fn arrow(t: &[Tok], k: usize) -> bool {
    t[k].punct('>')
        && k > 0
        && (t[k - 1].punct('-') || t[k - 1].punct('='))
        && joined(&t[k - 1], &t[k])
}

fn generics(t: &[Tok], pairs: &[usize]) -> Vec<bool> {
    let mut out = vec![false; t.len()];
    for k in 0..t.len() {
        if !t[k].punct('<') || out[k] {
            continue;
        }
        let shift = |j: Option<usize>| j.and_then(|j| t.get(j)).is_some_and(|y| y.punct('<'));
        let operand = k.checked_sub(1).is_some_and(|p| {
            let x = &t[p];
            (x.kind == T::Ident && !KEYWORDS.contains(&x.text.as_str()))
                || x.kind == T::Num
                || x.kind == T::Str
                || x.kind == T::Char
                || x.punct(')')
                || x.punct(']')
                || x.punct('?')
        });
        if operand || shift(k.checked_sub(1)) || shift(Some(k + 1)) {
            continue;
        }
        let (mut depth, mut inner, mut j) = (0, Vec::new(), k);
        while let Some(x) = t.get(j) {
            if (x.punct('(') || x.punct('[')) && pairs[j] != j {
                j = pairs[j] + 1;
                continue;
            }
            if [';', '{', '}', ')', ']'].iter().any(|&c| x.punct(c)) {
                break;
            }
            if x.punct('<') {
                depth += 1;
                inner.push(j);
            } else if x.punct('>') && !arrow(t, j) {
                depth -= 1;
                inner.push(j);
                if depth == 0 {
                    for i in inner.drain(..) {
                        out[i] = true;
                    }
                    break;
                }
            }
            j += 1;
        }
    }
    out
}

fn comparison(t: &[Tok], generic: &[bool], k: usize) -> Option<usize> {
    let x = &t[k];
    if (!x.punct('<') && !x.punct('>')) || generic[k] || arrow(t, k) {
        return None;
    }
    let prev = k.checked_sub(1).map(|p| &t[p]).filter(|p| joined(p, x));
    let next = t.get(k + 1).filter(|n| joined(x, n));
    let same = |o: Option<&Tok>| o.is_some_and(|o| o.text == x.text);
    if same(prev) || same(next) {
        return None;
    }
    Some(k + 1 + usize::from(next.is_some_and(|n| n.punct('='))))
}

fn stop(x: &Tok) -> bool {
    [';', ',', '{', '}', '=', '<', '>', '|', '&']
        .iter()
        .any(|&c| x.punct(c))
        || (x.kind == T::Ident && KEYWORDS.contains(&x.text.as_str()))
}

fn left(t: &[Tok], pairs: &[usize], k: usize) -> usize {
    let mut j = k;
    while let Some(p) = j.checked_sub(1) {
        let x = &t[p];
        if (x.punct(')') || x.punct(']')) && pairs[p] != p {
            j = pairs[p];
        } else if x.punct('(') || x.punct('[') || x.punct(')') || x.punct(']') || stop(x) {
            break;
        } else {
            j = p;
        }
    }
    j
}

fn right(t: &[Tok], pairs: &[usize], from: usize) -> usize {
    let mut j = from;
    while let Some(x) = t.get(j) {
        if (x.punct('(') || x.punct('[')) && pairs[j] != j {
            j = pairs[j] + 1;
        } else if x.punct('(') || x.punct('[') || x.punct(')') || x.punct(']') || stop(x) {
            break;
        } else {
            j += 1;
        }
    }
    j
}

fn deadline(t: &[Tok], pairs: &[usize], generic: &[bool], clocks: &[Local], k: usize) -> bool {
    let Some(from) = comparison(t, generic, k) else {
        return false;
    };
    (left(t, pairs, k)..k)
        .chain(from..right(t, pairs, from))
        .any(|j| clock(t, j) || uses(t, clocks, j))
}

fn run_loop(t: &[Tok], pairs: &[usize], dates: &[Local], k: usize) -> bool {
    let timed =
        |j: usize| t[j].kind == T::Ident && policy::TIMED_DATES.contains(&t[j].text.as_str());
    t[k].kind == T::Ident
        && prefixed(&t[k].text, policy::RUN_LOOP_WAITS)
        && t.get(k + 1).is_some_and(|n| n.punct('('))
        && (k + 2..pairs[k + 1]).any(|j| timed(j) || uses(t, dates, j))
}

fn rust(t: &[Tok]) -> Vec<u32> {
    let pairs = partners(t);
    let generic = generics(t, &pairs);
    let clocks = bound(t, &pairs, |j, found| clock(t, j) || uses(t, found, j));
    let dates = bound(t, &pairs, |j, _| {
        t[j].kind == T::Ident && policy::TIMED_DATES.contains(&t[j].text.as_str())
    });
    (0..t.len())
        .filter(|&k| {
            call(t, &pairs, k)
                || deadline(t, &pairs, &generic, &clocks, k)
                || run_loop(t, &pairs, &dates, k)
        })
        .map(|k| t[k].line)
        .collect()
}

fn zero(number: &str) -> bool {
    let n = number.to_ascii_lowercase().replace('_', "");
    let n = n.strip_suffix('n').unwrap_or(&n);
    let digits = ["0x", "0b", "0o"]
        .iter()
        .find_map(|p| n.strip_prefix(p))
        .unwrap_or_else(|| n.split('e').next().unwrap_or_default());
    digits.chars().all(|c| c == '0' || c == '.')
}

fn js(t: &[Tok]) -> Vec<u32> {
    let option = |k: usize| {
        let x = &t[k];
        (x.kind == T::Ident || x.kind == T::Str)
            && x.text == policy::TIMEOUT_OPTION
            && t.get(k + 1).is_some_and(|c| c.punct(':'))
            && t.get(k + 2)
                .is_some_and(|n| n.kind == T::Num && !zero(&n.text))
    };
    (0..t.len())
        .filter(|&k| {
            (t[k].kind == T::Ident && policy::JS_WAITS.contains(&t[k].text.as_str())) || option(k)
        })
        .map(|k| t[k].line)
        .collect()
}

fn waits(w: &Word) -> bool {
    let name = w.text.rsplit('/').next().unwrap_or_default();
    let flag = policy::TIMEOUT_FLAGS.iter().any(|f| {
        w.text
            .strip_prefix(f)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
    });
    (w.command && policy::SHELL_WAITS.contains(&name)) || flag
}

fn commands(words: &[Word]) -> Vec<u32> {
    words.iter().filter(|w| waits(w)).map(|w| w.line).collect()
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
            Kind::Shell | Kind::Yaml => commands(&u.lexed.words),
            Kind::Json if u.name() == "package.json" => json::parse(&u.bytes)
                .ok()
                .and_then(|p| match p.value.get("scripts") {
                    Some(json::Value::Obj(scripts)) => Some(
                        scripts
                            .iter()
                            .filter_map(|(_, v)| v.str())
                            .filter(|(text, _)| !commands(&shell(text).words).is_empty())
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
