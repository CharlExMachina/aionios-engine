#[path = "experiments/bonus.rs"]
mod bonus;
#[path = "support/program.rs"]
mod program;
mod support;

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::{env, fs};

const OPENER: &str = if cfg!(target_os = "macos") {
    "open"
} else {
    "xdg-open"
};

fn open_player() {
    let path = env::args().nth(1).unwrap();
    fs::write("launched.txt", path).unwrap();
}

fn adapter(args: &[String]) {
    let (mode, command) = (args[0].as_str(), &args[1..]);
    let mut value = bonus::respond(command);
    match (mode, command[0].as_str()) {
        ("drift", "report") => {
            let step = &mut value["variants"][0]["settings"]["step"];
            *step = json!(step.as_u64().unwrap() + 1);
        }
        ("stale", "prepare") => value["session"] = json!("old"),
        ("missing", "prepare") => value["path"] = json!("missing.html"),
        ("escape", "prepare") => value["path"] = json!(env::current_exe().unwrap()),
        ("race", "prepare") => {
            let entry = fs::read_dir("experiments/scoring/evaluations")
                .unwrap()
                .map(|e| e.unwrap().path())
                .find(|p| {
                    let record: Value = serde_json::from_slice(&fs::read(p).unwrap()).unwrap();
                    record["identity"]["edition"] == "v2"
                })
                .unwrap();
            fs::rename(&entry, "moved.json").unwrap();
            fs::write("filename.txt", entry.to_str().unwrap()).unwrap();
        }
        _ => {}
    }
    println!("{value}");
}

struct Context {
    root: PathBuf,
    manifest: Value,
    head: String,
    newer: Value,
    earlier: String,
    rings: String,
    history: Value,
    player: PathBuf,
}

impl Context {
    fn target(&mut self) -> &mut Value {
        &mut self.manifest["modules"]["experiments"]["targets"]["scoring"]
    }

    fn adapter(&mut self, mode: &str) {
        let mut program = support::game_program();
        program.push(mode.to_owned());
        self.target()["adapter"] = json!(program);
        fs::write(self.root.join("aionios.json"), self.manifest.to_string()).unwrap();
    }

    fn invoke(&self, args: &[&str], ok: bool) -> Value {
        invoke_in(&self.root, args, ok)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}

fn invoke_in(dir: &Path, args: &[&str], ok: bool) -> Value {
    let out = support::aionios(dir)
        .arg("experiments")
        .args(args)
        .output()
        .unwrap();
    answer(&out, args, ok)
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=tester@example.invalid",
            "-c",
            "commit.gpgSign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn answer(out: &Output, args: &[&str], ok: bool) -> Value {
    let lines = String::from_utf8_lossy(&out.stdout).lines().count();
    assert_eq!(
        lines,
        1,
        "{args:?}: {}\nstdout: {}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let value = support::json(out);
    assert_eq!(out.status.success(), ok, "{args:?}: {value}");
    assert_eq!(value["ok"], ok, "{args:?}: {value}");
    value
}

fn text(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}

fn discovery_does_not_run_the_adapter(c: &mut Context) {
    c.adapter("honest");
    assert_eq!(c.invoke(&["list"], true)["targets"][0]["id"], "scoring");
    c.invoke(&["inspect", "scoring"], false);
    assert_eq!(support::calls(&c.root), 0);
}

fn a_second_game_freezes_reruns_and_compares(c: &mut Context) {
    let first = c.invoke(&["freeze", "scoring"], true);
    assert!(support::calls(&c.root) > 0);
    assert_eq!(first["variants"], json!(["flat", "streak"]));
    assert_eq!(first.get("selected"), Some(&Value::Null));
    c.head = text(&first["head"]);
    c.invoke(&["freeze", "scoring"], false);
    let streak = c.invoke(&["inspect", "scoring", "streak"], true);
    assert_eq!(streak["variant"]["settings"], json!({"step": 1}));
    let run = c.invoke(&["run", "scoring", "streak"], true);
    assert_eq!(run["evidence"]["score"], 9);
    assert_eq!(c.invoke(&["verify", "scoring"], true)["reproduced"], 2);
    let comparison = c.invoke(&["compare", "scoring", "reference", "streak"], true);
    assert_eq!(comparison["effective"], "flat");
    assert_eq!(comparison["left"]["variant"]["evidence"]["score"], 5);
    assert_eq!(comparison["right"]["variant"]["evidence"]["score"], 9);
}

fn promotion_needs_the_current_head_and_rolls_back(c: &mut Context) {
    let head = c.head.clone();
    let by = ["--by", "Tester", "--reason", "Combos reward precise timing"];
    let streak = ["promote", "scoring", "streak"];
    c.invoke(&[&streak[..], &by].concat(), false);
    let win = c.invoke(&[&streak[..], &by, &["--expect", &head]].concat(), true);
    assert_eq!(win["selected"], "streak");
    assert_ne!(win["head"], json!(head));
    let flat = ["promote", "scoring", "flat"];
    c.invoke(&[&flat[..], &by, &["--expect", &head]].concat(), false);
    let production = c.invoke(&["inspect", "scoring", "production"], true);
    assert_eq!(production["variant"]["id"], "streak");
    let current = text(&win["head"]);
    let rollback = ["rollback", "scoring"];
    let undo = c.invoke(
        &[&rollback[..], &by, &["--expect", &current]].concat(),
        true,
    );
    assert_eq!(undo.get("selected"), Some(&Value::Null));
    assert_ne!(undo["head"], json!(head));
    let history = c.invoke(&["history", "scoring"], true);
    assert_eq!(history["decisions"].as_array().unwrap().len(), 2);
}

fn a_decision_stays_with_its_edition(c: &mut Context) {
    let earlier = c.invoke(
        &[
            "record",
            "scoring",
            "flat",
            "--by",
            "Lee",
            "--note",
            "Feedback from v1",
        ],
        true,
    );
    c.earlier = text(&earlier["evaluation"]);
    c.target()["edition"] = json!("v2");
    c.adapter("honest");
    c.newer = c.invoke(&["freeze", "scoring"], true);
    assert_eq!(c.newer["identity"]["edition"], "v2");
    assert_eq!(c.newer.get("selected"), Some(&Value::Null));
    assert_eq!(c.newer.get("effective"), Some(&Value::Null));
    c.invoke(&["inspect", "scoring", "production"], false);
    let earlier = c.earlier.clone();
    c.invoke(
        &["export", "scoring", &earlier, "--out", "first.json"],
        false,
    );
    assert!(!c.file("first.json").exists());
}

fn evaluations_export_and_import_repeatably(c: &mut Context) {
    let rec = c.invoke(
        &[
            "record",
            "scoring",
            "streak",
            "--by",
            "Lee",
            "--note",
            "Rings feel better",
        ],
        true,
    );
    assert_eq!(rec.get("selected"), Some(&Value::Null));
    c.rings = text(&rec["evaluation"]);
    let rings = c.rings.clone();
    c.invoke(&["export", "scoring", &rings, "--out", "test.json"], true);
    let exported = fs::read(c.file("test.json")).unwrap();
    let again = c.invoke(
        &[
            "record",
            "scoring",
            "--file",
            "test.json",
            "--by",
            "Lee",
            "--note",
            "Rings feel better",
        ],
        true,
    );
    assert_eq!(again["evaluation"], json!(rings));
    c.invoke(
        &[
            "record",
            "scoring",
            "--file",
            "test.json",
            "--by",
            "Sky",
            "--note",
            "Prefer flat",
        ],
        true,
    );
    let history = c.invoke(&["history", "scoring"], true);
    assert_eq!(history["evaluations"].as_array().unwrap().len(), 3);
    c.invoke(&["export", "scoring", &rings, "--out", "test.json"], false);
    assert_eq!(fs::read(c.file("test.json")).unwrap(), exported);
    let mut bad: Value = serde_json::from_slice(&exported).unwrap();
    bad["book"]["slot"] = json!(1);
    fs::write(c.file("bad.json"), bad.to_string()).unwrap();
    c.invoke(
        &["record", "scoring", "--file", "bad.json", "--by", "Lee"],
        false,
    );
}

fn an_import_selects_exactly_one_listed_variant(c: &mut Context) {
    let base = ["record", "scoring", "--by", "Lee", "--file", "test.json"];
    for extra in [
        &["--only", "flat"][..],
        &["--only"],
        &["--only", "streak", "--only", "streak"],
    ] {
        c.invoke(&[&base[..], extra].concat(), false);
    }
    let only = ["--only", "streak", "--note", "Rings feel better"];
    let chosen = c.invoke(&[&base[..], &only].concat(), true);
    assert_eq!(chosen["evaluation"], json!(c.rings));
    fs::remove_file(c.file("test.json")).unwrap();
    fs::remove_file(c.file("bad.json")).unwrap();
}

fn open_prepares_the_current_edition_with_its_feedback(c: &mut Context) {
    let seen = c.invoke(&["list"], true);
    assert_eq!(seen["targets"][0]["players"], json!(["web"]));
    c.history = c.invoke(&["history", "scoring"], true);
    let opened = c.invoke(&["open", "scoring", "--prepare"], true);
    assert_eq!(opened["player"], "web");
    assert_eq!(opened["evaluations"], 2);
    assert_eq!(opened["launched"], false);
    assert_eq!(opened["reproduced"], 2);
    assert_eq!(opened.get("selected"), Some(&Value::Null));
    assert_eq!(opened["head"], c.newer["head"]);
    assert!(!opened.to_string().contains("Rings"));
    c.player = PathBuf::from(text(&opened["path"]));
    assert!(c.player.is_absolute() && c.player.starts_with(&c.root));
    let html = fs::read_to_string(&c.player).unwrap();
    assert!(html.contains("Rings feel better") && html.contains("Prefer flat"));
    assert!(!html.contains("Feedback from v1"));
    let web = c.invoke(&["open", "scoring", "--player", "web", "--prepare"], true);
    assert_eq!(web["path"], json!(c.player));
}

fn open_launches_the_system_opener(c: &mut Context) {
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        return;
    }
    program::install(&c.root, OPENER);
    let search = program::search_path_with(&c.root);
    let open = |args: &[&str]| {
        let out = support::aionios(&c.root)
            .arg("experiments")
            .args(args)
            .env("PATH", &search)
            .output()
            .unwrap();
        answer(&out, args, true)
    };
    open(&["open", "scoring", "--prepare"]);
    assert!(!c.file("launched.txt").exists());
    assert_eq!(open(&["open", "scoring"])["launched"], true);
    let launched = fs::read_to_string(c.file("launched.txt")).unwrap();
    assert_eq!(Path::new(&launched), c.player);
}

fn an_unknown_player_changes_nothing(c: &mut Context) {
    c.invoke(
        &["open", "scoring", "--player", "missing", "--prepare"],
        false,
    );
    assert_eq!(c.invoke(&["history", "scoring"], true), c.history);
}

fn a_launch_needs_reproduction_session_and_project_path(c: &mut Context) {
    for (mode, needle) in [
        ("stale", "stale"),
        ("missing", "missing"),
        ("escape", "inside"),
        ("race", "changed"),
    ] {
        c.adapter(mode);
        let failure = c.invoke(&["open", "scoring", "--prepare"], false);
        assert!(
            text(&failure["error"]).contains(needle),
            "{mode}: {failure}"
        );
        if mode == "race" {
            let moved = fs::read_to_string(c.file("filename.txt")).unwrap();
            fs::rename(c.file("moved.json"), c.file(&moved)).unwrap();
        }
    }
    c.adapter("drift");
    let failure = c.invoke(&["open", "scoring", "--prepare"], false);
    assert_eq!(failure["changes"]["settings"], json!(["streak"]));
    assert_eq!(failure["launched"], false);
}

fn feedback_travels_through_git_to_a_second_checkout(c: &mut Context) {
    c.adapter("honest");
    let record = |dir: &Path, note: &str| {
        let args = ["record", "scoring", "streak", "--by", "Kit", "--note", note];
        invoke_in(dir, &args, true);
        git(dir, &["add", "aionios.json", ".gitignore", "experiments"]);
        git(dir, &["commit", "-qm", note]);
    };
    fs::write(c.file(".gitignore"), "/artifacts/\n/fake-game-calls.log\n").unwrap();
    git(&c.root, &["init", "-q"]);
    record(&c.root, "Carried by Git");
    let second = c.root.with_extension("second");
    let paths = [&c.root, &second].map(|p| p.to_str().unwrap());
    git(&c.root, &["clone", "-q", "--no-local", paths[0], paths[1]]);
    let here = c.invoke(&["open", "scoring", "--prepare"], true);
    let there = invoke_in(&second, &["open", "scoring", "--prepare"], true);
    assert_eq!(there["session"], here["session"]);
    assert_eq!(there["evaluations"], here["evaluations"]);
    let player = PathBuf::from(text(&there["path"]));
    assert!(player.starts_with(&second), "{there}");
    assert!(
        fs::read_to_string(&player)
            .unwrap()
            .contains("Carried by Git")
    );
    assert_eq!(git(&second, &["status", "--porcelain"]), "");
    record(&c.root, "Pulled later");
    git(&second, &["pull", "-q", "--ff-only"]);
    let pulled = invoke_in(&second, &["open", "scoring", "--prepare"], true);
    assert_eq!(pulled["path"], there["path"]);
    assert_ne!(pulled["session"], there["session"]);
    assert_eq!(
        pulled["evaluations"],
        json!(there["evaluations"].as_u64().unwrap() + 1)
    );
    let html = fs::read_to_string(&player).unwrap();
    assert!(html.contains("Carried by Git") && html.contains("Pulled later"));
    assert_eq!(git(&second, &["status", "--porcelain"]), "");
    fs::remove_dir_all(&second).unwrap();
}

fn a_headless_target_verifies_but_cannot_open(c: &mut Context) {
    let target = c.target().as_object_mut().unwrap();
    target.remove("players");
    c.adapter("honest");
    c.invoke(&["open", "scoring", "--prepare"], false);
    assert_eq!(c.invoke(&["verify", "scoring"], true)["reproduced"], 2);
}

fn main() {
    if program::invoked_as(OPENER) {
        return open_player();
    }
    if let Some(args) = support::fake_game() {
        return adapter(&args);
    }
    let required = support::required();
    if !cfg!(feature = "experiments") {
        return support::skip(
            required,
            "experiments CLI test",
            "aionios was built without the experiments feature",
        );
    }
    let mut context = Context {
        root: support::scratch("aionios example"),
        manifest: serde_json::from_str(include_str!("experiments/aionios.json")).unwrap(),
        head: String::new(),
        newer: Value::Null,
        earlier: String::new(),
        rings: String::new(),
        history: Value::Null,
        player: PathBuf::new(),
    };
    support::steps!(
        "experiments",
        &mut context,
        [
            discovery_does_not_run_the_adapter,
            a_second_game_freezes_reruns_and_compares,
            promotion_needs_the_current_head_and_rolls_back,
            a_decision_stays_with_its_edition,
            evaluations_export_and_import_repeatably,
            an_import_selects_exactly_one_listed_variant,
            open_prepares_the_current_edition_with_its_feedback,
            open_launches_the_system_opener,
            an_unknown_player_changes_nothing,
            a_launch_needs_reproduction_session_and_project_path,
            feedback_travels_through_git_to_a_second_checkout,
            a_headless_target_verifies_but_cannot_open,
        ]
    );
    fs::remove_dir_all(&context.root).unwrap();
}
