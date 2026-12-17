use aion_experiments::*;
use serde_json::json;
use std::{fs, path::PathBuf};

struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "aion-experiments-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn open(&self) -> Experiment {
        Experiment::open(&self.0, "Bonus", "scoring", "first").unwrap()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn report() -> Report {
    serde_json::from_value(
        json!({"rules":"bonus/1","fixture":{"levels":2},"reference":"flat",
 "variants":[{"id":"flat","settings":{"bonus":1},"evidence":{"score":7}},
 {"id":"double","settings":{"bonus":2},"evidence":{"score":14}}]}),
    )
    .unwrap()
}
fn frozen() -> Project {
    let p = Project::new();
    Catalog::freeze("Bonus", "scoring", "first", "engine", report())
        .unwrap()
        .install(&p.0)
        .unwrap();
    p
}
#[test]
fn each_edition_freezes_once_and_opens_only_its_own_catalog() {
    let p = frozen();
    let c = Catalog::freeze("Bonus", "scoring", "first", "engine", report()).unwrap();
    assert!(c.install(&p.0).is_err());
    let mut other = report();
    other.variants[1].settings = json!({"bonus":3});
    Catalog::freeze("Bonus", "scoring", "second", "engine", other)
        .unwrap()
        .install(&p.0)
        .unwrap();
    assert_eq!(
        p.open().catalog().variant("double").unwrap().settings["bonus"],
        2
    );
    let second = Experiment::open(&p.0, "Bonus", "scoring", "second").unwrap();
    assert_eq!(
        second.catalog().variant("double").unwrap().settings["bonus"],
        3
    );
    assert!(Experiment::open(&p.0, "Bonus", "../scoring", "first").is_err());
    assert!(Experiment::open(&p.0, "Wrong", "scoring", "first").is_err());
    assert!(Experiment::open(&p.0, "Bonus", "scoring", "third").is_err());
    let catalogs = p.0.join("experiments/scoring/catalogs");
    fs::rename(catalogs.join("second.json"), catalogs.join("third.json")).unwrap();
    assert!(Experiment::open(&p.0, "Bonus", "scoring", "third").is_err());
}

#[test]
fn production_needs_current_evidence_and_rollback_preserves_the_comparison() {
    let p = frozen();
    let e = p.open();
    let first = e.head().unwrap();
    assert!(e.selection().is_none());
    let proof = report().variants[1].clone();
    let choice = Choice::Promote("double".into());
    let approval = Approval {
        expected: &first,
        by: "Mae",
        reason: "Too quiet",
        engine: "engine",
    };
    assert!(
        e.decide(&choice, &approval, &report(), &report().variants[0])
            .is_err()
    );
    let mut stale = report();
    stale.variants[1].settings = json!({"bonus":9});
    assert!(e.decide(&choice, &approval, &stale, &proof).is_err());
    assert_eq!(first, p.open().head().unwrap());
    let info = Approval {
        expected: &first,
        by: "Mae",
        reason: "Found both hidden coins",
        engine: "current",
    };
    e.decide(&choice, &info, &report(), &proof).unwrap();
    assert!(e.decide(&choice, &info, &report(), &proof).is_err());
    let after = p.open();
    assert_eq!(after.selection().unwrap().id, "double");
    assert!(
        after
            .decide(&Choice::Rollback, &info, &report(), &report().variants[0])
            .is_err()
    );
    let head = after.head().unwrap();
    after
        .decide(
            &Choice::Rollback,
            &Approval {
                expected: &head,
                ..info
            },
            &report(),
            &report().variants[0],
        )
        .unwrap();
    let rollback = p.open();
    assert!(rollback.selection().is_none());
    assert_eq!(rollback.decisions().len(), 2);
    assert_ne!(rollback.head().unwrap(), first);
    assert_eq!(rollback.catalog().report.reference, "flat");
    let path = p.0.join("experiments/scoring/decisions/00000001.json");
    let changed = fs::read_to_string(&path).unwrap().replace("Mae", "Una");
    fs::write(path, changed).unwrap();
    assert!(Experiment::open(&p.0, "Bonus", "scoring", "first").is_err());
}

#[test]
fn repeated_evaluations_are_idempotent_and_cannot_promote_a_pick() {
    let p = frozen();
    let mut n = Notebook::new("flat", "double");
    n.pick = Some("double".into());
    n.blind = true;
    let e = p.open();
    let before = e.head().unwrap();
    let first = e.record("Alex", "turn felt good", &n).unwrap();
    assert_eq!(e.record("Alex", "turn felt good", &n).unwrap().id, first.id);
    n.pick = Some("flat".into());
    assert_ne!(e.record("Alex", "prefer this", &n).unwrap().id, first.id);
    let e = p.open();
    let all = e.evaluations().unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(e.head().unwrap(), before);
    assert!(e.selection().is_none());
    assert_eq!(
        all.iter()
            .find(|r| r.id == first.id)
            .unwrap()
            .book
            .pick
            .as_deref(),
        Some("double")
    );
}

#[test]
fn new_edition_needs_fresh_proof_even_if_the_same_label_exists() {
    let p = frozen();
    let e = p.open();
    let choice = Choice::Promote("double".into());
    let a = Approval {
        expected: &e.head().unwrap(),
        by: "Lee",
        reason: "Two coins",
        engine: "engine",
    };
    e.decide(&choice, &a, &report(), &report().variants[1])
        .unwrap();
    let review = e
        .record("Lee", "Two coins", &Notebook::new("flat", "double"))
        .unwrap();
    let mut r = report();
    r.variants[1].evidence["score"] = json!(18);
    Catalog::freeze("Bonus", "scoring", "next", "new", r.clone())
        .unwrap()
        .install(&p.0)
        .unwrap();
    let next = Experiment::open(&p.0, "Bonus", "scoring", "next").unwrap();
    assert!(next.production().is_err());
    assert!(next.selection().is_none());
    assert_eq!(next.decisions()[0].variant.as_deref(), Some("double"));
    assert!(next.candidate(&Choice::Rollback).is_err());
    assert_eq!(next.evaluations().unwrap()[0].id, review.id);
    let b = Approval {
        expected: &next.head().unwrap(),
        engine: "new",
        ..a
    };
    next.decide(&choice, &b, &r, &r.variants[1]).unwrap();
    assert_eq!(
        Experiment::open(&p.0, "Bonus", "scoring", "next")
            .unwrap()
            .production()
            .unwrap()
            .evidence["score"],
        18
    );
}

#[test]
fn record_just_two_of_a_hundred_observations() {
    let p = Project::new();
    let mut r = report();
    r.reference = "v01".into();
    r.variants = (1..=100)
        .map(|i| Variant {
            id: format!("v{i:02}"),
            settings: json!({"bonus":i}),
            evidence: json!({"score":i}),
        })
        .collect();
    let c = Catalog::freeze("Bonus", "scoring", "first", "engine", r).unwrap();
    c.install(&p.0).unwrap();
    let mut book = Notebook::new("v35", "v01");
    book.blind = true;
    book.seed = 35673210;
    book.pick = Some("v35".into());
    book.saved.insert("v97".into());
    for i in 1..=100 {
        book.notes
            .insert(format!("v{i:02}"), format!("Feedback number {i}."));
    }
    let project = p.open();
    let before = project.head().unwrap();
    assert!(c.only_notes(&book, &[]).is_err());
    assert!(
        c.only_notes(&book, &["v02".into(), "unknown".into()])
            .is_err()
    );
    assert!(c.only_notes(&book, &["v23".into(), "v23".into()]).is_err());
    assert!(project.evaluations().unwrap().is_empty());
    let chosen = c.only_notes(&book, &["v81".into(), "v03".into()]).unwrap();
    let e = project.record("Lee", "", &chosen).unwrap();
    let other = c.only_notes(&book, &["v03".into(), "v81".into()]).unwrap();
    assert_eq!(project.record("Lee", "", &other).unwrap().id, e.id);
    let saved = p.open().evaluations().unwrap();
    assert_eq!(saved.len(), 1);
    let mut clean = Notebook::new("v03", "v81");
    clean
        .notes
        .insert("v03".into(), "Feedback number 3.".into());
    clean
        .notes
        .insert("v81".into(), "Feedback number 81.".into());
    assert_eq!(saved[0].book, clean);
    assert_eq!(book.notes.len(), 100);
    assert_eq!(project.head().unwrap(), before);
}
