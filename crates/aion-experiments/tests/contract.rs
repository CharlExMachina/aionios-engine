use aion_experiments::*;
use serde_json::json;

// A separate scoring experiment. The engine knows none of the scoring rules.
fn scoring() -> Report {
    serde_json::from_value(json!({
        "rules":"bonus/1","fixture":{"waves":[2,5]},"reference":"flat",
        "variants":[
            {"id":"flat","settings":{"multiplier":1},"evidence":{"points":7}},
            {"id":"double","settings":{"multiplier":2},"evidence":{"points":14}}
        ]
    }))
    .unwrap()
}
fn catalog() -> Catalog {
    Catalog::freeze("Bonus Run", "scoring", "first", "engine-a", scoring()).unwrap()
}

#[test]
fn engine_and_report_order_do_not_change_what_was_played() {
    let first = catalog();
    let mut again = scoring();
    again.variants.reverse();
    let rebuilt = Catalog::freeze("Bonus Run", "scoring", "first", "engine-b", again).unwrap();
    assert_eq!(first.identity(), rebuilt.identity());
    assert_ne!(first.seal, rebuilt.seal);
    assert_eq!(first.variant("flat").unwrap().settings["multiplier"], 1);
    assert!(first.variant("1").is_err());
    let mut different = scoring();
    different.variants[1].settings["multiplier"] = json!(3);
    different.variants[1].evidence["points"] = json!(21);
    let drift = first.compare(&different).unwrap();
    assert_eq!(drift.settings, ["double"]);
    assert_eq!(drift.evidence, ["double"]);
    assert!(!drift.matches());
}

#[test]
fn refuse_mutated_locks_duplicate_ids_and_unstable_units() {
    let mut v = serde_json::to_value(catalog()).unwrap();
    let raw = serde_json::to_vec(&v).unwrap();
    let original = Catalog::decode(&raw).unwrap();
    v["report"]["variants"][1]["evidence"]["points"] = json!(99);
    assert!(Catalog::decode(&serde_json::to_vec(&v).unwrap()).is_err());
    let mut report = scoring();
    report.variants.push(report.variants[0].clone());
    assert!(Catalog::freeze("Other", "score", "v1", "x", report).is_err());
    let mut revised = scoring();
    revised.variants[1].evidence = json!({"bonus":7,"points":14});
    let better = Catalog::freeze("Bonus Run", "scoring", "v2", "engine-b", revised).unwrap();
    assert_eq!(
        original.fingerprint("double").unwrap(),
        better.fingerprint("double").unwrap()
    );
    assert_ne!(original.identity().catalog, better.identity().catalog);
    assert!(digest("sample", &json!(0.5)).is_err());
}

#[test]
fn portable_notebook_round_trip_preserves_blind_pair_and_rejects_foreign_or_damaged_data() {
    let c = catalog();
    let binding = c.binding();
    let mut n = Notebook::new("flat", "double");
    n.blind = true;
    n.slot = 1;
    n.seed = 42;
    n.pick = Some("double".into());
    n.saved.insert("flat".into());
    n.notes.insert("double".into(), "大".repeat(1000));
    let bytes = binding.export(&n).unwrap();
    assert!(bytes.len() > 2048);
    assert_eq!(n, binding.import(&bytes).unwrap());
    assert!(binding.import(&bytes[..50]).is_err());
    assert!(binding.import(&vec![0; 65537]).is_err());
    let other = Catalog::freeze("Other", "scoring", "first", "engine-a", scoring()).unwrap();
    assert!(other.binding().import(&bytes).is_err());
    let mut v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    v["book"]["seed"] = json!(0);
    assert!(binding.import(&serde_json::to_vec(&v).unwrap()).is_err());
    n.pick = Some("blind-1".into());
    assert!(binding.export(&n).is_err());
}

#[test]
fn importing_twice_keeps_local_saves_and_conflicting_opinions_need_explicit_resolution() {
    let binding = catalog().binding();
    let mut here = Notebook::new("flat", "double");
    here.saved.insert("flat".into());
    here.pick = Some("double".into());
    let mut there = Notebook::new("double", "flat");
    there.saved.insert("double".into());
    there.notes.insert("flat".into(), "Too easy".into());
    there.blind = true;
    there.seed = 22;
    let once = binding.merge(&here, &there).unwrap();
    assert_eq!(once.pair, there.pair);
    assert_eq!(once.saved.len(), 2);
    assert_eq!(once.pick, here.pick);
    assert!(once.blind);
    assert_eq!(binding.merge(&once, &there).unwrap(), once);
    there.pick = Some("flat".into());
    assert!(binding.merge(&once, &there).is_err());
    there.pick = None;
    there.notes.insert("flat".into(), "Hard".into());
    assert!(binding.merge(&once, &there).is_err());
}
