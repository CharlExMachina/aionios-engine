pub const WORKSPACE: &str = "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\nunused = { level = \"deny\", priority = -1 }\ndead_code = \"deny\"\n";
pub const APP: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lints]\nworkspace = true\n";
pub const WASM_TOML: &str = "[package]\nname = \"aion-wasm\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lints]\nworkspace = true\n";
pub const WASM_LIB: &str = "#[macro_export]\nmacro_rules! export {\n    () => {\n        #[unsafe(no_mangle)]\n        pub extern \"C\" fn aion_call() {}\n    };\n}\n";
