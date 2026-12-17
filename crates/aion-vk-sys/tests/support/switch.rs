pub fn switch_value(name: &str, value: Option<&str>) -> Result<bool, String> {
    match value {
        None | Some("0") => Ok(false),
        Some("1") => Ok(true),
        Some(v) => Err(format!("{name}={v:?}: expected 0 or 1")),
    }
}

pub fn env_value(name: &str) -> Option<String> {
    std::env::var_os(name).map(|v| {
        v.into_string()
            .unwrap_or_else(|v| panic!("{name}={v:?}: not valid UTF-8"))
    })
}

pub fn env_flag(name: &str) -> bool {
    switch_value(name, env_value(name).as_deref()).unwrap_or_else(|e| panic!("{e}"))
}

pub fn skip(what: &str, switch: &str, required_by: Option<&str>, reason: &str) {
    if let Some(by) = required_by {
        panic!("{by} but the {what} cannot run: {reason}");
    }
    println!("SKIPPED {what}: {reason} (set {switch}=1 to make this a failure)");
}
