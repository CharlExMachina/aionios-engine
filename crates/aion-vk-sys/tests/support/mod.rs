//! Helpers shared by the integration tests (`mod support;`).

#![allow(dead_code)]

/// Read a `0`/`1` switch such as `AION_VK_SMOKE_REQUIRE`. Unset, empty or `0`
/// is off and `1` is on; any other value panics, so a typo in an explicit
/// request never turns into a silent skip.
pub fn env_flag(name: &str) -> bool {
    match std::env::var(name) {
        Err(std::env::VarError::NotPresent) => false,
        Ok(v) if v.is_empty() || v == "0" => false,
        Ok(v) if v == "1" => true,
        Ok(v) => panic!("{name}={v:?}: expected 0 or 1"),
        Err(e) => panic!("{name}: {e}"),
    }
}

/// Skip a check with a printed reason, or fail when `required_by` names the
/// switch that makes it mandatory (`"AION_VK_SMOKE_REQUIRE=1"`). `switch` is
/// the variable a skip message suggests.
///
/// Returns normally only when the check is skipped; the caller returns next.
pub fn skip(what: &str, switch: &str, required_by: Option<&str>, reason: &str) {
    if let Some(by) = required_by {
        panic!("{by} but the {what} cannot run: {reason}");
    }
    println!("SKIPPED {what}: {reason} (set {switch}=1 to make this a failure)");
}

/// Case-insensitive substrings that mark X11 code
/// (`gate_data/window_system_needles.txt`; kept out of the code so the gate
/// never matches its own source).
pub fn window_system_needles() -> Vec<&'static str> {
    include_str!("../gate_data/window_system_needles.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect()
}

/// Identifier-like tokens of `text` (`[A-Za-z0-9_]+`).
pub fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|t| !t.is_empty())
}

/// True when `token` names X11 code: it contains a needle (case-insensitive)
/// and is not a number (`0x11`), or it is spelled like an Xlib function, `X`
/// then a capital then a lower-case letter (`XOpenDisplay`, `XFree`).
pub fn foreign_window_system_token(token: &str, needles: &[&str]) -> bool {
    let b = token.as_bytes();
    if b.is_empty() || b[0].is_ascii_digit() {
        return false;
    }
    let lower = token.to_ascii_lowercase();
    needles.iter().any(|n| lower.contains(n))
        || (b.len() >= 3 && b[0] == b'X' && b[1].is_ascii_uppercase() && b[2].is_ascii_lowercase())
}

/// Lines of `nm` or `ldd` output that name X11 symbols or libraries.
pub fn foreign_window_system_lines(output: &str) -> Vec<String> {
    let needles = window_system_needles();
    output
        .lines()
        .filter(|l| tokens(l).any(|t| foreign_window_system_token(t, &needles)))
        .map(|l| l.trim().to_string())
        .collect()
}
