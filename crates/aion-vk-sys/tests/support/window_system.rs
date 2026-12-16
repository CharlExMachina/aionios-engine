pub fn needles() -> Vec<&'static str> {
    include_str!("../gate_data/window_system_needles.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect()
}

pub fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|t| !t.is_empty())
}

pub fn foreign_token(token: &str, needles: &[&str]) -> bool {
    let b = token.as_bytes();
    if b.is_empty() || b[0].is_ascii_digit() {
        return false;
    }
    let lower = token.to_ascii_lowercase();
    needles.iter().any(|n| lower.contains(n))
        || (b.len() >= 3 && b[0] == b'X' && b[1].is_ascii_uppercase() && b[2].is_ascii_lowercase())
}
