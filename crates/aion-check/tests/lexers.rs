use aion_check::{Repo, Rule, scan};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Tree {
    root: PathBuf,
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Tree {
    fn new() -> Tree {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("aion-check-lex-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let tree = Tree { root };
        tree.write(
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\nunused = { level = \"deny\", priority = -1 }\ndead_code = \"deny\"\n",
        );
        tree.write(
            "crates/app/Cargo.toml",
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lints]\nworkspace = true\n",
        );
        tree.write("crates/app/src/main.rs", "fn main() {}\n");
        tree.write("README.md", "Scripts: run.sh, tool.mjs.\n");
        tree.expect(&[]);
        tree
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.root.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }

    fn found(&self) -> Vec<(Rule, String, u32)> {
        scan(&self.root, Repo::Game)
            .unwrap()
            .into_iter()
            .map(|f| (f.rule, f.path.to_string_lossy().into_owned(), f.line))
            .collect()
    }

    fn expect(&self, want: &[(Rule, &str, u32)]) {
        let mut want: Vec<(Rule, String, u32)> = want
            .iter()
            .map(|(r, p, l)| (*r, p.to_string(), *l))
            .collect();
        want.sort();
        assert_eq!(self.found(), want);
    }

    fn plant(&self, path: &str, text: &str, lines: &[u32]) {
        self.write(path, text);
        let want: Vec<(Rule, &str, u32)> =
            lines.iter().map(|&l| (Rule::Comment, path, l)).collect();
        self.expect(&want);
        fs::remove_file(self.root.join(path)).unwrap();
        self.expect(&[]);
    }

    fn control(&self, path: &str, text: &str) {
        self.plant(path, text, &[]);
    }
}

#[test]
fn rust_comment_forms_fail() {
    let t = Tree::new();
    let p = "crates/app/src/x.rs";
    t.plant(p, "// a\nfn f() {}\n", &[1]);
    t.plant(p, "fn f() {} // a\n", &[1]);
    t.plant(p, "fn f() {}\n/* a\n b */\nfn g() {}\n", &[2]);
    t.plant(p, "/* a /* b */ c */\nfn f() {}\n", &[1]);
    t.plant(p, "/// a\nfn f() {}\n", &[1]);
    t.plant(p, "//! a\nfn f() {}\n", &[1]);
    t.plant(p, "/** a */\nfn f() {}\n/*! b */\n", &[1, 3]);
    t.plant(p, "#[doc = \"a\"]\nfn f() {}\n", &[1]);
    t.plant(p, "#![doc = \"a\"]\nfn f() {}\n", &[1]);
    t.plant(
        p,
        "macro_rules! m {\n    () => {\n        #[doc = \"a\"]\n        fn f() {}\n    };\n}\n",
        &[3],
    );
    t.plant(p, "#[cfg(any())]\nmod off {\n    // a\n}\n", &[3]);
    t.plant(p, "const S: &str = r##\"a\"# // b\"##; // c\n", &[1]);
}

#[test]
fn rust_controls_pass() {
    let t = Tree::new();
    let p = "crates/app/src/x.rs";
    t.control(p, "#![forbid(unsafe_code)]\nfn f() {}\n");
    t.control(
        p,
        "const A: &str = \"a\\\"// b\";\nconst B: &str = \"/* c */\";\n",
    );
    t.control(
        p,
        "const A: &[u8] = b\"//\";\nconst B: &std::ffi::CStr = c\"/*\";\n",
    );
    t.control(
        p,
        "const A: &str = r\"//\";\nconst B: &str = r#\"/* \"# \"#;\n",
    );
    t.control(p, "const A: &[u8] = br##\"/* \"# */\"##;\n");
    t.control(
        p,
        "const A: char = '\"';\nconst B: char = '\\'';\nconst C: u8 = b'/';\n",
    );
    t.control(p, "fn f<'a>(x: &'a str) -> &'a str {\n    x\n}\n");
    t.control(p, "fn f(a: u32, b: u32) -> u32 {\n    a / b / 2\n}\n");
}

#[test]
fn js_comment_forms_fail() {
    let t = Tree::new();
    let p = "web/x.js";
    t.plant(p, "// a\nlet x = 1\n", &[1]);
    t.plant(p, "let x = 1 // a\n", &[1]);
    t.plant(p, "let x = 1\n/* a\n b */\n", &[2]);
    t.plant(p, "let r = /a\\/\\/b[/]/g // c\n", &[1]);
    t.plant(p, "let s = `a${ /* b */ 1 }c`\n", &[1]);
    t.plant(p, "let s = `a${`b${1 // c\n}`}`\n", &[1]);
    t.plant("tool.mjs", "let x = 1\n// a\n", &[2]);
}

#[test]
fn js_controls_pass() {
    let t = Tree::new();
    let p = "web/x.js";
    t.control(p, "let a = 'http://x'\nlet b = \"/* no */\"\n");
    t.control(p, "let s = `a//b${1/2}/*c*/`\n");
    t.control(p, "let s = `a${`b${'//'}`}c`\n");
    t.control(p, "let r = /[/]/.test(x) ? /\\/\\//g : a / b / c\n");
    t.control(p, "let r = x.replace(/\\/*/g, '')\n");
    t.control("tool.mjs", "#!/usr/bin/env node\nlet a = 1\n");
}

#[test]
fn shader_templates_lexed() {
    let t = Tree::new();
    let p = "web/s.js";
    t.plant(
        p,
        "let v = glsl`#version 300 es\nvoid main() {\n  // a\n}`\n",
        &[3],
    );
    t.plant(
        p,
        "let w = wgsl`\n/* a /* b */ c */\n@vertex fn v() {}`\n",
        &[2],
    );
    t.plant(p, "let g = glsl`/* a /* b */ x`\n", &[1]);
    t.plant(p, "let x = 1\nlet v = `void main() {}`\n", &[2]);
    t.plant(p, "let v = `precision highp float;`\n", &[1]);
    t.control(
        p,
        "let v = glsl`#version 300 es\n#define A 1\nvoid main() {}`\n",
    );
    t.control(p, "let u = `see http://x/y`\nlet h = html`<p>${1}</p>`\n");
}

#[test]
fn wgsl_and_c_lexed() {
    let t = Tree::new();
    t.plant("a.wgsl", "// a\n@vertex fn v() {}\n", &[1]);
    t.plant("a.wgsl", "/* a /* b */ c */\n@vertex fn v() {}\n", &[1]);
    t.plant("a.c", "int a; // b \\\n c\nint d;\n", &[1]);
    t.plant("a.c", "/* a */ int b;\n", &[1]);
    t.plant(
        "a.metal",
        "#include <metal_stdlib>\n// a\nkernel void k() {}\n",
        &[2],
    );
    t.plant("a.metal", "kernel void k() {} /* a */\n", &[1]);
    t.control(
        "a.metal",
        "#include <metal_stdlib>\nusing namespace metal;\nkernel void k() {}\n",
    );
    t.control(
        "a.c",
        "#include <a//b.h>\nconst char *s = \"//\";\nchar c = '/';\n",
    );
}

#[test]
fn shell_lexed() {
    let t = Tree::new();
    let p = "run.sh";
    t.plant(p, "#!/bin/sh\n# a\necho b\n", &[2]);
    t.plant(p, "echo a # b\n", &[1]);
    t.control(
        p,
        "#!/bin/sh\necho $# ${#x} ${x#y} $((2#101)) 'a#b' \"a#b\" foo#bar \\#\ncat <<EOF\n# not a comment\nEOF\n",
    );
}

#[test]
fn toml_and_lock_lexed() {
    let t = Tree::new();
    t.plant("x.toml", "# a\nb = 1\n", &[1]);
    t.plant("x.toml", "b = 1 # a\n", &[1]);
    t.control(
        "x.toml",
        "a = \"#not\"\nb = '#lit'\nc = \"\"\"\n# not\n\"\"\"\nd = '''#'''\n",
    );
    t.plant("tools/x/Cargo.lock", "version = 4 # a\n", &[1]);
}

#[test]
fn json_lexed() {
    let t = Tree::new();
    t.plant("x.json", "{\n  \"_comment\": 1\n}\n", &[2]);
    t.plant("x.json", "{\"a\": 1, \"#\": 2, \"$comment\": 3}\n", &[1, 1]);
    t.plant("x.json", "{\n  \"a\": 1 // b\n}\n", &[2]);
    t.control("x.json", "{\"note\": \"//\", \"notes\": [\"/* */\"]}\n");
}

#[test]
fn markup_lexed() {
    let t = Tree::new();
    t.plant("web/x.html", "<p>a</p>\n<!-- b -->\n", &[2]);
    t.plant("web/x.html", "<script>\nlet a = 1 // b\n</script>\n", &[2]);
    t.plant(
        "web/x.html",
        "<style>\np { color: red; } /* b */\n</style>\n",
        &[2],
    );
    t.plant("web/x.svg", "<svg>\n<!-- a -->\n</svg>\n", &[2]);
    t.control(
        "web/x.html",
        "<script type=\"application/octet-stream\">// a</script>\n<p>&lt;!-- b</p>\n",
    );
    t.control(
        "x.xml",
        "<registry>\n<comment>data</comment>\n</registry>\n",
    );
}

#[test]
fn css_lexed() {
    let t = Tree::new();
    t.plant("web/x.css", "p {}\n/* a */\n", &[2]);
    t.control(
        "web/x.css",
        "p { content: \"/* no */\"; background: url(http://x/a.png); }\n",
    );
}

#[test]
fn line_files_lexed() {
    let t = Tree::new();
    t.plant("tools/x.Dockerfile", "FROM a\n# b\n", &[2]);
    t.plant("Dockerfile", "# syntax=docker/dockerfile:1\nFROM a\n", &[1]);
    t.control("Dockerfile", "FROM a\nRUN echo a#b\nCMD [\"a\", \"#b\"]\n");
    t.plant(".gitignore", "# a\n/out/\n", &[1]);
    t.plant(".gitattributes", "* text\n# a\n", &[2]);
    t.control(".gitignore", "\\#file\n/out/\n");
    t.plant(
        "tests/scenarios.txt",
        "# a\nscenario x 10\n1 start launch\n",
        &[1],
    );
    t.control("tests/scenarios.txt", "scenario x 10\n1 start launch\n");
}

#[test]
fn markdown_lexed() {
    let t = Tree::new();
    t.plant("x.md", "# Title\n\nText.\n<!-- a -->\n", &[4]);
    t.control(
        "x.md",
        "# Title\n\nText with `<!--` code.\n\n```html\n<!-- shown -->\n```\n",
    );
}

#[test]
fn yaml_lexed() {
    let t = Tree::new();
    let p = ".github/workflows/x.yml";
    t.plant(p, "# a\non: push\n", &[1]);
    t.plant(p, "on: push # a\n", &[1]);
    t.plant(p, "a:\n  - b # c\n", &[2]);
    t.plant(p, "a: [b, c] # d\n", &[1]);
    t.plant(p, "a: echo \"b # c\"\n", &[1]);
    t.plant(p, "run: | # a\n  echo b\n", &[1]);
    t.plant(
        p,
        "steps:\n  - run: |\n      echo a\n      # b\n      echo c # d\n  - run: e\n",
        &[4, 5],
    );
    t.plant(p, "run: >-\n  # a\n  echo b\n", &[2]);
    t.plant(p, "a: |\n  b\n# c\nd: e\n", &[3]);
    t.plant(p, "a: 'b\n  c' # d\n", &[2]);
    t.control(p, "a: b#c\nd: 'e # f'\ng: \"h # i\"\nj: 'k ''#'' l'\n");
    t.control(
        p,
        "a: \"b \\\" # c\"\nd:\n  - \"e # f\"\ng: [\"h # i\", 'j # k']\n",
    );
    t.control(p, "body: |\n  # Title\n\n  text\n");
    t.control(
        p,
        "run: |\n  echo '# a' \"# b\" ${{ c }}\n  d=$#\n  cat <<'E'\n  # e\n  E\n",
    );
    t.plant(p, "steps:\n  - run: echo a;#b\n", &[2]);
    t.control(p, "steps:\n  - run: echo '#a' \"#b\" c#d ${{ e }}\n");
    t.plant(p, "steps:\n  - run: \"echo ok;#note\"\n", &[2]);
    t.plant(p, "steps:\n  - run: 'echo ok;#note'\n", &[2]);
    t.plant(p, "steps:\n  - run: echo a\n      b;#c\n", &[3]);
    t.plant(p, "steps:\n  - run:\n      echo a;#b\n", &[3]);
    t.control(
        p,
        "steps:\n  - run: \"echo '#a' \\\"#b\\\" c#d\"\n  - run: 'echo \"#a\" c#d'\n",
    );
    t.control(p, "steps:\n  - run: |\n      echo a\n    name: b;#c\n");
    t.control(p, "steps:\n  - run: echo a\n    name: b;#c\n");
    t.control("x.yaml", "a: b\n");
}

#[test]
fn files_without_lexer_fail_classification() {
    let t = Tree::new();
    t.write("ci/x.ini", "a = 1\n");
    t.expect(&[(Rule::Classify, "ci/x.ini", 0)]);
    fs::remove_file(t.root.join("ci/x.ini")).unwrap();
    t.write("x.jsonc", "{}\n");
    t.expect(&[(Rule::Classify, "x.jsonc", 0)]);
}
