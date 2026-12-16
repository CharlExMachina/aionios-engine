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
