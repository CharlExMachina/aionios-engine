mod common;

use aion_check::{Build, Repo, Rule, reach, scan, scan_build, scan_built, scan_wasm};
use aion_experiments::{Approval, Catalog, Choice, Experiment, Report};
use common::{APP, WASM_LIB, WASM_TOML, WORKSPACE};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

const VK_TOML: &str = "[package]\nname = \"aion-vk-sys\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lints.rust]\nunused = { level = \"deny\", priority = -1 }\ndead_code = \"deny\"\n";
const ENGINE_REV: &str = "https://example.invalid/aionios-engine.git";

fn join(parts: &[&str]) -> String {
    parts.concat()
}

struct Tree {
    root: PathBuf,
    repo: Repo,
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = Command::new("chmod")
            .arg("-R")
            .arg("u+rwX")
            .arg(&self.root)
            .status();
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Tree {
    fn new(repo: Repo) -> Tree {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("aion-check-plant-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let tree = Tree { root, repo };
        tree.write("Cargo.toml", WORKSPACE);
        tree.write("crates/app/Cargo.toml", APP);
        tree.write("crates/app/src/main.rs", "fn main() {}\n");
        if repo == Repo::Engine {
            tree.write("crates/aion-wasm/Cargo.toml", WASM_TOML);
            tree.write("crates/aion-wasm/src/lib.rs", WASM_LIB);
        }
        tree.expect(&[]);
        tree
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.root.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.root.join(path)).ok()
    }

    fn remove(&self, path: &str) {
        let full = self.root.join(path);
        if full.is_dir() {
            fs::remove_dir_all(full).unwrap();
        } else {
            fs::remove_file(full).unwrap();
        }
    }

    fn found(&self) -> Vec<(Rule, String, u32)> {
        scan(&self.root, self.repo)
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

    fn plant(&self, files: &[(&str, &str)], want: &[(Rule, &str, u32)]) {
        let before: Vec<Option<String>> = files.iter().map(|(p, _)| self.read(p)).collect();
        for (p, text) in files {
            self.write(p, text);
        }
        self.expect(want);
        for ((p, _), old) in files.iter().zip(before) {
            match old {
                Some(text) => self.write(p, &text),
                None => self.remove(p),
            }
        }
        self.expect(&[]);
    }

    fn control(&self, files: &[(&str, &str)]) {
        self.plant(files, &[]);
    }
}

fn vk_xml() -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../aion-vk-sys/registry/vk.xml")).unwrap()
}

#[test]
fn c1_classification() {
    let t = Tree::new(Repo::Game);
    t.plant(
        &[(".cache/deep/.x.unknown", "a\n")],
        &[(Rule::Classify, ".cache/deep/.x.unknown", 0)],
    );
    t.plant(
        &[("fixtures/x.rs.txt", "fn f() {} // a\n")],
        &[(Rule::Comment, "fixtures/x.rs.txt", 1)],
    );
    let outside = std::env::temp_dir().join(format!("aion-check-outside-{}", std::process::id()));
    fs::write(&outside, "a\n").unwrap();
    std::os::unix::fs::symlink(&outside, t.root.join("link.md")).unwrap();
    t.expect(&[(Rule::Classify, "link.md", 0)]);
    t.remove("link.md");
    fs::remove_file(outside).unwrap();
    t.write("secret.md", "a\n");
    fs::set_permissions(
        t.root.join("secret.md"),
        std::os::unix::fs::PermissionsExt::from_mode(0o000),
    )
    .unwrap();
    if fs::read(t.root.join("secret.md")).is_err() {
        t.expect(&[(Rule::Classify, "secret.md", 0)]);
    }
    t.remove("secret.md");
    t.expect(&[]);
    for repo in [Repo::Game, Repo::Engine] {
        Tree::new(repo).plant(
            &[("tools/x.py", "print(1)\n")],
            &[(Rule::Classify, "tools/x.py", 0)],
        );
    }
    let data: Vec<(String, String)> = ["bin", "webp", "png", "csv", "glb", "ttf", "motion", "f64"]
        .iter()
        .map(|e| (format!("data/a.{e}"), format!("{e}\n")))
        .collect();
    let files: Vec<(&str, &str)> = data.iter().map(|(p, b)| (p.as_str(), b.as_str())).collect();
    t.control(&files);
}

#[test]
fn c1_game_browser_files() {
    let game = Tree::new(Repo::Game);
    let engine = Tree::new(Repo::Engine);
    for (path, text) in [
        ("web/dist/app.js", "export const x = 1;\n"),
        ("tools/run.mjs", "run();\n"),
        ("index.html", "<p>play</p>\n"),
        ("styles/app.css", "p {}\n"),
        ("package.json", "{}\n"),
        ("tools/package-lock.json", "{}\n"),
        ("fixtures/app.js.txt", "run();\n"),
    ] {
        let files = [(path, text), ("README.md", "Run tools/run.mjs.\n")];
        game.plant(&files, &[(Rule::Classify, path, 0)]);
        engine.control(&files);
    }
    for ext in ["cjs", "ts", "jsx", "tsx", "wasm"] {
        let path = format!("app.{ext}");
        game.plant(&[(&path, "")], &[(Rule::Classify, &path, 0)]);
    }
    game.control(&[
        ("icon.svg", "<svg/>\n"),
        ("data.xml", "<data/>\n"),
        ("reference/jasper.json", r#"{"source":"three.js"}"#),
    ]);
}

#[test]
fn c2_comment_exemptions_and_outputs() {
    let t = Tree::new(Repo::Game);
    let header = "# This file is automatically @generated by Cargo.\n# It is not intended for manual editing.\nversion = 4\n";
    t.control(&[("Cargo.lock", header)]);
    t.plant(
        &[("Cargo.lock", &header.replace("Cargo.", "Cargo!"))],
        &[
            (Rule::Comment, "Cargo.lock", 1),
            (Rule::Comment, "Cargo.lock", 2),
        ],
    );
    t.plant(
        &[("crates/app/Cargo.toml", &format!("{header}{APP}"))],
        &[
            (Rule::Comment, "crates/app/Cargo.toml", 1),
            (Rule::Comment, "crates/app/Cargo.toml", 2),
        ],
    );
    t.plant(
        &[("run.sh", "echo a\n#!/bin/sh\n"), ("README.md", "run.sh\n")],
        &[(Rule::Comment, "run.sh", 2)],
    );
    t.plant(
        &[(
            "crates/app/src/emit.rs",
            "fn emit() -> String {\n    String::new() // a\n}\n",
        )],
        &[(Rule::Comment, "crates/app/src/emit.rs", 2)],
    );
    t.plant(
        &[("crates/app/src/generated.rs", "// a\nconst A: u8 = 1;\n")],
        &[(Rule::Comment, "crates/app/src/generated.rs", 1)],
    );
    let main = "crates/app/src/main.rs";
    for cond in ["target_os = \"linux\"", "feature = \"gpu\""] {
        t.plant(
            &[(
                main,
                &format!("fn main() {{}}\n#[cfg_attr({cond}, doc = \"Linux interface\")]\npub fn f() {{}}\n"),
            )],
            &[(Rule::Comment, main, 2)],
        );
        t.control(&[(
            main,
            &format!("fn main() {{}}\n#[cfg_attr({cond}, inline)]\nfn f() {{}}\n"),
        )]);
    }
    t.plant(
        &[(
            main,
            "fn main() {}\n#[cfg_attr(unix, cfg_attr(target_arch = \"x86_64\", doc(hidden)))]\npub fn f() {}\n",
        )],
        &[(Rule::Comment, main, 2)],
    );
    t.control(&[(main, "fn main() {}\n#[cfg_attr(doc, inline)]\nfn f() {}\n")]);
}

#[test]
fn c2_pinned_registry() {
    let t = Tree::new(Repo::Engine);
    let xml = vk_xml();
    let path = "crates/aion-vk-sys/registry/vk.xml";
    t.write(path, "");
    fs::write(t.root.join(path), &xml).unwrap();
    t.expect(&[]);
    let mut changed = xml.clone();
    let at = changed.iter().position(|&b| b == b'a').unwrap();
    changed[at] = b'b';
    fs::write(t.root.join(path), &changed).unwrap();
    t.expect(&[(Rule::Comment, path, 0)]);
}

#[test]
fn c2_built_html() {
    let t = Tree::new(Repo::Game);
    t.write("dist/index.html", "<script>let a = 1</script>\n");
    assert!(scan_built(&t.root.join("dist")).unwrap().is_empty());
    t.write("dist/index.html", "<script>/*APP*/</script>\n");
    let found: Vec<(Rule, PathBuf, u32)> = scan_built(&t.root.join("dist"))
        .unwrap()
        .into_iter()
        .map(|f| (f.rule, f.path, f.line))
        .collect();
    assert_eq!(found, [(Rule::Comment, PathBuf::from("index.html"), 1)]);
    for (page, line) in [
        (
            "<script>let s=x`void main(){}`,w=y`@vertex fn v(){}`</script>\n",
            None,
        ),
        (
            "<script>let s=x`\nvoid main(){\n// a\n}`</script>\n",
            Some(3),
        ),
        (
            "<script>let s=`\nvoid main(){\n/* a */}`</script>\n",
            Some(3),
        ),
        (
            "<script>let w=y`@vertex fn v(){\n/* a /* b */ c */}`</script>\n",
            Some(2),
        ),
    ] {
        t.write("dist/index.html", page);
        let found: Vec<(Rule, PathBuf, u32)> = scan_built(&t.root.join("dist"))
            .unwrap()
            .into_iter()
            .map(|f| (f.rule, f.path, f.line))
            .collect();
        let want: Vec<(Rule, PathBuf, u32)> = line
            .map(|l| (Rule::Comment, PathBuf::from("index.html"), l))
            .into_iter()
            .collect();
        assert_eq!(found, want, "{page}");
    }
    t.remove("dist/index.html");
}

#[test]
fn c10_experiment_records() {
    let t = Tree::new(Repo::Game);
    let course = "cd".repeat(32);
    let engine = "ef".repeat(20);
    let report = |score: u32| -> Report {
        serde_json::from_value(serde_json::json!({"rules":"bonus/1","fixture":{"course":course},
            "reference":"flat","variants":[{"id":"flat","settings":{"bonus":1},"evidence":{"score":score}},
            {"id":"double","settings":{"bonus":2},"evidence":{"score":14}}]}))
        .unwrap()
    };
    for (edition, score) in [("first", 6), ("second", 7)] {
        Catalog::freeze("Bonus", "scoring", edition, &engine, report(score))
            .unwrap()
            .install(&t.root)
            .unwrap();
    }
    let e = Experiment::open(&t.root, "Bonus", "scoring", "second").unwrap();
    let approval = Approval {
        expected: &e.head().unwrap(),
        by: "Mae",
        reason: "Found both hidden coins",
        engine: &engine,
    };
    e.decide(
        &Choice::Promote("double".into()),
        &approval,
        &report(7),
        &report(7).variants[1],
    )
    .unwrap();
    t.expect(&[]);
    let e = Experiment::open(&t.root, "Bonus", "scoring", "second").unwrap();
    let linked = &e.decisions()[0].hash;
    e.decide(
        &Choice::Promote("flat".into()),
        &Approval {
            expected: &e.head().unwrap(),
            ..approval
        },
        &report(7),
        &report(7).variants[0],
    )
    .unwrap();
    t.expect(&[]);
    t.plant(
        &[("docs/a.md", &format!("Decision {linked}.\n"))],
        &[(Rule::Duplicate, "docs/a.md", 1)],
    );
    let other = "experiments/other/decisions/00000002.json";
    let mut unlinked = e.decisions()[0].clone();
    unlinked.previous = linked.clone();
    unlinked.hash = "ab".repeat(32);
    unlinked.fingerprint = "ac".repeat(32);
    unlinked.proof = "ad".repeat(32);
    t.plant(
        &[(other, &serde_json::to_string_pretty(&unlinked).unwrap())],
        &[(Rule::Duplicate, other, 2)],
    );
    let seal = &e.catalog().seal;
    t.plant(
        &[("docs/a.md", &format!("Sealed as {seal}.\n"))],
        &[(Rule::Duplicate, "docs/a.md", 1)],
    );
    t.plant(
        &[(
            "data/course.json",
            &format!("{{\"course\": \"{course}\"}}\n"),
        )],
        &[(Rule::Duplicate, "data/course.json", 1)],
    );
}

#[test]
fn c3_unsafe_outside_allowlist() {
    let t = Tree::new(Repo::Engine);
    let p = "crates/app/src/lib.rs";
    let u = "unsafe";
    for (text, line) in [
        (format!("fn f() {{\n    {u} {{}}\n}}\n"), 2),
        (format!("#[{u}(no_mangle)]\nextern \"C\" fn f() {{}}\n"), 1),
        (
            format!("#[{u}(export_name = \"g\")]\nextern \"C\" fn f() {{}}\n"),
            1,
        ),
        (
            format!("#[{u}(link_section = \".g\")]\nstatic S: u8 = 0;\n"),
            1,
        ),
        (format!("struct S;\n{u} impl Send for S {{}}\n"), 2),
        (format!("{u} extern \"C\" {{}}\n"), 1),
        (format!("type F = {u} fn();\n"), 1),
        (
            format!("#[cfg(any())]\nmod off {{\n    fn f() {{\n        {u} {{}}\n    }}\n}}\n"),
            4,
        ),
    ] {
        t.plant(&[(p, &text)], &[(Rule::Unsafe, p, line)]);
    }
    t.plant(
        &[("crates/app/tests/t.rs", &format!("{u} fn f() {{}}\n"))],
        &[(Rule::Unsafe, "crates/app/tests/t.rs", 1)],
    );
    t.control(&[(p, "const S: &str = \"unsafe\";\n")]);
    t.control(&[(
        "crates/aion-vk-sys/src/lib.rs",
        &format!("{u} extern \"C\" {{\n    fn x();\n}}\n"),
    )]);
}

#[test]
fn c3_lint_tables() {
    let t = Tree::new(Repo::Engine);
    t.plant(
        &[(
            "crates/app/Cargo.toml",
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )],
        &[(Rule::Unsafe, "crates/app/Cargo.toml", 0)],
    );
    t.plant(
        &[("Cargo.toml", &WORKSPACE.replace("\"forbid\"", "\"deny\""))],
        &[
            (Rule::Unsafe, "Cargo.toml", 0),
            (Rule::Unsafe, "Cargo.toml", 6),
        ],
    );
    let input_toml = "[package]\nname = \"aion-input\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lints.rust]\nunsafe_code = \"deny\"\nunused = { level = \"deny\", priority = -1 }\ndead_code = \"deny\"\n";
    let lib = "#[cfg(all(feature = \"apple\", target_os = \"macos\"))]\n#[allow(unsafe_code)]\npub mod apple;\n";
    let apple = "pub fn poll() {\n    unsafe { run() }\n}\n";
    let reach = "const SITES: &[(&str, &str, &str)] = &[(\"src/apple.rs\", \"poll\", \"polls\")];\n\n#[test]\nfn polls() {\n    assert!(!SITES.is_empty());\n}\n";
    let input = [
        ("crates/aion-input/Cargo.toml", input_toml),
        ("crates/aion-input/src/lib.rs", lib),
        ("crates/aion-input/src/apple.rs", apple),
        ("crates/aion-input/tests/reach.rs", reach),
        (
            "crates/app/src/main.rs",
            "fn main() {\n    aion_input::apple::poll();\n}\n",
        ),
    ];
    t.control(&input);
    for (path, text) in input {
        t.write(path, text);
    }
    t.plant(
        &[(
            "crates/aion-input/src/lib.rs",
            &format!("{lib}#[allow(unsafe_code)]\nmod other;\n"),
        )],
        &[(Rule::Unsafe, "crates/aion-input/src/lib.rs", 4)],
    );
    t.plant(
        &[("crates/aion-input/src/lib.rs", &lib.replace("macos", "ios"))],
        &[(Rule::Unsafe, "crates/aion-input/src/lib.rs", 2)],
    );
}

#[test]
fn c3_macros_and_dependencies() {
    let e = Tree::new(Repo::Engine);
    e.plant(
        &[(
            "crates/aion-metal/src/lib.rs",
            "#[macro_export]\nmacro_rules! m {\n    ($t:ty) => {\n        unsafe impl Send for $t {}\n    };\n}\n",
        )],
        &[(Rule::Unsafe, "crates/aion-metal/src/lib.rs", 2)],
    );
    e.plant(
        &[
            (
                "crates/app/Cargo.toml",
                &format!("{APP}\n[dependencies]\naion-vk-sys = {{ path = \"../aion-vk-sys\" }}\n"),
            ),
            (
                "crates/app/src/main.rs",
                "use aion_vk_sys as _;\nfn main() {}\n",
            ),
        ],
        &[(Rule::Unsafe, "crates/app/Cargo.toml", 10)],
    );
    let g = Tree::new(Repo::Game);
    let p = "crates/app/src/main.rs";
    g.plant(
        &[(p, "fn main() {}\nobjc2::define_class!(struct A;);\n")],
        &[(Rule::Unsafe, p, 2)],
    );
    g.plant(
        &[(
            p,
            "fn main() {}\n#[derive(Clone, Copy, bytemuck::Pod)]\nstruct A;\n",
        )],
        &[(Rule::Unsafe, p, 2)],
    );
    g.plant(
        &[(p, "fn main() {}\n#[wasm_bindgen]\nfn f() {}\n")],
        &[(Rule::Unsafe, p, 2)],
    );
    for cond in ["target_os = \"linux\"", "feature = \"gpu\""] {
        g.plant(
            &[(
                p,
                &format!("fn main() {{}}\n#[derive(Clone, Copy)]\n#[cfg_attr({cond}, derive(bytemuck::Pod, bytemuck::Zeroable))]\nstruct A;\n"),
            )],
            &[(Rule::Unsafe, p, 3), (Rule::Unsafe, p, 3)],
        );
        g.plant(
            &[(
                p,
                &format!("fn main() {{}}\n#[cfg_attr({cond}, wasm_bindgen)]\nfn f() {{}}\n"),
            )],
            &[(Rule::Unsafe, p, 2)],
        );
        g.control(&[(
            p,
            &format!("fn main() {{}}\n#[cfg_attr({cond}, derive(Debug))]\nstruct A;\n"),
        )]);
    }
    g.plant(
        &[(
            p,
            "fn main() {}\n#[cfg_attr(unix, cfg_attr(target_arch = \"wasm32\", derive(bytemuck::Pod)))]\nstruct A;\n",
        )],
        &[(Rule::Unsafe, p, 2), (Rule::Build, p, 2)],
    );
}

fn section(out: &mut Vec<u8>, id: u8, body: &[u8]) {
    out.push(id);
    out.push(body.len() as u8);
    out.extend_from_slice(body);
}

fn export_table(exports: &[(&str, u8, u8)]) -> Vec<u8> {
    let mut table = vec![exports.len() as u8];
    for (name, kind, index) in exports {
        table.push(name.len() as u8);
        table.extend_from_slice(name.as_bytes());
        table.extend_from_slice(&[*kind, *index]);
    }
    table
}

fn raw_module(funcs: u8, bodies: u8, table: &[u8]) -> Vec<u8> {
    let mut out = b"\0asm\x01\0\0\0".to_vec();
    section(&mut out, 1, &[1, 0x60, 0, 0]);
    let mut types = vec![funcs];
    types.resize(1 + funcs as usize, 0);
    section(&mut out, 3, &types);
    section(&mut out, 5, &[1, 0, 1]);
    section(&mut out, 7, table);
    let mut code = vec![bodies];
    for _ in 0..bodies {
        code.extend_from_slice(&[2, 0, 0x0b]);
    }
    section(&mut out, 10, &code);
    out
}

fn module(exports: &[(&str, u8)]) -> Vec<u8> {
    let mut next = 0;
    let indexed: Vec<(&str, u8, u8)> = exports
        .iter()
        .map(|&(name, kind)| {
            let index = if kind == 0 { next } else { 0 };
            next += u8::from(kind == 0);
            (name, kind, index)
        })
        .collect();
    let funcs = next.max(1);
    raw_module(funcs, funcs, &export_table(&indexed))
}

#[test]
fn c3_wasm_export_table() {
    let t = Tree::new(Repo::Game);
    let path = t.root.join("player.wasm");
    let fixed = [
        ("aion_output", 0),
        ("memory", 2),
        ("aion_input", 0),
        ("aion_call", 0),
    ];
    fs::write(&path, module(&fixed)).unwrap();
    assert_eq!(scan_wasm(&path).unwrap(), []);
    let found = |exports: &[(&str, u8)]| {
        fs::write(&path, module(exports)).unwrap();
        scan_wasm(&path)
            .unwrap()
            .into_iter()
            .map(|f| (f.rule, f.path, f.line))
            .collect::<Vec<_>>()
    };
    let flagged = vec![(Rule::Unsafe, path.clone(), 0)];
    let mut extra = fixed.to_vec();
    extra.push(("key_edge", 0));
    assert_eq!(found(&extra), flagged);
    assert_eq!(found(&fixed[1..]), flagged);
    assert_eq!(
        found(&[
            ("aion_output", 0),
            ("memory", 0),
            ("aion_input", 0),
            ("aion_call", 0)
        ]),
        flagged
    );
    let invalid = |bytes: Vec<u8>| {
        fs::write(&path, bytes).unwrap();
        assert!(scan_wasm(&path).is_err());
    };
    invalid(b"\0asm\x01\0\0\0\x07\x09".to_vec());
    let valid = [
        ("memory", 2, 0),
        ("aion_call", 0, 0),
        ("aion_input", 0, 1),
        ("aion_output", 0, 2),
    ];
    let mut out_of_range = valid;
    out_of_range[3].2 = 3;
    invalid(raw_module(3, 3, &export_table(&out_of_range)));
    let mut repeated = valid;
    repeated[3].0 = "aion_input";
    invalid(raw_module(3, 3, &export_table(&repeated)));
    let mut trailing = export_table(&valid);
    trailing.push(0);
    invalid(raw_module(3, 3, &trailing));
    invalid(raw_module(3, 2, &export_table(&valid)));
    let mut reordered = raw_module(3, 3, &export_table(&valid));
    let memory = reordered
        .windows(5)
        .position(|w| w == [5, 3, 1, 0, 1])
        .unwrap();
    let block: Vec<u8> = reordered.drain(memory..memory + 5).collect();
    reordered.extend_from_slice(&block);
    invalid(reordered);
}

#[test]
fn c3_build_script_cannot_compile_unsafe() {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("aion-check-build-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("crates/app/src")).unwrap();
    fs::write(root.join("Cargo.toml"), WORKSPACE).unwrap();
    fs::write(root.join("crates/app/Cargo.toml"), APP).unwrap();
    fs::write(root.join("crates/app/src/main.rs"), "fn main() {}\n").unwrap();
    let build = |script: &str| {
        fs::write(root.join("crates/app/build.rs"), script).unwrap();
        Command::new(env!("CARGO"))
            .args(["build", "--offline", "--quiet"])
            .current_dir(&root)
            .env("CARGO_TARGET_DIR", root.join("target"))
            .output()
            .unwrap()
    };
    let clean = build("fn main() {}\n");
    assert!(
        clean.status.success(),
        "{}",
        String::from_utf8_lossy(&clean.stderr)
    );
    let planted = build(&join(&["fn main() {\n    un", "safe {}\n}\n"]));
    let _ = fs::remove_dir_all(&root);
    assert!(!planted.status.success());
    assert!(String::from_utf8_lossy(&planted.stderr).contains("-F unsafe-code"));
}

#[test]
fn c4_reach_static() {
    let t = Tree::new(Repo::Engine);
    t.write("crates/aion-vk-sys/Cargo.toml", VK_TOML);
    t.expect(&[]);
    let lib = "pub fn load() {\n    unsafe { run() }\n}\n";
    let map = "const SITES: &[(&str, &str, &str)] = &[(\"src/lib.rs\", \"load\", \"loads\")];\n";
    let test = "\n#[test]\nfn loads() {\n    assert!(!SITES.is_empty());\n}\n";
    let main = (
        "crates/app/src/main.rs",
        "fn main() {\n    aion_vk_sys::load();\n}\n",
    );
    t.plant(
        &[("crates/aion-vk-sys/src/lib.rs", lib), main],
        &[(Rule::Reach, "crates/aion-vk-sys/src/lib.rs", 2)],
    );
    t.plant(
        &[
            ("crates/aion-vk-sys/src/lib.rs", lib),
            ("crates/aion-vk-sys/tests/reach.rs", map),
            main,
        ],
        &[(Rule::Reach, "crates/aion-vk-sys/tests/reach.rs", 1)],
    );
    t.control(&[
        ("crates/aion-vk-sys/src/lib.rs", lib),
        ("crates/aion-vk-sys/tests/reach.rs", &format!("{map}{test}")),
        main,
    ]);
    let fallback = "fn main() {\n    let c = aion_present::Capability::new(\"x\");\n    let _ = c.fallback(\"plain path\");\n}\n";
    t.plant(
        &[("crates/app/src/main.rs", fallback)],
        &[(Rule::Reach, "crates/app/src/main.rs", 3)],
    );
    t.control(&[
        ("crates/app/src/main.rs", fallback),
        (
            "crates/app/tests/fallback.rs",
            "#[test]\nfn plain() {\n    assert_eq!(\"plain path\".len(), 10);\n}\n",
        ),
    ]);
}

#[test]
fn c4_reach_coverage() {
    let t = Tree::new(Repo::Engine);
    let lib = "pub fn a() {\n    unsafe { run() }\n}\npub fn b() {\n    unsafe { run() }\n}\n";
    t.write("crates/aion-vk-sys/src/lib.rs", lib);
    let file = fs::canonicalize(&t.root)
        .unwrap()
        .join("crates/aion-vk-sys/src/lib.rs");
    let json = format!(
        "{{\"data\": [{{\"files\": [{{\"filename\": \"{}\", \"segments\": [[1, 12, 1, true, true, false], [2, 5, 1, true, true, false], [3, 2, 0, false, false, false], [4, 12, 0, true, true, false], [5, 5, 0, true, true, false], [6, 2, 0, false, false, false]]}}]}}]}}",
        file.display()
    );
    let cov = t.root.join("cov.json");
    fs::write(&cov, json).unwrap();
    let found: Vec<(Rule, PathBuf, u32)> = reach(&t.root, Repo::Engine, &[cov])
        .unwrap()
        .into_iter()
        .map(|f| (f.rule, f.path, f.line))
        .collect();
    assert_eq!(
        found,
        [(
            Rule::Reach,
            PathBuf::from("crates/aion-vk-sys/src/lib.rs"),
            5
        )]
    );
}

#[test]
fn c5_suppressions() {
    let t = Tree::new(Repo::Game);
    let p = "crates/app/src/main.rs";
    let al = "al";
    let ex = "ex";
    for (text, line) in [
        (
            format!("fn main() {{}}\n#[{al}low(dead_code)]\nfn f() {{}}\n"),
            2,
        ),
        (
            format!("#![{al}low(\n    unused_imports)]\nfn main() {{}}\n"),
            1,
        ),
        (
            format!(
                "fn main() {{}}\n#[cfg_attr(not(feature = \"lab\"), {al}low(unused_variables))]\nfn f() {{}}\n"
            ),
            2,
        ),
        (
            format!("fn main() {{}}\n#[{ex}pect(dead_code)]\nfn f() {{}}\n"),
            2,
        ),
        (format!("#![warn({}_docs)]\nfn main() {{}}\n", "missing"), 1),
        (format!("#![{al}low(warnings)]\nfn main() {{}}\n"), 1),
        (
            "fn main() {}\n#[test]\n#[ignore]\nfn t() {}\n".to_string(),
            3,
        ),
        (
            format!("fn main() {{\n    let _ = \"#![{al}low(unused_imports)]\";\n}}\n"),
            2,
        ),
    ] {
        t.plant(&[(p, &text)], &[(Rule::Suppress, p, line)]);
    }
    let attr = format!(
        "fn main() {{}}\n#[{}]\nfn f() {{}}\n",
        join(&["depre", "cated"])
    );
    t.plant(
        &[(p, &attr)],
        &[(Rule::Suppress, p, 2), (Rule::Gravestone, p, 2)],
    );
    t.plant(
        &[(
            "crates/app/Cargo.toml",
            &format!("{APP}\n[package.metadata]\n{}_docs = 1\n", "missing"),
        )],
        &[(Rule::Suppress, "crates/app/Cargo.toml", 10)],
    );
    t.plant(
        &[(
            "Cargo.toml",
            &WORKSPACE.replace("dead_code = \"deny\"", "dead_code = \"allow\""),
        )],
        &[(Rule::Suppress, "Cargo.toml", 8)],
    );
    t.control(&[(
        p,
        "#![allow(clippy::arithmetic_side_effects)]\n#[allow(non_camel_case_types)]\nstruct a_b;\nfn main() {}\n",
    )]);
    let depr = join(&["depre", "cated"]);
    for cond in ["target_os = \"linux\"", "feature = \"gpu\""] {
        t.plant(
            &[(
                p,
                &format!("fn main() {{}}\n#[test]\n#[cfg_attr({cond}, ignore = \"requires a GPU\")]\nfn t() {{}}\n"),
            )],
            &[(Rule::Suppress, p, 3)],
        );
        t.plant(
            &[(
                p,
                &format!("fn main() {{}}\n#[cfg_attr({cond}, {depr})]\nfn f() {{}}\n"),
            )],
            &[(Rule::Suppress, p, 2), (Rule::Gravestone, p, 2)],
        );
        t.control(&[(
            p,
            &format!("fn main() {{}}\n#[test]\n#[cfg_attr({cond}, should_panic)]\nfn t() {{\n    panic!()\n}}\n"),
        )]);
    }
    t.plant(
        &[(
            p,
            "fn main() {}\n#[test]\n#[cfg_attr(unix, cfg_attr(target_arch = \"x86_64\", ignore))]\nfn t() {}\n",
        )],
        &[(Rule::Suppress, p, 3)],
    );
}

#[test]
fn c5_masked_flakes() {
    let t = Tree::new(Repo::Engine);
    let pending = join(&["to", "do"]);
    let broken = join(&["fix", "me"]);
    let js = "web/tests/a.test.js";
    for (text, line, marker) in [
        ("test.skip('a', () => {})\n".to_string(), 1, false),
        ("it.only('a', () => {})\n".to_string(), 1, false),
        (format!("describe.{pending}('a')\n"), 1, true),
        (format!("suite.{broken}('a', () => {{}})\n"), 1, true),
        ("test.describe.skip('a', () => {})\n".to_string(), 1, false),
        ("test('a', {skip: true}, () => {})\n".to_string(), 1, false),
        (
            "test('a', { only: true }, () => {})\n".to_string(),
            1,
            false,
        ),
        (
            format!("test('a', {{{pending}: true}}, () => {{}})\n"),
            1,
            true,
        ),
        (
            "test('a', {skip: 'slow'}, () => {})\n".to_string(),
            1,
            false,
        ),
        ("test('a', {retry: 2}, () => {})\n".to_string(), 1, false),
        (
            "describe('a', function () {\n  this.retries(3)\n})\n".to_string(),
            2,
            false,
        ),
    ] {
        let mut want = vec![(Rule::Suppress, js, line)];
        if marker {
            want.push((Rule::Marker, js, line));
        }
        t.plant(&[(js, &text)], &want);
    }
    for config in ["playwright.config.js", "web/vitest.config.mjs"] {
        t.plant(
            &[
                (config, "export default {\n  'retries': 2,\n}\n"),
                ("README.md", &format!("Runs {config}.\n")),
            ],
            &[(Rule::Suppress, config, 2)],
        );
    }
    let wf = ".github/workflows/x.yml";
    let job = |steps: &str| format!("on: push\njobs:\n  a:\n    runs-on: x\n    steps:\n{steps}");
    for (steps, line) in [
        (
            "      - run: |\n          npx playwright test --retries=2\n",
            7,
        ),
        ("      - run: cargo nextest run --retries 2\n", 6),
        (
            "      - run: >-\n          pytest\n          --reruns 3\n",
            8,
        ),
        (
            "      - name: b\n        run: cargo nextest run --rerun-failed\n",
            7,
        ),
        (
            "      - run: sh -c \"npx playwright test --retries=2\"\n",
            6,
        ),
        ("      - run: b\n        continue-on-error: true\n", 7),
        ("      - run: b\n        \"continue-on-error\": true\n", 7),
    ] {
        t.plant(&[(wf, &job(steps))], &[(Rule::Suppress, wf, line)]);
    }
    t.plant(
        &[(
            wf,
            "on: push\njobs:\n  a:\n    runs-on: x\n    continue-on-error: true\n    steps:\n      - run: b\n",
        )],
        &[(Rule::Suppress, wf, 5)],
    );
    let sh = "tools/ci.sh";
    t.plant(
        &[
            (sh, "#!/bin/sh\nnode --test --test-retries=1 web/tests\n"),
            ("README.md", "Runs tools/ci.sh.\n"),
        ],
        &[(Rule::Suppress, sh, 2)],
    );
    let pkg = "web/package.json";
    t.plant(
        &[(
            pkg,
            "{\n  \"scripts\": {\n    \"build\": \"node build.js\",\n    \"test\": \"npx playwright test --retries 2\"\n  }\n}\n",
        )],
        &[(Rule::Suppress, pkg, 4)],
    );
    t.plant(
        &[(
            pkg,
            "{\n  \"scripts\": {\n    \"test\": \"sh -c 'mocha --retries 2'\"\n  }\n}\n",
        )],
        &[(Rule::Suppress, pkg, 3)],
    );
    let nextest = ".config/nextest.toml";
    for (text, line) in [
        ("[profile.default]\nretries = 2\n", 2),
        (
            "[profile.ci]\nretries = { backoff = \"fixed\", count = 2 }\n",
            2,
        ),
        (
            "[[profile.default.overrides]]\nfilter = \"test(a)\"\nretries = 3\n",
            3,
        ),
        (
            "[profile.default]\noverrides = [{ filter = \"test(slow)\", retries = 2 }]\n",
            2,
        ),
        (
            "[profile.default]\noverrides = [\n  { filter = \"test(a)\", slow-timeout = \"60s\" },\n  { filter = \"test(b)\", retries = { backoff = \"fixed\", count = 2 } },\n]\n",
            4,
        ),
        ("[profile.ci.retries]\ncount = 2\n", 1),
    ] {
        t.plant(&[(nextest, text)], &[(Rule::Suppress, nextest, line)]);
    }
    t.control(&[(
        nextest,
        "[profile.default]\noverrides = [{ filter = \"test(retries)\", slow-timeout = \"60s\" }]\n",
    )]);
    t.control(&[(js, "const reruns = 1\n")]);
    t.control(&[(
        "web/src/net.js",
        "export const fetchOptions = { retries: 3 }\nexport const it = { skip() {} }\nit.skip()\n",
    )]);
    t.control(&[(
        "crates/app/build.rs",
        "fn main() {\n    println!(\"cargo:rerun-if-changed=build.rs\");\n    let reruns = 1;\n    let _ = reruns;\n}\n",
    )]);
    t.control(&[(
        wf,
        &job(
            "      - run: echo cargo:rerun-if-changed=build.rs\n      - run: |\n          reruns=2\n          cargo test --locked -- --nocapture \"$reruns\"\n",
        ),
    )]);
    t.control(&[(nextest, "[profile.default]\nslow-timeout = \"60s\"\n")]);
}

#[test]
fn c5_run_values_are_shell() {
    let t = Tree::new(Repo::Game);
    let wf = ".github/workflows/x.yml";
    let job = |steps: &str| format!("on: push\njobs:\n  a:\n    runs-on: x\n    steps:\n{steps}");
    for (steps, line) in [
        ("      - run: \"cargo nextest run --retries 2\"\n", 6),
        ("      - run: 'node --test --test-retries=1'\n", 6),
        ("      - run: 'echo ''a'' --retries 2'\n", 6),
        (
            "      - run: \"cargo nextest run\n          --retries 2\"\n",
            7,
        ),
        ("      - run: cargo nextest run\n          --retries 2\n", 7),
        ("      - run:\n          cargo nextest run --retries 2\n", 7),
        (
            "      - run:\n          \"cargo nextest run --retries 2\"\n",
            7,
        ),
        (
            "      - run: |\n          echo a\n        \"continue-on-error\": true\n",
            8,
        ),
        (
            "      - run: >-\n          echo a\n        continue-on-error: true\n",
            8,
        ),
    ] {
        t.plant(&[(wf, &job(steps))], &[(Rule::Suppress, wf, line)]);
    }
    t.control(&[(
        wf,
        &job(
            "      - run: echo continue-on-error\n      - run: \"cargo test --locked\"\n      - name: a\n        run: |\n          echo a\n        shell: bash\n",
        ),
    )]);
    t.control(&[(
        wf,
        "on: push\ndefaults:\n  run:\n    shell: bash\njobs:\n  a:\n    runs-on: x\n    steps:\n      - run: echo a\n",
    )]);
}

#[test]
fn c5_js_tests_have_no_skip() {
    let t = Tree::new(Repo::Engine);
    let pending = join(&["to", "do"]);
    let broken = join(&["fix", "me"]);
    let js = "web/tests/a.test.js";
    for (text, line, marker) in [
        (
            "const name = 'render'\nfunction render() {}\ntest.skip(name, render)\n".to_string(),
            3,
            false,
        ),
        (
            "function render() {}\ntest.skip(render)\n".to_string(),
            2,
            false,
        ),
        (
            "test.skip(process.platform !== 'darwin', 'Metal required')\n".to_string(),
            1,
            false,
        ),
        ("test.skip()\n".to_string(), 1, false),
        (
            "test('render', t => {\n  try {\n    return t.skip('flaky')\n  } finally {\n    done()\n  }\n})\n"
                .to_string(),
            3,
            false,
        ),
        (
            "test('render', function () {\n  this.skip('flaky')\n})\n".to_string(),
            2,
            false,
        ),
        (
            "test('render', t => {\n  if (process.env.GPU) return render()\n  t.skip('no GPU')\n})\n"
                .to_string(),
            3,
            false,
        ),
        (
            "test('render', t => {\n  if (!gpu) { t.skip(reason); return }\n})\n".to_string(),
            2,
            false,
        ),
        (
            "test('render', t => {\n  if (!process.env.GPU) return t.skip('no GPU')\n})\n"
                .to_string(),
            2,
            false,
        ),
        (
            "test('render', t => {\n  gpu || t.skip(reason)\n})\n".to_string(),
            2,
            false,
        ),
        (
            "test('render', t => {\n  const r = gpu ? null : t.skip(reason)\n})\n".to_string(),
            2,
            false,
        ),
        (
            "test('render', t => {\n  const state = { t }\n  state.t.skip(2)\n})\n".to_string(),
            3,
            false,
        ),
        (
            "test('render', t => { t.skip('flaky'); return })\n".to_string(),
            1,
            false,
        ),
        (
            "test('a', async t => {\n  await t.test('b', st => {\n    st.skip('flaky')\n  })\n})\n"
                .to_string(),
            3,
            false,
        ),
        (
            format!("test('render', async (t) => {{\n  t.{pending}('later')\n}})\n"),
            2,
            true,
        ),
        (
            format!("test('render', t => {{\n  t.{broken}()\n}})\n"),
            2,
            true,
        ),
        (
            "test('render', {skip: 'win32' === process.platform}, () => {})\n".to_string(),
            1,
            false,
        ),
        (
            "const reason = !gpu && 'no GPU'\ntest('render', {skip: reason}, () => {})\n"
                .to_string(),
            2,
            false,
        ),
        (
            "const skip = !gpu\ntest('render', {skip}, () => {})\n".to_string(),
            2,
            false,
        ),
        (
            "test('render', {skip: (true)}, () => {})\n".to_string(),
            1,
            false,
        ),
        (
            "test('render', {skip: false}, () => {})\n".to_string(),
            1,
            false,
        ),
        (
            "test('render', {concurrency: 1, only: 0}, () => {})\n".to_string(),
            1,
            false,
        ),
        (
            "test('render', {...base, 'skip': gpu}, () => {})\n".to_string(),
            1,
            false,
        ),
        (
            "test('render', {\n  skip() {\n    return true\n  },\n}, () => {})\n".to_string(),
            2,
            false,
        ),
        (
            "test('a', async t => {\n  await t.test('b', {skip: !gpu}, () => {})\n})\n"
                .to_string(),
            2,
            false,
        ),
        (
            "describe({skip: !gpu}, () => {})\n".to_string(),
            1,
            false,
        ),
        (
            "test('render', { ...(gpu ? {} : {skip: 'no GPU'}) }, render)\n".to_string(),
            1,
            false,
        ),
        (
            "test('render', ({skip: !gpu}), render)\n".to_string(),
            1,
            false,
        ),
        (
            "test('render', Object.assign({}, {skip: !gpu}), render)\n".to_string(),
            1,
            false,
        ),
    ] {
        let mut want = vec![(Rule::Suppress, js, line)];
        if marker {
            want.push((Rule::Marker, js, line));
        }
        t.plant(&[(js, &text)], &want);
    }
}

#[test]
fn c5_node_test_files() {
    let t = Tree::new(Repo::Engine);
    for path in [
        "web/a.spec.js",
        "web/a-test.js",
        "web/a_test.js",
        "web/test-a.js",
        "web/test.js",
        "test/a.mjs",
        "web/test/helpers/b.js",
    ] {
        t.plant(
            &[
                (path, "test.skip('a', () => {})\n"),
                ("README.md", &format!("Runs {path}.\n")),
            ],
            &[(Rule::Suppress, path, 1)],
        );
    }
    for path in [
        "web/src/latest.js",
        "web/attest.js",
        "web/fixtures/a.test.js.txt",
    ] {
        t.control(&[(
            path,
            "export const it = { skip() {} }\nit.skip('a', () => {})\n",
        )]);
    }
}

#[test]
fn c5_skip_data_and_reads_stay_legal() {
    let t = Tree::new(Repo::Engine);
    t.control(&[(
        "web/tests/a.test.js",
        "import assert from 'node:assert'\ntest('request', () => {\n  const event = {skip: Boolean(1), only: 0}\n  assert.deepEqual(event, {skip: true})\n  assert.deepEqual(parse('a'), {name: 'a', skip, only: []})\n  assert.equal(event.skip, true)\n  assert.equal(result.retry, false)\n  assert.equal(config.retries, 0)\n})\n",
    )]);
}

#[test]
fn c7_markers() {
    let t = Tree::new(Repo::Game);
    let mark = join(&["TO", "DO"]);
    t.plant(
        &[("x.md", &format!("Text.\n{mark}: a\n"))],
        &[(Rule::Marker, "x.md", 2)],
    );
    let p = "crates/app/src/main.rs";
    t.plant(
        &[(p, &format!("fn main() {{\n    let _ = \"{mark}\";\n}}\n"))],
        &[(Rule::Marker, p, 2)],
    );
    t.plant(
        &[(
            p,
            &format!("fn main() {{\n    let my_{mark} = 1;\n    let _ = my_{mark};\n}}\n"),
        )],
        &[(Rule::Marker, p, 2), (Rule::Marker, p, 3)],
    );
    t.plant(
        &[(
            p,
            &format!("fn main() {{\n    {}!()\n}}\n", join(&["to", "do"])),
        )],
        &[(Rule::Marker, p, 2)],
    );
    let sh = "tools/ci.sh";
    t.plant(
        &[
            (
                sh,
                &format!(
                    "#!/bin/sh\ntool --{}Items\ntool --{}Count=1\n",
                    join(&["to", "do"]),
                    join(&["fix", "me"])
                ),
            ),
            ("README.md", "Runs tools/ci.sh.\n"),
        ],
        &[(Rule::Marker, sh, 2), (Rule::Marker, sh, 3)],
    );
    t.control(&[(
        "x.md",
        &format!("{mark}S and {} are words.\n", join(&["to", "dos"])),
    )]);
}

#[test]
fn c8_gravestones() {
    let t = Tree::new(Repo::Engine);
    let phrases = [
        join(&["leg", "acy"]),
        join(&["Depre", "cated"]),
        join(&["for", "merly"]),
        join(&["no lon", "ger"]),
        join(&["us", "ed to"]),
        join(&["was re", "moved"]),
        join(&["has been re", "moved"]),
        join(&["histor", "ical"]),
        join(&["kept **for** compat", "ibility"]),
        join(&["for_compat", "ibility"]),
        join(&["backward-compat", "ible"]),
        join(&["Backwards Compat", "ibility"]),
        join(&["previ", "ously"]),
        join(&["obso", "lete"]),
        join(&["super", "seded"]),
        join(&["sta", "nd-in"]),
        join(&["port pl", "an"]),
        join(&["old for", "mat"]),
        join(&["review F", "2"]),
        join(&["VK", "G-12"]),
        join(&["Gemini Ne", "on"]),
        join(&["Fab", "le"]),
        join(&["Ast", "ra"]),
        join(&["Cla", "ude"]),
        join(&["target/ne", "on"]),
        join(&["wor", "karound"]),
        join(&["Wor", "karounds"]),
        join(&["work a", "round"]),
        join(&["Ha", "cky"]),
        join(&["tempor", "ary"]),
        join(&["Tempor", "arily"]),
        join(&["for n", "ow"]),
        join(&["just in c", "ase"]),
        join(&["Just **in** c", "ase"]),
    ];
    for phrase in &phrases {
        t.plant(
            &[("x.md", &format!("Text.\n{phrase} here.\n"))],
            &[(Rule::Gravestone, "x.md", 2)],
        );
    }
    t.plant(
        &[("x.md", &format!("Text.\n{} here.\n", join(&["ha", "ck"])))],
        &[(Rule::Gravestone, "x.md", 2), (Rule::Marker, "x.md", 2)],
    );
    let p = "crates/app/src/main.rs";
    t.plant(
        &[(
            p,
            &format!(
                "fn main() {{\n    let {}_mode = 1;\n}}\n",
                join(&["leg", "acy"])
            ),
        )],
        &[(Rule::Gravestone, p, 2)],
    );
    for (ident, string, marker) in [
        (join(&["wor", "karound_flag"]), join(&["a ha", "ck"]), true),
        (join(&["fo", "rNow"]), join(&["tempor", "ary"]), false),
        (
            join(&["just_in_c", "ase"]),
            join(&["work-a", "round"]),
            false,
        ),
    ] {
        let mut want = vec![
            (Rule::Gravestone, p, 2),
            (Rule::Gravestone, p, 2),
            (Rule::Gravestone, p, 3),
        ];
        if marker {
            want.push((Rule::Marker, p, 2));
        }
        t.plant(
            &[(
                p,
                &format!(
                    "fn main() {{\n    let {ident} = \"{string}\";\n    let _ = {ident};\n}}\n"
                ),
            )],
            &want,
        );
    }
    t.control(&[(
        "x.md",
        "A workspace holds work, and now and then, case by case, just one shack.\n",
    )]);
    let loop_head = join(&["fo", "r "]);
    t.control(&[(
        p,
        &format!(
            "fn main() {{\n    let frames = [1];\n    {loop_head}&now in &frames {{\n        let _ = now;\n    }}\n}}\n"
        ),
    )]);
    t.plant(
        &[(
            p,
            &format!(
                "fn main() {{\n    let _ = \"a\nb {}\";\n}}\n",
                join(&["fo", "r now"])
            ),
        )],
        &[(Rule::Gravestone, p, 3)],
    );
    t.plant(
        &[("x.md", &format!("Pinned at {}.\n", join(&["868d", "495"])))],
        &[(Rule::Gravestone, "x.md", 1)],
    );
    t.plant(
        &[("x.md", "See [a](missing.md).\n")],
        &[(Rule::Gravestone, "x.md", 1)],
    );
    let orig = join(&["web/x-or", "ig.js"]);
    t.plant(&[(&orig, "let a = 1\n")], &[(Rule::Gravestone, &orig, 0)]);
    let dir = join(&["reference/base", "line"]);
    let file = format!("{dir}/a.json");
    t.plant(&[(&file, "{}\n")], &[(Rule::Gravestone, &dir, 0)]);
    t.control(&[(
        "x.md",
        "# Input\n\nThe [manifest](crates/app/Cargo.toml) and [root](./) are current.\n",
    )]);
    let xml = vk_xml();
    t.write("crates/aion-vk-sys/registry/vk.xml", "");
    fs::write(t.root.join("crates/aion-vk-sys/registry/vk.xml"), xml).unwrap();
    t.expect(&[]);
    let generated = "crates/aion-vk-sys/src/generated/bitmasks.rs";
    let word = join(&["TEMPO", "RARY"]);
    t.control(&[(
        generated,
        &format!("pub const {word}: u32 = 1;\npub const VK_FENCE_IMPORT_{word}_BIT: u32 = 1;\n"),
    )]);
    t.plant(
        &[(
            generated,
            &format!("pub const {word}_{}: u32 = 1;\n", join(&["LEG", "ACY"])),
        )],
        &[
            (Rule::Gravestone, generated, 1),
            (Rule::Gravestone, generated, 1),
        ],
    );
    t.plant(
        &[(
            "crates/aion-vk-sys/src/lib.rs",
            &format!("pub const {word}: u32 = 1;\n"),
        )],
        &[(Rule::Gravestone, "crates/aion-vk-sys/src/lib.rs", 1)],
    );
}

#[test]
fn c9_game_wasm_crates() {
    let game = Tree::new(Repo::Game);
    let engine = Tree::new(Repo::Engine);
    let manifest = "crates/app/Cargo.toml";
    let lock = "native/Cargo.lock";
    for name in ["aion-wasm", "wasm-bindgen", "web-sys", "js-sys"] {
        let dep = format!(
            "{APP}\n[target.'cfg(unix)'.dependencies]\nbridge = {{ package = \"{name}\", version = \"1\" }}\n"
        );
        let package = format!("[[package]]\nname = \"{name}\"\n");
        let local = APP.replace("\"app\"", &format!("\"{name}\""));
        let path = format!("crates/{name}/Cargo.toml");
        game.plant(&[(&path, &local)], &[(Rule::Dependency, &path, 2)]);
        engine.control(&[(&path, &local)]);
        let files = [
            (manifest, dep.as_str()),
            ("crates/app/src/main.rs", "use bridge as _;\nfn main() {}\n"),
            (lock, package.as_str()),
        ];
        game.plant(
            &files,
            &[
                (Rule::Dependency, manifest, 10),
                (Rule::Dependency, lock, 2),
            ],
        );
        engine.control(&files);
    }
}

#[test]
fn c9_dependencies() {
    let g = Tree::new(Repo::Game);
    let dep = |rev: char| {
        format!(
            "{APP}\n[dependencies]\naion-core = {{ git = \"{ENGINE_REV}\", rev = \"{}\" }}\n",
            rev.to_string().repeat(40)
        )
    };
    let main = (
        "crates/app/src/main.rs",
        "use aion_core as _;\nfn main() {}\n",
    );
    g.control(&[("crates/app/Cargo.toml", &dep('a')), main]);
    g.plant(
        &[
            ("crates/app/Cargo.toml", &dep('a')),
            main,
            ("crates/b/Cargo.toml", &dep('b').replace("\"app\"", "\"b\"")),
            (
                "crates/b/src/main.rs",
                "use aion_core as _;\n\nfn main() {}\n",
            ),
        ],
        &[
            (Rule::Dependency, "crates/app/Cargo.toml", 10),
            (Rule::Dependency, "crates/b/Cargo.toml", 10),
        ],
    );
    g.plant(
        &[
            ("crates/app/Cargo.toml", &dep('a')),
            main,
            (
                "tools/x/Cargo.lock",
                &format!(
                    "[[package]]\nname = \"aion-core\"\nsource = \"git+{ENGINE_REV}?rev={c}#{c}\"\n",
                    c = "c".repeat(40)
                ),
            ),
        ],
        &[
            (Rule::Dependency, "crates/app/Cargo.toml", 10),
            (Rule::Dependency, "tools/x/Cargo.lock", 3),
        ],
    );
    g.plant(
        &[
            (
                "crates/app/Cargo.toml",
                &format!("{APP}\n[dependencies]\naion-core = {{ git = \"{ENGINE_REV}\", branch = \"main\" }}\n"),
            ),
            main,
        ],
        &[(Rule::Dependency, "crates/app/Cargo.toml", 10)],
    );
    g.plant(
        &[(
            "Cargo.lock",
            "[[package]]\nname = \"whisker-game\"\n\n[[package]]\nname = \"whisker-game\"\n",
        )],
        &[
            (Rule::Dependency, "Cargo.lock", 2),
            (Rule::Dependency, "Cargo.lock", 5),
        ],
    );
    g.plant(
        &[(
            "crates/app/Cargo.toml",
            &format!("{APP}\n[dependencies]\nserde = \"1\"\n"),
        )],
        &[(Rule::Dependency, "crates/app/Cargo.toml", 10)],
    );
    let switch = |table: &str, features: &str| {
        format!(
            "{APP}\n[{table}]\naion-build = {{ git = \"{ENGINE_REV}\", rev = \"{}\"{features} }}\n",
            "a".repeat(40)
        )
    };
    let dev = ", features = [\"dev\"]";
    g.control(&[("crates/app/Cargo.toml", &switch("dev-dependencies", dev))]);
    g.plant(
        &[("crates/app/Cargo.toml", &switch("dependencies", dev))],
        &[(Rule::Dependency, "crates/app/Cargo.toml", 10)],
    );
    g.plant(
        &[("crates/app/Cargo.toml", &switch("dev-dependencies", ""))],
        &[(Rule::Dependency, "crates/app/Cargo.toml", 10)],
    );
    let e = Tree::new(Repo::Engine);
    e.plant(
        &[("tools/test-x.mjs", "let a = 1\n")],
        &[(Rule::Dependency, "tools/test-x.mjs", 0)],
    );
    g.plant(
        &[
            (
                "crates/app/Cargo.toml",
                &format!("{APP}\n[dependencies]\nwinit = \"0.30\"\n"),
            ),
            ("crates/app/src/main.rs", "use winit as _;\nfn main() {}\n"),
        ],
        &[(Rule::Dependency, "crates/app/Cargo.toml", 10)],
    );
    let render = format!(
        "{WORKSPACE}\n[workspace.dependencies]\nrender = {{ package = \"wgpu\", version = \"30\" }}\n"
    );
    let uses = ("crates/app/src/main.rs", "use render as _;\nfn main() {}\n");
    for table in ["dependencies", "target.'cfg(unix)'.dependencies"] {
        let inherits = format!("{APP}\n[{table}]\nrender.workspace = true\n");
        g.plant(
            &[
                ("Cargo.toml", &render),
                ("crates/app/Cargo.toml", &inherits),
                uses,
            ],
            &[
                (Rule::Dependency, "Cargo.toml", 11),
                (Rule::Dependency, "crates/app/Cargo.toml", 10),
            ],
        );
        g.plant(
            &[
                ("Cargo.toml", &render),
                (
                    "crates/app/Cargo.toml",
                    &inherits.replace("\"app\"", "\"whisker-metal\""),
                ),
                uses,
            ],
            &[
                (Rule::Dependency, "Cargo.toml", 11),
                (Rule::Dependency, "crates/app/Cargo.toml", 10),
            ],
        );
    }
    let rooted = format!(
        "[package]\nname = \"root\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lints]\nworkspace = true\n\n{WORKSPACE}"
    );
    for root in [WORKSPACE.to_string(), rooted] {
        let at = root.lines().count() as u32 + 3;
        for banned in ["wgpu", "naga"] {
            for declared in [
                format!("{banned} = \"30\""),
                format!("render = {{ package = \"{banned}\", version = \"30\" }}"),
                format!("render.package = \"{banned}\"\nrender.version = \"30\""),
            ] {
                g.plant(
                    &[(
                        "Cargo.toml",
                        &format!("{root}\n[workspace.dependencies]\n{declared}\n"),
                    )],
                    &[(Rule::Dependency, "Cargo.toml", at)],
                );
            }
            g.plant(
                &[(
                    "Cargo.toml",
                    &format!("{root}\n[workspace.dependencies.{banned}]\nversion = \"30\"\n"),
                )],
                &[(Rule::Dependency, "Cargo.toml", at)],
            );
        }
        g.control(&[(
            "Cargo.toml",
            &format!("{root}\n[workspace.dependencies]\nanyhow = \"1\"\nrender = {{ package = \"objc2-metal\", version = \"0.3\" }}\n"),
        )]);
    }
    for banned in ["wgpu", "wgpu-core", "wgpu-hal", "wgpu-types", "naga"] {
        let ident = banned.replace('-', "_");
        let main = format!("use {ident} as _;\nfn main() {{}}\n");
        for package in ["app", "aion-metal", "aion-capture", "whisker-metal"] {
            g.plant(
                &[
                    (
                        "crates/app/Cargo.toml",
                        &format!("{APP}\n[dependencies]\n{banned} = \"30\"\n")
                            .replace("\"app\"", &format!("\"{package}\"")),
                    ),
                    ("crates/app/src/main.rs", &main),
                ],
                &[(Rule::Dependency, "crates/app/Cargo.toml", 10)],
            );
        }
        g.plant(
            &[(
                "Cargo.lock",
                &format!("[[package]]\nname = \"app\"\n\n[[package]]\nname = \"{banned}\"\n"),
            )],
            &[(Rule::Dependency, "Cargo.lock", 5)],
        );
    }
    e.control(&[
        (
            "web/package.json",
            "{\"scripts\": {\"test\": \"node --test tests/*.test.mjs\"}}\n",
        ),
        ("web/tests/a.test.mjs", "let a = 1\n"),
    ]);
    e.control(&[
        (
            "tools/web-output/Cargo.toml",
            &format!("{}\n[dependencies]\naion-input = {{ path = \"../../crates/aion-input\" }}\n", APP.replace("\"app\"", "\"web-output\"")),
        ),
        (
            "tools/web-output/src/main.rs",
            "fn main() {\n    let package = \"aion-input\";\n    println!(\"cargo metadata {package}\");\n}\n",
        ),
    ]);
}

#[test]
fn c10_duplicates() {
    let t = Tree::new(Repo::Engine);
    t.plant(
        &[("a.md", "Same text.\n"), ("docs/b.md", "Same text.\n")],
        &[
            (Rule::Duplicate, "a.md", 0),
            (Rule::Duplicate, "docs/b.md", 0),
        ],
    );
    let digest = "ab".repeat(32);
    t.plant(
        &[
            ("a.md", &format!("Digest {digest}.\n")),
            ("docs/b.md", &format!("Value {digest}.\n")),
        ],
        &[
            (Rule::Duplicate, "a.md", 1),
            (Rule::Duplicate, "docs/b.md", 1),
        ],
    );
    t.control(&[
        (
            "crates/aion-vk-sys/src/generated/a.rs",
            &format!("const D: &str = \"{digest}\";\n"),
        ),
        (
            "crates/aion-vk-sys/gen/b.rs",
            &format!("const E: &str = \"{digest}\";\n"),
        ),
    ]);
}

#[test]
fn c11_portable_math() {
    for repo in [Repo::Engine, Repo::Game] {
        let t = Tree::new(repo);
        let p = "crates/app/src/main.rs";
        for (body, line) in [
            ("fn main() {\n    let _ = 0.5_f32.sin();\n}\n", 2),
            (
                "fn main() {\n    let x = 2.0_f64;\n    let _ = x\n        .powi(3);\n}\n",
                4,
            ),
            ("fn main() {\n    let _ = f64::exp(1.0);\n}\n", 2),
            ("fn main() {\n    let _ = <f32>::ln(2.0);\n}\n", 2),
            (
                "fn main() {\n    let _: Vec<f32> = [1.0_f32].into_iter().map(f32::cos).collect();\n}\n",
                2,
            ),
            (
                "fn main() {\n    let _ = 1.0_f64.atan2(2.0).hypot(3.0);\n}\n",
                2,
            ),
        ] {
            let want: &[(Rule, &str, u32)] = if body.contains("hypot") {
                &[(Rule::Math, p, line), (Rule::Math, p, line)]
            } else {
                &[(Rule::Math, p, line)]
            };
            t.plant(&[(p, body)], want);
        }
        t.plant(
            &[(
                "crates/app/tests/t.rs",
                "#[test]\nfn t() {\n    assert!(1.0_f64.log2() > 0.0);\n}\n",
            )],
            &[(Rule::Math, "crates/app/tests/t.rs", 3)],
        );
        t.control(&[(
            p,
            "struct S {\n    sin: f32,\n}\nfn sin(x: f32) -> f32 {\n    x\n}\nfn main() {\n    let s = S { sin: 0.5 };\n    let _ = (sin(s.sin).sqrt(), \"x.sin()\", f32::MAX.mul_add(0.0, 1.0));\n}\n",
        )]);
        let uses = (p, "use glam as _;\nfn main() {}\n");
        let member = |dep: &str| format!("{APP}\n[dependencies]\n{dep}\n");
        let root = |dep: &str| format!("{WORKSPACE}\n[workspace.dependencies]\n{dep}\n");
        t.plant(
            &[("crates/app/Cargo.toml", &member("glam = \"0.32\"")), uses],
            &[(Rule::Math, "crates/app/Cargo.toml", 10)],
        );
        t.plant(
            &[
                ("crates/app/Cargo.toml", &member("glam.workspace = true")),
                ("Cargo.toml", &root("glam = \"0.32\"")),
                uses,
            ],
            &[(Rule::Math, "crates/app/Cargo.toml", 10)],
        );
        t.control(&[
            (
                "crates/app/Cargo.toml",
                &member("glam = { version = \"0.32\", features = [\"libm\"] }"),
            ),
            uses,
        ]);
        t.control(&[
            ("crates/app/Cargo.toml", &member("glam.workspace = true")),
            (
                "Cargo.toml",
                &root("glam = { version = \"0.32\", features = [\"libm\"] }"),
            ),
            uses,
        ]);
        t.control(&[
            (
                "crates/app/Cargo.toml",
                &member("glam = { workspace = true, features = [\"libm\"] }"),
            ),
            ("Cargo.toml", &root("glam = \"0.32\"")),
            uses,
        ]);
    }
}

#[test]
fn c2_language_comment_forms() {
    let t = Tree::new(Repo::Engine);
    t.plant(
        &[
            ("tools/x.sh", "echo \"$(echo ok # hidden\n)\"\n"),
            ("x.md", "Run `sh tools/x.sh`.\n"),
        ],
        &[(Rule::Comment, "tools/x.sh", 1)],
    );
    t.control(&[
        ("tools/x.sh", "echo \"# shown $(echo '#' ok)\"\n"),
        ("x.md", "Run `sh tools/x.sh`.\n"),
    ]);
    t.plant(
        &[(
            "web/a.js",
            "export const s = String.raw`void main() { // hidden\n}`\n",
        )],
        &[(Rule::Comment, "web/a.js", 1)],
    );
    t.control(&[("web/a.js", "export const s = String.raw`a\\b`\n")]);
    t.plant(
        &[(
            "web/a.html",
            "<script type=\"text/javascript; charset=utf-8\">// hidden\n</script>\n",
        )],
        &[(Rule::Comment, "web/a.html", 1)],
    );
    t.control(&[(
        "web/a.html",
        "<script type=\"text/plain\">// shown data\n</script>\n",
    )]);
    t.plant(
        &[("x.md", "Text `a\nb` <!-- hidden --> [x](missing.md).\n")],
        &[(Rule::Comment, "x.md", 2), (Rule::Gravestone, "x.md", 2)],
    );
    t.control(&[("x.md", "Text `a <!-- shown -->\nb` and [root](./).\n")]);
}

#[test]
fn c2_safety_sections() {
    let t = Tree::new(Repo::Engine);
    let p = "crates/aion-vk-sys/src/lib.rs";
    let u = "unsafe";
    let item = format!("pub {u} trait T {{}}\n");
    t.control(&[(
        p,
        &format!("/// # Safety\n/// Implement it only for T.\n{item}"),
    )]);
    t.control(&[(
        p,
        &format!("/// # Safety\n///\n/// Implement it only for T.\n#[doc(hidden)]\n{item}")
            .replace("#[doc(hidden)]\n", ""),
    )]);
    t.control(&[
        (
            p,
            &format!("/// # Safety\n/// `x` is live.\npub {u} extern \"C\" fn f(x: u8) {{\n    let _ = x;\n}}\n"),
        ),
        ("crates/aion-vk-sys/Cargo.toml", VK_TOML),
        (
            "crates/aion-vk-sys/tests/reach.rs",
            "const SITES: &[(&str, &str, &str)] = &[(\"src/lib.rs\", \"f\", \"calls\")];\n\n#[test]\nfn calls() {\n    assert!(!SITES.is_empty());\n}\n",
        ),
    ]);
    for (text, lines) in [
        (format!("/// # Panics\n/// Never.\n{item}"), vec![1, 2]),
        (
            format!("/// Text.\n/// # Safety\n/// Live.\n{item}"),
            vec![1, 2, 3],
        ),
        (
            format!("/// # Safety\n/// Live.\n/// # Examples\n{item}"),
            vec![1, 2, 3],
        ),
        (format!("/// # Safety\n{item}"), vec![1]),
        (
            "/// # Safety\n/// Live.\npub trait T {}\n".to_string(),
            vec![1, 2],
        ),
        (
            format!("/// # Safety\n/// Live.\npub(crate) {u} trait T {{}}\n"),
            vec![1, 2],
        ),
        (
            format!("/// # Safety\n/// Live.\n\nfn g() {{}}\n{item}"),
            vec![1, 2],
        ),
        (format!("pub {u} trait T {{}} /// # Safety\n"), vec![1]),
    ] {
        let want: Vec<(Rule, &str, u32)> = lines.iter().map(|&l| (Rule::Comment, p, l)).collect();
        t.plant(&[(p, &text)], &want);
    }
    let app = "crates/app/src/main.rs";
    t.plant(
        &[(
            app,
            "/// # Safety\n/// Live.\npub trait T {}\nfn main() {}\n",
        )],
        &[(Rule::Comment, app, 1), (Rule::Comment, app, 2)],
    );
    let grave = join(&["leg", "acy"]);
    t.plant(
        &[(p, &format!("/// # Safety\n/// The {grave} rule.\n{item}"))],
        &[(Rule::Gravestone, p, 2)],
    );
}

#[test]
fn c3_shared_path_classifier() {
    let t = Tree::new(Repo::Engine);
    let u = "unsafe";
    let input_toml = "[package]\nname = \"aion-input\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lints.rust]\nunsafe_code = \"deny\"\nunused = { level = \"deny\", priority = -1 }\ndead_code = \"deny\"\n";
    let lib = "#[cfg(all(feature = \"apple\", target_os = \"macos\"))]\n#[allow(unsafe_code)]\npub mod apple;\n";
    t.write("crates/aion-input/Cargo.toml", input_toml);
    t.write("crates/aion-input/src/lib.rs", lib);
    t.write("crates/aion-input/src/apple.rs", "pub fn f() {}\n");
    t.expect(&[]);
    let lib_path = "crates/aion-input/src/lib.rs";
    let extra = "crates/aion-input/src/apple.rs_extra.rs";
    t.plant(
        &[
            (
                lib_path,
                &format!("{lib}#[allow(non_snake_case, unsafe_code)]\n#[path = \"apple.rs_extra.rs\"]\npub mod additional;\n"),
            ),
            (
                extra,
                &format!("pub fn read(x: &u8) -> u8 {{\n    {u} {{ core::ptr::read(x) }}\n}}\n"),
            ),
        ],
        &[(Rule::Unsafe, lib_path, 4), (Rule::Unsafe, extra, 2)],
    );
    t.plant(
        &[(
            lib_path,
            &format!("{lib}#[allow(non_camel_case_types, unsafe_code)]\npub mod other {{}}\n"),
        )],
        &[(Rule::Unsafe, lib_path, 4)],
    );
    let metal = "crates/aion-metal/src/x.rs";
    let block = format!("{u} extern \"C\" {{}}\n");
    t.control(&[(metal, &block)]);
    t.plant(
        &[
            (metal, &block),
            (
                "crates/app/src/main.rs",
                "#[path = \"../../aion-metal/src/x.rs\"]\nmod x;\nfn main() {}\n",
            ),
        ],
        &[(Rule::Unsafe, metal, 1)],
    );
}

#[test]
fn c3_one_export_macro() {
    let t = Tree::new(Repo::Engine);
    let p = "crates/aion-wasm/src/lib.rs";
    let u = "unsafe";
    t.plant(&[(p, "pub fn f() {}\n")], &[(Rule::Unsafe, p, 0)]);
    t.plant(
        &[(p, &WASM_LIB.replace("export {", "exports {"))],
        &[(Rule::Unsafe, p, 2)],
    );
    t.plant(
        &[(p, &format!("#[cfg(feature = \"x\")]\n{WASM_LIB}"))],
        &[(Rule::Unsafe, p, 3)],
    );
    t.plant(
        &[(
            p,
            &format!("{WASM_LIB}#[macro_export]\nmacro_rules! extra {{\n    () => {{\n        #[{u}(no_mangle)]\n        pub extern \"C\" fn surprise() {{}}\n    }};\n}}\n"),
        )],
        &[(Rule::Unsafe, p, 2), (Rule::Unsafe, p, 9)],
    );
    t.plant(
        &[(
            p,
            &WASM_LIB.replace(
                "fn aion_call() {}",
                &format!("fn aion_call() {{ {u} {{}} }}"),
            ),
        )],
        &[(Rule::Unsafe, p, 2), (Rule::Reach, p, 5)],
    );
    t.plant(
        &[(
            "crates/aion-wasm/Cargo.toml",
            "[package]\nname = \"aion-wasm\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lints.rust]\nunused = { level = \"deny\", priority = -1 }\ndead_code = \"deny\"\n",
        )],
        &[(Rule::Unsafe, "crates/aion-wasm/Cargo.toml", 0)],
    );
}

#[test]
fn c3_only_the_engine_vulkan_backend_takes_a_direct_dependency_on_vk_sys() {
    let t = Tree::new(Repo::Engine);
    let path = "crates/aion-vulkan/Cargo.toml";
    let source = "crates/aion-vulkan/src/lib.rs";
    let usage = "use aion_vk_sys as _;\n";
    let wrapper = format!(
        "{}\n[dependencies]\naion-vk-sys = {{ path = \"../aion-vk-sys\" }}\n",
        APP.replace("\"app\"", "\"aion-vulkan\"")
    );
    let native = wrapper.replace(
        "[lints]\nworkspace = true",
        "[lints.rust]\nunused = { level = \"deny\", priority = -1 }\ndead_code = \"deny\"",
    );
    t.control(&[(path, &native), (source, usage)]);
    t.plant(
        &[
            (path, &native.replace("../aion-vk-sys", "../external")),
            (source, usage),
        ],
        &[(Rule::Unsafe, path, 11)],
    );
    t.plant(
        &[
            (path, &native.replace("\"aion-vulkan\"", "\"renamed\"")),
            (source, usage),
        ],
        &[(Rule::Unsafe, path, 11)],
    );
    Tree::new(Repo::Game).plant(
        &[(path, &wrapper), (source, usage)],
        &[(Rule::Unsafe, path, 10), (Rule::Dependency, path, 10)],
    );
    let renamed = "\n[workspace.dependencies]\nraw = { package = \"aion-vk-sys\", path = \"crates/aion-vk-sys\" }\n";
    t.plant(
        &[
            ("Cargo.toml", &format!("{WORKSPACE}{renamed}")),
            (
                "crates/app/Cargo.toml",
                &format!("{APP}\n[dependencies]\nraw.workspace = true\n"),
            ),
            ("crates/app/src/main.rs", "use raw as _;\nfn main() {}\n"),
        ],
        &[
            (Rule::Unsafe, "Cargo.toml", 11),
            (Rule::Unsafe, "crates/app/Cargo.toml", 10),
        ],
    );
    t.plant(
        &[
            (
                "crates/aion-metal/Cargo.toml",
                "[package]\nname = \"aion-metal\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\naion-vk-sys = { path = \"../aion-vk-sys\" }\n\n[lints.rust]\nunused = { level = \"deny\", priority = -1 }\ndead_code = \"deny\"\n",
            ),
            ("crates/aion-metal/src/lib.rs", "use aion_vk_sys as _;\n"),
        ],
        &[(Rule::Unsafe, "crates/aion-metal/Cargo.toml", 7)],
    );
}

#[test]
fn c4_reach_regions_and_roots() {
    let t = Tree::new(Repo::Engine);
    let p = "crates/aion-vk-sys/src/lib.rs";
    let lib = "pub fn a(n: usize) {\n    let x = 1u8;\n    if n > 1 { unsafe { core::ptr::read_volatile(&x); } }\n}\n";
    t.write(p, lib);
    let col = lib.lines().nth(2).unwrap().find("unsafe").unwrap() as u32 + 1;
    let run = |root: &str, body: u32| {
        let json = format!(
            "{{\"data\": [{{\"files\": [{{\"filename\": \"{root}/{p}\", \"segments\": [[1, 26, 1, true, true, false], [3, 14, {body}, true, true, false], [3, {end}, 1, true, false, false], [4, 2, 0, false, false, false]]}}]}}]}}",
            end = col + 40
        );
        let cov = t.root.join("cov.json");
        fs::write(&cov, json).unwrap();
        reach(&t.root, Repo::Engine, &[cov])
            .unwrap()
            .into_iter()
            .map(|f| (f.rule, f.path, f.line))
            .collect::<Vec<_>>()
    };
    let missed = vec![(Rule::Reach, PathBuf::from(p), 3)];
    let here = fs::canonicalize(&t.root).unwrap().display().to_string();
    assert_eq!(run(&here, 0), missed);
    assert_eq!(run(&here, 1), []);
    assert_eq!(run("/Users/someone/checkout", 1), []);
    assert_eq!(run("/Users/someone/checkout", 0), missed);
}

#[test]
fn c4_reach_after_a_closed_branch() {
    let t = Tree::new(Repo::Engine);
    let p = "crates/aion-vk-sys/src/lib.rs";
    t.write(
        p,
        "pub fn b(n: usize) {\n    let x = 1u8;\n    if n > 1 {\n        let _ = x;\n    }\n    unsafe { core::ptr::read_volatile(&x) };\n}\n",
    );
    let run = |body: u32| {
        let json = format!(
            "{{\"data\": [{{\"files\": [{{\"filename\": \"{p}\", \"segments\": [[1, 20, 1, true, true, false], [3, 14, 1, true, true, false], [5, 5, 0, true, true, false], [5, 6, 0, false, false, false], [6, 14, {body}, true, true, false], [6, 45, 0, false, false, false], [7, 2, 0, false, false, false]]}}]}}]}}"
        );
        let cov = t.root.join("cov.json");
        fs::write(&cov, json).unwrap();
        reach(&t.root, Repo::Engine, &[cov])
            .unwrap()
            .into_iter()
            .map(|f| (f.rule, f.path, f.line))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(1), []);
    assert_eq!(run(0), [(Rule::Reach, PathBuf::from(p), 6)]);
}

#[test]
fn c4_reach_keys_literals_and_runners() {
    let t = Tree::new(Repo::Engine);
    t.write("crates/aion-vk-sys/Cargo.toml", VK_TOML);
    let lib = "pub struct A;\npub struct B;\nimpl A {\n    pub fn load() {\n        unsafe { run() }\n    }\n}\nimpl B {\n    pub fn load() {\n        unsafe { run() }\n        unsafe { run() }\n    }\n}\n";
    let rows = [
        "(\"src/lib.rs\", \"A::load\", \"loads\")",
        "(\"src/lib.rs\", \"B::load#1\", \"loads\")",
        "(\"src/lib.rs\", \"B::load#2\", \"loads\")",
    ];
    let map = |rows: &[&str]| {
        format!(
            "const SITES: &[(&str, &str, &str)] = &[{}];\n\n#[test]\nfn loads() {{\n    assert!(!SITES.is_empty());\n}}\n",
            rows.join(", ")
        )
    };
    let lib_path = "crates/aion-vk-sys/src/lib.rs";
    let map_path = "crates/aion-vk-sys/tests/reach.rs";
    t.control(&[(lib_path, lib), (map_path, &map(&rows))]);
    t.plant(
        &[(lib_path, lib), (map_path, &map(&rows[..2]))],
        &[(Rule::Reach, lib_path, 11)],
    );
    t.plant(
        &[
            (lib_path, lib),
            (
                map_path,
                &map(&[
                    rows[0],
                    rows[1],
                    rows[2],
                    "(\"src/lib.rs\", \"C::load\", \"loads\")",
                ]),
            ),
        ],
        &[(Rule::Reach, map_path, 1)],
    );
    let runner = "(\"src/lib.rs\", \"A::load\", \"appkit\")";
    let one = "pub struct A;\nimpl A {\n    pub fn load() {\n        unsafe { run() }\n    }\n}\n";
    let toml = format!("{VK_TOML}\n[[test]]\nname = \"appkit\"\nharness = false\n");
    t.control(&[
        (lib_path, one),
        (map_path, &map(&[runner])),
        ("crates/aion-vk-sys/Cargo.toml", &toml),
        (
            "crates/aion-vk-sys/tests/appkit.rs",
            "fn main() {\n    println!(\"appkit\");\n}\n",
        ),
    ]);
    t.plant(
        &[
            (lib_path, one),
            (map_path, &map(&[runner])),
            (
                "crates/aion-vk-sys/Cargo.toml",
                &toml.replace("harness = false\n", ""),
            ),
            (
                "crates/aion-vk-sys/tests/appkit.rs",
                "fn main() {\n    println!(\"appkit\");\n}\n",
            ),
        ],
        &[(Rule::Reach, map_path, 1)],
    );
    let fallback = "fn main() {\n    let x = aion_present::Capability::new(\"x\");\n    let _ = x.fallback(\"trial\");\n}\n";
    t.plant(
        &[
            ("crates/app/src/main.rs", fallback),
            (
                "crates/app/tests/dummy.rs",
                "pub const NAME: &str = \"trial run\";\n",
            ),
        ],
        &[(Rule::Reach, "crates/app/src/main.rs", 3)],
    );
    t.control(&[
        ("crates/app/src/main.rs", fallback),
        (
            "crates/app/tests/dummy.rs",
            "pub const NAME: &str = \"trial\";\n",
        ),
    ]);
}

#[test]
fn c5_level_reductions() {
    let t = Tree::new(Repo::Game);
    let p = "crates/app/src/main.rs";
    let warn = join(&["wa", "rn"]);
    let al = "al";
    for (text, line) in [
        (
            format!("fn main() {{}}\n#[{warn}(dead_code)]\nfn f() {{}}\n"),
            2,
        ),
        (format!("#![{warn}(unused)]\nfn main() {{}}\n"), 1),
        (
            format!("fn main() {{}}\n#[{al}low(clippy::all)]\nfn f() {{}}\n"),
            2,
        ),
    ] {
        t.plant(&[(p, &text)], &[(Rule::Suppress, p, line)]);
    }
    t.control(&[(p, "#![warn(clippy::pedantic)]\nfn main() {}\n")]);
    let e = Tree::new(Repo::Engine);
    let metal = "crates/aion-metal/Cargo.toml";
    let lints = |table: &str| {
        format!(
            "[package]\nname = \"aion-metal\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lints.rust]\nunused = {{ level = \"deny\", priority = -1 }}\ndead_code = \"deny\"\n{table}"
        )
    };
    e.control(&[(metal, &lints(""))]);
    for (table, line) in [
        ("unused-variables = \"allow\"\n", 9),
        (
            "\n[lints.clippy]\nall = { level = \"allow\", priority = -1 }\n",
            11,
        ),
        ("\n[lints.clippy]\nmissing_safety_doc = \"allow\"\n", 11),
    ] {
        e.plant(&[(metal, &lints(table))], &[(Rule::Suppress, metal, line)]);
    }
    e.control(&[(metal, &lints("\n[lints.clippy]\npedantic = \"warn\"\n"))]);
}

#[test]
fn c7_marker_case_and_parts() {
    let t = Tree::new(Repo::Engine);
    for word in [
        join(&["Fix", "me"]),
        join(&["To", "do"]),
        join(&["Tb", "d"]),
    ] {
        t.plant(
            &[("x.md", &format!("Text.\n{word}: later.\n"))],
            &[(Rule::Marker, "x.md", 2)],
        );
    }
    let p = "crates/app/src/main.rs";
    t.plant(
        &[(
            p,
            &format!(
                "fn main() {{\n    let my{} = 1;\n    let {}Later = 2;\n    let _ = (my{0}, {1}Later);\n}}\n",
                join(&["TO", "DO"]),
                join(&["fix", "me"])
            ),
        )],
        &[(Rule::Marker, p, 2), (Rule::Marker, p, 3), (Rule::Marker, p, 4)],
    );
    t.control(&[(
        "x.md",
        &format!(
            "{} and {} are lists.\n",
            join(&["To", "dos"]),
            join(&["TO", "DOs"])
        ),
    )]);
    t.control(&[(
        "data.js",
        "export const blob = 'aveUXXXduOu7tBd2dkXxXwr+TbD8';\n",
    )]);
}

#[test]
fn c8_tokens_and_registry_names() {
    let e = Tree::new(Repo::Engine);
    let notice = join(&["MTLDeviceWas", "RemovedNotification"]);
    let metal = "crates/aion-metal/src/window/player/removal.rs";
    e.control(&[(metal, &format!("use objc2_metal::{notice};\n"))]);
    e.plant(
        &[(metal, &format!("let message = \"{notice}\";\n"))],
        &[(Rule::Gravestone, metal, 1)],
    );
    e.plant(
        &[(metal, &format!("let {notice}Copy = false;\n"))],
        &[(Rule::Gravestone, metal, 1)],
    );
    let grave = join(&["leg", "acy"]);
    let fix = join(&["wor", "karound"]);
    e.plant(
        &[(
            "web/a.js",
            &format!("export const d = x => `{grave} ${{x}}`\nexport const e = `{fix} \\${{x}}`\n"),
        )],
        &[
            (Rule::Gravestone, "web/a.js", 1),
            (Rule::Gravestone, "web/a.js", 2),
        ],
    );
    e.control(&[("web/a.js", "export const d = x => `plain ${x}`\n")]);
    e.plant(
        &[("web/a.css", &format!(".{grave} {{ --{fix}: red; }}\n"))],
        &[
            (Rule::Gravestone, "web/a.css", 1),
            (Rule::Gravestone, "web/a.css", 1),
        ],
    );
    e.control(&[("web/a.css", ".plain { --tone: red; }\n")]);
    let xml = vk_xml();
    e.write("crates/aion-vk-sys/registry/vk.xml", "");
    fs::write(e.root.join("crates/aion-vk-sys/registry/vk.xml"), xml).unwrap();
    e.expect(&[]);
    let word = join(&["TEMPO", "RARY"]);
    let lower = word.to_lowercase();
    let generated = "crates/aion-vk-sys/src/generated/bitmasks.rs";
    e.plant(
        &[(generated, &format!("pub const FLAG: &str = \"{lower}\";\n"))],
        &[(Rule::Gravestone, generated, 1)],
    );
    let extra = "crates/aion-vk-sys/src/generated/extra.rs";
    e.plant(
        &[(extra, &format!("pub const {word}: u32 = 1;\n"))],
        &[(Rule::Gravestone, extra, 1)],
    );
    e.plant(
        &[(
            generated,
            &format!(
                "pub const {}: &str = \"{}\";\n",
                grave.to_uppercase(),
                join(&["depre", "cated"])
            ),
        )],
        &[
            (Rule::Gravestone, generated, 1),
            (Rule::Gravestone, generated, 1),
        ],
    );
    let probe = "crates/aion-vk-sys/tests/generated/probe.rs";
    e.plant(
        &[(
            probe,
            &format!("pub fn f() -> &'static str {{\n    \"{lower}\"\n}}\n"),
        )],
        &[(Rule::Gravestone, probe, 2)],
    );
}

#[test]
fn c9_engine_pins() {
    let g = Tree::new(Repo::Game);
    let rev = "a".repeat(40);
    let main = (
        "crates/app/src/main.rs",
        "use aion_core as _;\nfn main() {}\n",
    );
    let floating = format!("{APP}\n[dependencies]\naion-core = {{ git = \"{ENGINE_REV}\" }}\n");
    g.plant(
        &[
            ("crates/app/Cargo.toml", &floating),
            main,
            (
                "aionios.json",
                &format!("{{\"toolchain\": {{\"revision\": \"{rev}\"}}}}\n"),
            ),
        ],
        &[(Rule::Dependency, "crates/app/Cargo.toml", 10)],
    );
    g.plant(
        &[
            ("Cargo.toml", &format!("{WORKSPACE}\n[workspace.dependencies]\naion-core = {{ git = \"{ENGINE_REV}\" }}\n")),
            ("crates/app/Cargo.toml", &format!("{APP}\n[dependencies]\naion-core.workspace = true\n")),
            main,
        ],
        &[(Rule::Dependency, "Cargo.toml", 11)],
    );
    g.plant(
        &[
            ("Cargo.toml", &format!("{WORKSPACE}\n[workspace.dependencies]\naion-core = {{ git = \"{ENGINE_REV}\", rev = \"{rev}\" }}\n")),
            ("crates/app/Cargo.toml", &format!("{APP}\n\n\n[dependencies]\naion-core.workspace = true\n")),
            main,
            (
                "aionios.json",
                &format!("{{\"toolchain\": {{\"revision\": \"{}\"}}}}\n", "b".repeat(40)),
            ),
        ],
        &[
            (Rule::Dependency, "Cargo.toml", 11),
            (Rule::Dependency, "aionios.json", 1),
        ],
    );
    let pinned = format!(
        "{APP}\n[dependencies]\naion-core = {{ git = \"{ENGINE_REV}\", rev = \"{rev}\" }}\n"
    );
    let lock = |source: &str| format!("[[package]]\nname = \"aion-core\"\nsource = \"{source}\"\n");
    g.control(&[
        ("crates/app/Cargo.toml", &pinned),
        main,
        (
            "Cargo.lock",
            &lock(&format!("git+{ENGINE_REV}?rev={rev}#{rev}")),
        ),
        (
            "aionios.json",
            &format!("{{\"toolchain\": {{\"revision\": \"{rev}\"}}}}\n"),
        ),
    ]);
    let locked = lock(&format!("git+{ENGINE_REV}?rev={rev}#{rev}"));
    let project = |field: &str, extra: &[(&str, &str)], want: &[(Rule, &str, u32)]| {
        let json = format!("{{\"schema\": 1{field}}}\n");
        let mut files = vec![
            ("crates/app/Cargo.toml", pinned.as_str()),
            main,
            ("Cargo.lock", locked.as_str()),
            ("aionios.json", json.as_str()),
        ];
        files.extend(extra);
        g.plant(&files, want);
    };
    let revision = |r: &str| format!(", \"toolchain\": {{\"revision\": \"{r}\"}}");
    for field in [
        "",
        ", \"toolchain\": null",
        ", \"toolchain\": {\"revision\": null}",
    ] {
        project(field, &[], &[(Rule::Dependency, "aionios.json", 0)]);
    }
    project(
        &revision(&rev[..12]),
        &[],
        &[(Rule::Dependency, "aionios.json", 1)],
    );
    project(
        &revision(&"b".repeat(40)),
        &[],
        &[
            (Rule::Dependency, "Cargo.lock", 3),
            (Rule::Dependency, "aionios.json", 1),
            (Rule::Dependency, "crates/app/Cargo.toml", 10),
        ],
    );
    project(
        &revision(&rev),
        &[("tests/fixture/aionios.json", "{\"schema\": 1}\n")],
        &[],
    );
    for source in [
        format!("git+{ENGINE_REV}#{rev}"),
        format!("git+{ENGINE_REV}?rev={rev}#{}", "b".repeat(40)),
        format!("git+{ENGINE_REV}?rev={}#{}", &rev[..12], &rev[..12]),
    ] {
        g.plant(
            &[
                ("crates/app/Cargo.toml", &pinned),
                main,
                ("Cargo.lock", &lock(&source)),
            ],
            &[(Rule::Dependency, "Cargo.lock", 3)],
        );
    }
    g.plant(
        &[
            ("crates/app/Cargo.toml", &pinned.replace(&rev, &rev[..12])),
            main,
        ],
        &[(Rule::Dependency, "crates/app/Cargo.toml", 10)],
    );
    g.plant(
        &[(
            "Cargo.toml",
            &format!("{WORKSPACE}\n[replace]\n\"aion-core:0.1.0\" = {{ path = \"x\" }}\n"),
        )],
        &[(Rule::Dependency, "Cargo.toml", 10)],
    );
}

#[test]
fn c10_forty_character_digests() {
    let t = Tree::new(Repo::Game);
    let digest = "0123456789abcdef0123456789abcdef01234567";
    t.plant(
        &[
            ("data1.txt", &format!("one {digest}\n")),
            ("data2.txt", &format!("two {digest}\n")),
        ],
        &[
            (Rule::Duplicate, "data1.txt", 1),
            (Rule::Duplicate, "data2.txt", 1),
        ],
    );
    let rev = "c".repeat(40);
    t.control(&[
        (
            "crates/app/Cargo.toml",
            &format!(
                "{APP}\n[dependencies]\naion-core = {{ git = \"{ENGINE_REV}\", rev = \"{rev}\" }}\n"
            ),
        ),
        (
            "crates/app/src/main.rs",
            "use aion_core as _;\nfn main() {}\n",
        ),
        (
            "aionios.json",
            &format!("{{\"toolchain\": {{\"revision\": \"{rev}\"}}}}\n"),
        ),
    ]);
}

#[test]
fn c5_reductions_change_what_compiles() {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("aion-check-lints-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("crates/app/src")).unwrap();
    fs::write(root.join("Cargo.toml"), WORKSPACE).unwrap();
    let build = |manifest: &str, lib: &str| {
        fs::write(root.join("crates/app/Cargo.toml"), manifest).unwrap();
        fs::write(root.join("crates/app/src/lib.rs"), lib).unwrap();
        Command::new(env!("CARGO"))
            .args(["build", "--offline", "--quiet"])
            .current_dir(&root)
            .env("CARGO_TARGET_DIR", root.join("target"))
            .output()
            .unwrap()
            .status
            .success()
    };
    let own = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lints.rust]\nunused = { level = \"deny\", priority = -1 }\ndead_code = \"deny\"\n";
    let dead = "fn f() {}\n";
    let unused = "pub fn sample(x: usize) {}\n";
    let results = [
        build(APP, dead),
        build(
            APP,
            &format!("#[{}(dead_code)]\n{dead}", join(&["wa", "rn"])),
        ),
        build(own, unused),
        build(
            &format!("{own}unused-variables = \"{}\"\n", join(&["al", "low"])),
            unused,
        ),
    ];
    let _ = fs::remove_dir_all(&root);
    assert_eq!(results, [false, true, false, true]);
}

#[test]
fn c12_game_wasm_targets() {
    let game = Tree::new(Repo::Game);
    let engine = Tree::new(Repo::Engine);
    let rust = "crates/app/src/main.rs";
    for (text, line) in [
        (
            "#[cfg(target_family = \"wasm\")]\nfn f() {}\nfn main() {}\n",
            1,
        ),
        (
            "#[cfg(all(test,\n    target_arch = \"wasm32\"))]\nfn f() {}\nfn main() {}\n",
            2,
        ),
        (
            "#[cfg_attr(not(target_family = \"wasm\"), inline)]\nfn f() {}\nfn main() {}\n",
            1,
        ),
        (
            "fn main() {\n    let _ = cfg!(target_arch = \"wasm32\");\n}\n",
            2,
        ),
    ] {
        game.plant(&[(rust, text)], &[(Rule::Build, rust, line)]);
        engine.control(&[(rust, text)]);
    }
    game.control(&[(rust, "#[cfg(target_family = \"unix\")]\nfn f() {}\nfn main() { let target_arch = \"wasm32\"; }\n")]);
    let manifest = "crates/app/Cargo.toml";
    for target in ["[lib]", "[[example]]"] {
        let body = format!("{APP}\n{target}\ncrate-type = [\n    \"rlib\", \"cdylib\"\n]\n");
        game.plant(&[(manifest, &body)], &[(Rule::Build, manifest, 10)]);
        engine.control(&[(manifest, &body)]);
    }
    game.control(&[(
        manifest,
        &format!("{APP}\n[lib]\ncrate-type = [\"rlib\"]\n"),
    )]);
}

#[test]
fn c12_dev_feature_only_in_aion_build() {
    for repo in [Repo::Engine, Repo::Game] {
        let t = Tree::new(repo);
        let p = "crates/app/src/main.rs";
        for (body, line) in [
            ("#[cfg(feature = \"dev\")]\nfn f() {}\nfn main() {}\n", 1),
            (
                "fn main() {}\n#[cfg(not(feature = \"dev\"))]\nfn f() {}\n",
                2,
            ),
            (
                "#[derive(Debug)]\n#[cfg_attr(all(test, feature = \"dev\"), derive(Clone))]\nstruct S;\nfn main() {}\n",
                2,
            ),
            (
                "fn main() {\n    if cfg!(any(unix, feature = \"dev\")) {}\n}\n",
                2,
            ),
            ("fn main() {\n    let _ = cfg![feature = \"dev\"];\n}\n", 2),
            (
                "fn main() {\n    let _ = cfg! {\n        feature = \"dev\"\n    };\n}\n",
                3,
            ),
        ] {
            t.plant(&[(p, body)], &[(Rule::Build, p, line)]);
        }
        t.control(&[(
            p,
            "#[cfg(feature = \"devtools\")]\nfn f() {}\nfn main() {\n    let feature = \"dev\";\n    let _ = (feature, cfg!(feature = \"lab\"), cfg![unix], cfg! {windows});\n}\n",
        )]);
        let build = "crates/aion-build/src/lib.rs";
        let gated = "#[cfg(feature = \"dev\")]\npub fn f() {}\n";
        if repo == Repo::Engine {
            t.control(&[(build, gated)]);
        } else {
            t.plant(&[(build, gated)], &[(Rule::Build, build, 1)]);
        }
        let m = "crates/app/Cargo.toml";
        t.plant(
            &[(m, &format!("{APP}\n[features]\ndev = []\n"))],
            &[(Rule::Build, m, 10)],
        );
        t.plant(
            &[(
                m,
                &format!("{APP}\n[features]\ndev = [\"lab\"]\nlab = []\n"),
            )],
            &[(Rule::Build, m, 10)],
        );
        t.control(&[(
            m,
            &format!("{APP}\n[features]\ndefault = [\"dev\"]\ndev = [\"lab\", \"aion-build/dev\"]\nlab = []\n"),
        )]);
    }
}

#[test]
fn c12_game_resolver() {
    let g = Tree::new(Repo::Game);
    let resolver = |value: &str| WORKSPACE.replace("resolver = \"3\"\n", value);
    g.plant(
        &[("Cargo.toml", &resolver(""))],
        &[(Rule::Build, "Cargo.toml", 1)],
    );
    g.plant(
        &[("Cargo.toml", &resolver("resolver = \"1\"\n"))],
        &[(Rule::Build, "Cargo.toml", 3)],
    );
    g.plant(
        &[(
            "Cargo.toml",
            &format!(
                "{}\n[workspace.package]\nedition = \"2024\"\n",
                resolver("")
            ),
        )],
        &[(Rule::Build, "Cargo.toml", 1)],
    );
    g.control(&[("Cargo.toml", &resolver("resolver = \"2\"\n"))]);
    let nested = "platform/Cargo.toml";
    let root_package = |edition: &str, extra: &str| {
        format!(
            "{}\n[package]\nname = \"platform\"\nversion = \"0.1.0\"\n{edition}\n[lints]\nworkspace = true\n{extra}",
            resolver("")
        )
    };
    g.control(&[(nested, &root_package("edition = \"2024\"\n", ""))]);
    g.control(&[(
        nested,
        &root_package(
            "edition.workspace = true\n",
            "\n[workspace.package]\nedition = \"2021\"\n",
        ),
    )]);
    g.control(&[(
        nested,
        &root_package("edition = \"2018\"\nresolver = \"2\"\n", ""),
    )]);
    for (edition, extra) in [
        ("edition = \"2018\"\n", ""),
        ("", ""),
        (
            "edition.workspace = true\n",
            "\n[workspace.package]\nedition = \"2015\"\n",
        ),
    ] {
        g.plant(
            &[(nested, &root_package(edition, extra))],
            &[(Rule::Build, nested, 1)],
        );
    }
    let e = Tree::new(Repo::Engine);
    e.control(&[("Cargo.toml", &resolver(""))]);
}

#[test]
fn c12_build_artifacts() {
    let dir = std::env::temp_dir().join(format!("aion-check-build-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let artifact = |name: &str, bytes: &[u8]| {
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        path
    };
    let found = |path: &Path, build: Build| -> Vec<u32> {
        scan_build(path, build)
            .unwrap()
            .into_iter()
            .map(|f| {
                assert_eq!((f.rule, f.path.as_path()), (Rule::Build, path));
                f.line
            })
            .collect()
    };
    let dev = artifact(
        "dev",
        b"\0\x7fELF Debug build \xff\0Game (debug)\0aionios-build=dev\0",
    );
    assert_eq!(found(&dev, Build::Dev), [] as [u32; 0]);
    assert_eq!(found(&dev, Build::Production), [1, 2, 3]);
    let production = artifact("production", b"\0asm Game\0Debug\0(debug)\0aionios-build\0");
    assert_eq!(found(&production, Build::Production), [] as [u32; 0]);
    assert_eq!(found(&production, Build::Dev), [1, 2, 3]);
    let leak = artifact("leak", b"Game (debug)");
    assert_eq!(found(&leak, Build::Production), [2]);
    assert_eq!(found(&leak, Build::Dev), [1, 3]);
    let empty = artifact("empty", b"");
    assert_eq!(found(&empty, Build::Production), [] as [u32; 0]);
    assert_eq!(found(&empty, Build::Dev), [1, 2, 3]);
    let driven = artifact(
        "driven",
        b"aionios-build=dev\0CARGO_BIN_EXE_\0aion-metal: offscreen run ends: \0",
    );
    assert_eq!(found(&driven, Build::Dev), [2, 3]);
    assert_eq!(found(&driven, Build::Production), [1, 4, 5]);
    let selector = artifact("selector", b"\0Game\0CARGO_BIN_EXE_player\0");
    assert_eq!(found(&selector, Build::Production), [4]);
    assert_eq!(found(&selector, Build::Dev), [1, 2, 3]);
    let frame = artifact(
        "frame",
        b"\0Game\0acquire while the last offscreen frame is still live: present or drop it first\0",
    );
    assert_eq!(found(&frame, Build::Production), [6]);
    assert_eq!(found(&frame, Build::Dev), [1, 2, 3]);
    assert!(scan_build(&dir.join("missing"), Build::Production).is_err());
    let placed = |path: &str, bytes: &[u8]| {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    };
    let thin = b"\xcf\xfa\xed\xfe\x0c\0\0\x01\0Game\0";
    let lost = placed("Lost.app/Contents/MacOS/game", thin);
    assert_eq!(found(&lost, Build::Production), [7]);
    assert_eq!(found(&lost, Build::Dev), [1, 2, 3, 7]);
    let fat = placed(
        "Fat.app/Contents/MacOS/game",
        b"\xca\xfe\xba\xbe\0\0\0\x02Game\0",
    );
    assert_eq!(found(&fat, Build::Production), [7]);
    let watched = [&thin[..], b"aionios-fatal 1\napp: \0"].concat();
    let kept = placed("Kept.app/Contents/MacOS/game", &watched);
    assert_eq!(found(&kept, Build::Production), [] as [u32; 0]);
    assert_eq!(found(&kept, Build::Dev), [1, 2, 3]);
    assert_eq!(found(&kept, Build::Review), [8]);
    let reviewed = placed("Review.app/Contents/MacOS/game", &watched);
    placed("Review.app/Contents/Resources/project-notes.json", b"{}");
    assert_eq!(found(&reviewed, Build::Production), [8]);
    assert_eq!(found(&reviewed, Build::Review), [] as [u32; 0]);
    assert_eq!(found(&reviewed, Build::Dev), [1, 2, 3]);
    assert_eq!(found(&dev, Build::Review), [1, 2, 3]);
    assert_eq!(found(&production, Build::Review), [] as [u32; 0]);
    for (kind, code, report) in [
        (
            "production",
            Some(1),
            "C12\tReview.app/Contents/MacOS/game\t8\n",
        ),
        ("review", Some(0), "C1\t0\n"),
    ] {
        let scanned = Command::new(env!("CARGO_BIN_EXE_aion-check"))
            .args(["build", "Review.app/Contents/MacOS/game", kind])
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(scanned.status.code(), code, "{scanned:?}");
        let text = String::from_utf8(scanned.stdout).unwrap();
        assert!(text.starts_with(report), "{kind}: {text}");
    }
    for path in [
        "loose/game",
        "Res.app/Contents/Resources/game",
        "Res.app/Stuff/MacOS/game",
        "Folder/Contents/MacOS/game",
        ".app/Contents/MacOS/game",
    ] {
        assert_eq!(
            found(&placed(path, thin), Build::Production),
            [] as [u32; 0],
            "{path}"
        );
    }
    let script = placed("Script.app/Contents/MacOS/game", b"#!/bin/sh\nexec game\n");
    assert_eq!(found(&script, Build::Production), [] as [u32; 0]);
    let unmarked = &thin[..];
    let marked = &watched[..];
    for wide in [false, true] {
        let name = |app: &str| format!("{app}{}.app/Contents/MacOS/game", u8::from(wide));
        let mixed = placed(&name("Mixed"), &universal(wide, &[marked, unmarked]));
        assert_eq!(found(&mixed, Build::Production), [7], "{wide}");
        let split = placed(
            &name("Split"),
            &universal(
                wide,
                &[&watched[..thin.len() + 7], &watched[thin.len() + 7..]],
            ),
        );
        assert_eq!(found(&split, Build::Production), [7], "{wide}");
        let whole = placed(&name("Whole"), &universal(wide, &[marked, marked]));
        assert_eq!(found(&whole, Build::Production), [] as [u32; 0], "{wide}");
        let none = placed(&name("None"), &universal(wide, &[]));
        assert_eq!(found(&none, Build::Production), [7], "{wide}");
        let mut beyond = universal(wide, &[marked]);
        beyond.truncate(beyond.len() - 1);
        let beyond = placed(&name("Beyond"), &beyond);
        assert_eq!(found(&beyond, Build::Production), [7], "{wide}");
    }
    let around = dir.join("Lost.app/Contents/Resources/../MacOS/./game");
    fs::create_dir_all(dir.join("Lost.app/Contents/Resources")).unwrap();
    let findings: Vec<u32> = scan_build(&around, Build::Production)
        .unwrap()
        .into_iter()
        .map(|f| f.line)
        .collect();
    assert_eq!(findings, [7]);
    let inside = Command::new(env!("CARGO_BIN_EXE_aion-check"))
        .args(["build", "game", "production"])
        .current_dir(dir.join("Lost.app/Contents/MacOS"))
        .output()
        .unwrap();
    assert_eq!(inside.status.code(), Some(1), "{inside:?}");
    let report = String::from_utf8(inside.stdout).unwrap();
    assert!(report.starts_with("C12\tgame\t7\n"), "{report}");
    let aliased = placed("Alias.app/Contents/MacOS/game", thin);
    let link = dir.join("link");
    std::os::unix::fs::symlink(dir.join("Alias.app/Contents/MacOS"), &link).unwrap();
    let shortcut = dir.join("shortcut");
    std::os::unix::fs::symlink(&aliased, &shortcut).unwrap();
    let elsewhere = placed("elsewhere/game", thin);
    let pointed = dir.join("Pointed.app/Contents/MacOS/game");
    fs::create_dir_all(pointed.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &pointed).unwrap();
    std::os::unix::fs::symlink(&elsewhere, dir.join("Alias.app/Contents/MacOS/outgoing")).unwrap();
    for alias in [link.join("game"), shortcut, pointed, link.join("outgoing")] {
        assert_eq!(found(&alias, Build::Production), [7], "{}", alias.display());
    }
    let cased = dir.join("alias.app/contents/macos/game");
    assert_eq!(
        cased.exists(),
        dir.join("ALIAS.APP").exists(),
        "a volume either folds case or does not"
    );
    if cased.exists() {
        assert_eq!(found(&cased, Build::Production), [7]);
        let outgoing = dir.join("alias.app/contents/macos/outgoing");
        assert_eq!(found(&outgoing, Build::Production), [7]);
    }
    for given in ["link/game", "link/outgoing", "link/../MacOS/outgoing"] {
        let linked = Command::new(env!("CARGO_BIN_EXE_aion-check"))
            .args(["build", given, "production"])
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(linked.status.code(), Some(1), "{linked:?}");
        let report = String::from_utf8(linked.stdout).unwrap();
        assert!(
            report.starts_with(&format!("C12\t{given}\t7\n")),
            "{report}"
        );
    }
    fs::remove_dir_all(&dir).unwrap();
}

fn universal(wide: bool, slices: &[&[u8]]) -> Vec<u8> {
    let entry = if wide { 32 } else { 20 };
    let mut out = if wide {
        vec![0xca, 0xfe, 0xba, 0xbf]
    } else {
        vec![0xca, 0xfe, 0xba, 0xbe]
    };
    out.extend((slices.len() as u32).to_be_bytes());
    let mut offset = 8 + entry * slices.len();
    for slice in slices {
        out.extend([0, 0, 0, 0x0c, 0, 0, 0, 0]);
        if wide {
            out.extend((offset as u64).to_be_bytes());
            out.extend((slice.len() as u64).to_be_bytes());
            out.extend([0; 8]);
        } else {
            out.extend((offset as u32).to_be_bytes());
            out.extend((slice.len() as u32).to_be_bytes());
            out.extend([0; 4]);
        }
        offset += slice.len();
    }
    for slice in slices {
        out.extend(*slice);
    }
    out
}

#[test]
fn c13_wall_clock_waits() {
    let t = Tree::new(Repo::Engine);
    let p = "crates/app/src/main.rs";
    let body = |code: &str| format!("fn main() {{\n{code}\n}}\n");
    for code in [
        "    std::thread::sleep(d);",
        "    thread::sleep_ms(5);",
        "    tokio::time::sleep(d).await;",
        "    tokio::time::sleep_until(t).await;",
        "    std::thread::park_timeout(d);",
        "    thread::park_timeout_ms(5);",
        "    let _ = rx.recv_timeout(d);",
        "    let _ = rx.recv_deadline(t);",
        "    let _ = cv.wait_timeout(g, d);",
        "    let _ = cv.wait_timeout_ms(g, 5);",
        "    let _ = cv.wait_timeout_while(g, d, |v| *v);",
        "    let _ = tokio::time::timeout(d, f).await;",
        "    let _ = tokio::time::timeout_at(t, f).await;",
        "    run_loop.runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.25));",
        "    let _ = run_loop.runMode_beforeDate(mode, &NSDate::dateWithTimeIntervalSinceNow(0.1));",
        "    let _ = app.nextEventMatchingMask_untilDate_inMode_dequeue(m, Some(&NSDate::dateWithTimeIntervalSinceNow(0.5)), mode, true);",
        "    while Instant::now() < deadline {}",
        "    while deadline > std::time::Instant::now() {}",
        "    loop { if start.elapsed() > LIMIT { break; } }",
        "    for _ in 0..3 { assert!(Instant::now() <= deadline); }",
        "    loop { if t.elapsed().as_millis() as u64 >= 500 { break; } }",
        "    while SystemTime::now().duration_since(t).unwrap() < d {}",
        "    loop { match k { _ if (Instant::now() - t) > d => break, _ => {} } }",
        "    while !done && p.modified()?.elapsed().unwrap_or_default() < d {}",
        "    while Instant::now() - start < Duration::from_secs(5) {}",
        "    loop { if Instant::now() - start > limit { break; } }",
        "    while let State { ready: false } = poll_state() { if start.elapsed() > limit { break } }",
        "    if Instant::now() > self.at {}",
        "    let late = t.elapsed() >= LIMIT;",
    ] {
        t.plant(&[(p, &body(code))], &[(Rule::Wait, p, 2)]);
    }
    for (code, line) in [
        ("use std::thread::sleep;\nfn main() {}\n", 1),
        ("use std::thread::{sleep, spawn};\nfn main() {}\n", 1),
        (
            "fn main() {\n    let now = Instant::now();\n    if now >= deadline {}\n}\n",
            3,
        ),
        (
            "fn main() {\n    for step in steps {\n        let t = Instant::now();\n        step();\n        if t.elapsed() > max_time {\n            max_time = t.elapsed();\n        }\n    }\n}\n",
            5,
        ),
        (
            "fn main() {\n    let until = NSDate::dateWithTimeIntervalSinceNow(0.25);\n    run_loop.runUntilDate(&until);\n}\n",
            3,
        ),
    ] {
        t.plant(&[(p, code)], &[(Rule::Wait, p, line)]);
    }
    t.plant(
        &[(
            "crates/app/tests/t.rs",
            "#[test]\nfn t() {\n    let deadline = Instant::now() + LIMIT;\n    loop {\n        if Instant::now() >= deadline {\n            panic!();\n        }\n    }\n}\n",
        )],
        &[(Rule::Wait, "crates/app/tests/t.rs", 5)],
    );
    t.control(&[(
        p,
        "struct S {\n    timeout: u64,\n    sleep: bool,\n    at: Instant,\n}\nfn main() {\n    let start = Instant::now();\n    let mut times: Vec<Duration> = Vec::new();\n    let mut max_time = Duration::ZERO;\n    for step in steps {\n        let t = Instant::now();\n        step();\n        times.push(t.elapsed());\n        max_time = max_time.max(t.elapsed());\n        let _: Option<Instant> = Some(t);\n    }\n    while let Ok(x) = rx.recv() {\n        let _ = (cv.wait(g), child.wait(), barrier.wait(), x.timeout);\n        thread::park();\n    }\n    let _ = watch.wait_for(|v| *v);\n    let timeout = 3;\n    body.sleep();\n    let _ = cfg.timeout();\n    let _ = MyErr::timeout;\n    let stamp = NSDate::dateWithTimeIntervalSinceNow(3600.0);\n    run_loop.runMode_beforeDate(mode, &NSDate::distantFuture());\n    let ms = start.elapsed().as_millis();\n    let all: Vec<Duration> = vec![start.elapsed()];\n    if frames > 60 && self.sleep {}\n    println!(\"{ms} {all:?} {stamp:?} {:?} std::thread::sleep(d)\", start.elapsed());\n}\n",
    )]);
    t.plant(
        &[(
            p,
            "fn main() {\n    let now = Instant::now();\n    {\n        let now = 5;\n        if now > 3 {}\n    }\n    if now >= deadline {}\n}\n",
        )],
        &[(Rule::Wait, p, 7)],
    );
    for code in [
        "    let count = if enabled {\n        let t = Instant::now();\n        let n = work();\n        eprintln!(\"done in {:.2}s\", t.elapsed().as_secs_f64());\n        n\n    } else {\n        0\n    };\n    if count > 0 {}",
        "    let items: Vec<u32> = inputs.iter().map(|x| {\n        let t = Instant::now();\n        let v = work(x);\n        println!(\"{:?}\", t.elapsed());\n        v\n    }).collect();\n    if items.len() > 0 {}",
        "    let report = Report { frames: 60, seconds: start.elapsed().as_secs_f64() };\n    if report.frames > 0 {}",
        "    let summary = format!(\"took {:.2}s\", start.elapsed().as_secs_f64());\n    if summary.len() > 80 {}",
        "    let mut timing = if live {\n        json!({})\n    } else {\n        let rendering = Instant::now();\n        json!({\"ms\": rendering.elapsed().as_millis()})\n    };\n    if timing[\"hostRasterBytes\"].as_u64().unwrap() > 0 {}",
        "    let all: Vec<Duration> = vec![start.elapsed()];\n    if all.len() > 0 {}",
        "    let t = Instant::now();\n    println!(\"{:?}\", t.elapsed());\n    let t = 5;\n    if t > 3 {}",
        "    let boxed = Box::<Duration>::new(start.elapsed());",
        "    let res = Ok::<_, Error>(start.elapsed());",
        "    record::<f64>(start.elapsed().as_secs_f64());",
        "    let x = <Duration as Clone>::clone(&start.elapsed());",
        "    let f = Box::<dyn Fn()>::new(|| {\n        println!(\"{:?}\", start.elapsed());\n    });",
    ] {
        t.control(&[(p, &body(code))]);
    }
    let js = "web/a.js";
    for (code, line) in [
        ("setTimeout(done, 5)\n", 1),
        ("const id = setInterval(tick, 16)\n", 1),
        ("await page.waitForTimeout(100)\n", 1),
        ("test('a', {\n  timeout: 5000,\n}, () => {})\n", 2),
        (
            "await page.waitForSelector('#a', { 'timeout': 2_000 })\n",
            1,
        ),
        ("await page.waitForSelector('#a', { timeout: 0.5 })\n", 1),
        ("await page.waitForSelector('#a', { timeout: .5 })\n", 1),
        ("await new Promise((r) =>\n  setTimeout(r, 10))\n", 2),
        ("import { setTimeout } from 'node:timers/promises'\n", 1),
    ] {
        t.plant(&[(js, code)], &[(Rule::Wait, js, line)]);
    }
    t.plant(
        &[(
            "web/a.html",
            "<p>a</p>\n<script>\nsetTimeout(f, 1)\n</script>\n",
        )],
        &[(Rule::Wait, "web/a.html", 3)],
    );
    t.control(&[(
        js,
        "requestAnimationFrame(draw)\nawait page.waitForEvent('load')\nawait page.waitForSelector('#a', { timeout: 0 })\nawait page.waitForSelector('#b', { timeout: 0.0 })\nconst timeout = 5\nclearTimeout(id)\nconsole.log('setTimeout', { timeout }, 1.5)\n",
    )]);
    let sh = "tools/x.sh";
    let named = ("x.md", "Run `sh tools/x.sh`.\n");
    for (code, line) in [
        ("sleep 1\n", 1),
        ("cargo build\ntimeout 60 cargo test\n", 2),
        ("gtimeout 60 cargo test\n", 1),
        ("until curl -s localhost; do\n  sleep 1\ndone\n", 2),
        ("while ! test -f done; do /bin/sleep 0.1; done\n", 1),
        ("x=\"$(sleep 1)\"\n", 1),
        ("y=`timeout 5 make`\n", 1),
        ("sh -c 'sleep 1'\n", 1),
        ("bash -c \"timeout 5 make\"\n", 1),
        ("bash -ec 'cd x && sleep 1'\n", 1),
        ("eval 'sleep 1'\n", 1),
        ("cargo build && sleep 1\n", 1),
        ("make || timeout 3 make\n", 1),
        ("cargo build; sleep 1\n", 1),
        ("cargo build & sleep 1\n", 1),
        ("cat log | timeout 3 grep x\n", 1),
        ("(sleep 1)\n", 1),
        ("if true; then sleep 1; fi\n", 1),
        ("if sleep 1; then :; fi\n", 1),
        ("if a; then :; else sleep 1; fi\n", 1),
        ("! sleep 1\n", 1),
        ("{ sleep 1; }\n", 1),
        ("RUST_LOG=1 sleep 1\n", 1),
        ("cargo test -- --timeout 60\n", 1),
        ("cargo nextest run --test-timeout=60\n", 1),
        ("npx playwright test --timeout=5000\n", 1),
    ] {
        t.plant(&[(sh, code), named], &[(Rule::Wait, sh, line)]);
    }
    t.control(&[
        (
            sh,
            "echo \"no sleep here\"\necho \"test failed with timeout\"\ngrep timeout log.txt\ncargo test timeout\ncat dir/timeout.txt\ncargo test &\nwait \"$!\"\nread -r line\necho timeout-minutes\necho 'sleep 1'\nbash -c 'echo no sleep'\ncargo test -- --test-threads 1\nx=timeout\n",
        ),
        named,
    ]);
    let wf = ".github/workflows/x.yml";
    let job = |steps: &str| {
        format!(
            "on: push\njobs:\n  a:\n    runs-on: x\n    timeout-minutes: 10\n    steps:\n{steps}"
        )
    };
    t.plant(
        &[(
            wf,
            &job("      - run: |\n          cargo build\n          sleep 5\n          timeout 60 cargo test\n"),
        )],
        &[(Rule::Wait, wf, 9), (Rule::Wait, wf, 10)],
    );
    for step in [
        "      - run: sleep 5\n",
        "      - run: timeout 60 cargo test\n",
        "      - run: \"sleep 5\"\n",
        "      - run: cargo test -- --test-timeout 60\n",
    ] {
        t.plant(&[(wf, &job(step))], &[(Rule::Wait, wf, 7)]);
    }
    t.control(&[(
        wf,
        &job("      - run: |\n          cargo test --locked\n      - run: echo timeout\n"),
    )]);
    let pkg = "web/package.json";
    for script in ["sleep 1 && node --test", "node --test --test-timeout 5000"] {
        t.plant(
            &[(
                pkg,
                &format!("{{\n  \"scripts\": {{\n    \"build\": \"node build.js\",\n    \"test\": \"{script}\"\n  }}\n}}\n"),
            )],
            &[(Rule::Wait, pkg, 4)],
        );
    }
    t.control(&[(
        pkg,
        "{\n  \"scripts\": {\n    \"test\": \"node --test\",\n    \"lint\": \"grep timeout src\"\n  }\n}\n",
    )]);
    let game = Tree::new(Repo::Game);
    game.control(&[(p, &body("    std::thread::sleep(d);"))]);
}
