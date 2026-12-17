mod support;

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::{env, fs};

fn adapter(case: &str) {
    let path = PathBuf::from(env::var_os("AIONIOS_PROFILE_DIR").unwrap());
    assert_eq!(
        env::current_dir().unwrap(),
        path.ancestors().nth(3).unwrap()
    );
    assert_eq!(env::var("AIONIOS_PROFILE_FPS").unwrap(), "60");
    println!("Adapter stdout must not interfere with CLI JSON.");
    if case == "reject" {
        std::process::exit(1);
    }
    let mut sample = json!({
        "schema": 1, "target": env::var("AIONIOS_PROFILE_TARGET").unwrap(),
        "backend": "fixture", "device": "fixture", "deviceKind": "hardware",
        "timer": "timestamp", "scope": "frame", "details": {"synthetic": true},
        "sections": [
            {"name": "start", "draws": 100, "gpuNs": vec![8_000_000; 100]},
            {"name": "end", "draws": 100, "gpuNs": vec![12_000_000; 100]},
        ],
    });
    match case {
        "unavailable" => {
            sample["timer"] = json!("none");
            sample["scope"] = json!("none");
            for section in sample["sections"].as_array_mut().unwrap() {
                section["gpuNs"] = json!([]);
            }
        }
        "partial" => sample["scope"] = json!("partial"),
        "unknown" => sample["deviceKind"] = json!("unknown"),
        "software" => sample["deviceKind"] = json!("software"),
        "missing" => (0..6).for_each(|i| sample["sections"][1]["gpuNs"][i] = Value::Null),
        "wrong" => sample["target"] = json!("other"),
        "slow" => (0..6).for_each(|i| sample["sections"][1]["gpuNs"][i] = json!(18_000_000)),
        _ => {}
    }
    fs::write(path.join("measurement.json"), sample.to_string()).unwrap();
}

struct Context {
    root: PathBuf,
    game: Value,
    good: Value,
}

impl Context {
    fn write(&self) {
        fs::write(self.root.join("aionios.json"), self.game.to_string()).unwrap();
    }

    fn run(&self, args: &[&str], code: i32) -> Value {
        let out = support::aionios(&self.root.join("subdir"))
            .arg("profile")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(code),
            "{args:?}\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        support::json(&out)
    }

    fn error(&self, args: &[&str]) -> String {
        self.run(args, 2)["error"].as_str().unwrap().to_owned()
    }
}

fn disabled_module_is_reported(c: &mut Context) {
    c.write();
    assert!(c.error(&["list"]).contains("disabled"));
}

fn registered_target_is_listed(c: &mut Context) {
    c.game["modules"]["profile"] = json!({
        "defaultTarget": "test",
        "targets": {"test": {"adapter": support::game_program(), "description": "Synthetic fixture"}},
    });
    c.write();
    assert_eq!(c.run(&["list"], 0)["defaultTarget"], "test");
}

fn bad_requests_and_failed_adapters_are_rejected(c: &mut Context) {
    let calls = support::calls(&c.root);
    let unknown = c.error(&["gpu", "--target", "absent"]);
    assert!(unknown.contains("unknown target"), "{unknown}");
    let fps = c.error(&["gpu", "--fps", "0"]);
    assert!(fps.contains("fps must be between 1 and 1000"), "{fps}");
    assert_eq!(support::calls(&c.root), calls);
    c.run(&["gpu", "--", "wrong"], 2);
    c.run(&["gpu", "--", "reject"], 2);
    assert_eq!(support::calls(&c.root), calls + 2);
    assert!(
        c.error(&["inspect", "../bad"])
            .contains("invalid profile ID")
    );
}

fn incomplete_or_unidentified_evidence_fails_the_gpu_gate(c: &mut Context) {
    for (case, verdict) in [
        ("missing", "insufficient"),
        ("unavailable", "unavailable"),
        ("software", "software"),
        ("unknown", "unidentified-device"),
    ] {
        let result = c.run(&["gpu", "--require-gpu", "--", case], 3);
        assert_eq!(result["ok"], false, "{case}");
        assert_eq!(result["verdict"], verdict, "{case}");
        if case == "unavailable" {
            assert_eq!(result.pointer("/sections/0/gpuMs/p95"), Some(&Value::Null));
        }
    }
}

fn partial_scope_passes_the_gpu_gate_but_not_the_budget(c: &mut Context) {
    let partial = c.run(&["gpu", "--require-gpu", "--", "partial"], 0);
    assert_eq!(partial["verdict"], "partial");
    c.run(&["gpu", "--require-budget", "--", "partial"], 3);
}

fn slow_samples_fail_the_budget(c: &mut Context) {
    let slow = c.run(&["gpu", "--require-budget", "--", "slow"], 3);
    assert_eq!(slow["verdict"], "over-budget");
}

fn valid_measurement_is_within_budget(c: &mut Context) {
    c.good = c.run(&["gpu", "--require-budget", "--", "valid"], 0);
    assert_eq!(c.good["ok"], true);
    assert_eq!(c.good["verdict"], "within-budget");
    assert!(
        c.good
            .pointer("/sections/1/gpuMs/p95")
            .is_some_and(Value::is_number)
    );
}

fn inspect_reanalyzes_without_the_module_and_keeps_the_summary(c: &mut Context) {
    let summary = Path::new(c.good["artifacts"].as_str().unwrap()).join("summary.json");
    let before = fs::read(&summary).unwrap();
    c.game["modules"] = json!({});
    c.write();
    let id = c.good["id"].as_str().unwrap().to_owned();
    let result = c.run(&["inspect", &id, "--fps", "120", "--require-budget"], 3);
    assert_eq!(result["verdict"], "over-budget");
    assert_eq!(result["sections"][1]["samplesOverBudget"], 100);
    assert_eq!(fs::read(&summary).unwrap(), before);
}

fn edited_measurement_is_refused(c: &mut Context) {
    let measurement = Path::new(c.good["artifacts"].as_str().unwrap()).join("measurement.json");
    let mut bytes = fs::read(&measurement).unwrap();
    bytes.push(b' ');
    fs::write(&measurement, bytes).unwrap();
    let id = c.good["id"].as_str().unwrap().to_owned();
    assert!(c.error(&["inspect", &id]).contains("changed"));
}

fn relative_toolchain_revision_is_refused(c: &mut Context) {
    c.game["toolchain"] = json!({"revision": "../other"});
    c.write();
    assert!(c.error(&["list"]).contains("revision"));
}

fn main() {
    if let Some(args) = support::fake_game() {
        return adapter(&args[0]);
    }
    let required = support::required();
    if !cfg!(feature = "profile") {
        return support::skip(
            required,
            "profile CLI test",
            "aionios was built without the profile feature",
        );
    }
    let root = support::scratch("profile test");
    fs::create_dir(root.join("subdir")).unwrap();
    let mut context = Context {
        root,
        game: json!({"schema": 1, "project": "Sample", "modules": {}}),
        good: Value::Null,
    };
    support::steps!(
        "profile",
        &mut context,
        [
            disabled_module_is_reported,
            registered_target_is_listed,
            bad_requests_and_failed_adapters_are_rejected,
            incomplete_or_unidentified_evidence_fails_the_gpu_gate,
            partial_scope_passes_the_gpu_gate_but_not_the_budget,
            slow_samples_fail_the_budget,
            valid_measurement_is_within_budget,
            inspect_reanalyzes_without_the_module_and_keeps_the_summary,
            edited_measurement_is_refused,
            relative_toolchain_revision_is_refused,
        ]
    );
    fs::remove_dir_all(&context.root).unwrap();
}
