use aion_core::replay::{Envelope, Error, Recorder, Recording, Tape, record};
use aion_core::world::Scene;
use aion_core::{Game, Runtime};
use serde::Serialize;
use std::cell::Cell;

#[derive(Serialize)]
struct Counter<const V: u8 = 1> {
    stride: i64,
    #[serde(skip)]
    steps: Cell<usize>,
    #[serde(skip)]
    cue: i32,
}

impl<const V: u8> Game for Counter<V> {
    type Command = i32;
    type Event = i32;
    type State = i64;
    const RULES: &'static str = if V == 1 { "counter/1" } else { "counter/2" };
    const TICK_HZ: u32 = 60;
    fn step(&self, n: &mut i64, commands: &[i32], events: &mut Vec<i32>) {
        self.steps.set(self.steps.get() + 1);
        *n += self.stride;
        for cmd in commands {
            *n += i64::from(*cmd);
            if *cmd == 4 {
                events.push(self.cue);
            }
        }
    }
}

fn counter<const V: u8>(stride: i64, cue: i32) -> Counter<V> {
    Counter {
        stride,
        cue,
        steps: Cell::default(),
    }
}

fn scene() -> Scene<Counter> {
    Scene::new("example", "city/docks", counter(1, 1)).unwrap()
}

fn sample() -> Recording<i64, i32> {
    record(
        scene(),
        0,
        Tape::new(600, vec![(22, vec![-1]), (499, vec![4, -4])]).unwrap(),
        60,
    )
    .unwrap()
}

#[test]
fn every_restored_tick_matches_and_exact_seek_does_not_repeat_a_cue() {
    let bytes = sample().encode().unwrap();
    let scene = scene();
    let decoded = Recording::decode(&scene, &bytes).unwrap();
    let full = decoded.verify(&scene).unwrap();
    assert_eq!(full.tick(), 600);
    assert_eq!(*full.state(), 599);
    for from in decoded.checkpoints() {
        let restored = decoded.replay(&scene, from, 600).unwrap();
        assert_eq!(restored.state(), full.state());
    }
    let crossing = decoded.replay(&scene, 498, 499).unwrap();
    assert_eq!(crossing.events(), &[1]);
    assert!(
        decoded
            .replay(&scene, 540, 540)
            .unwrap()
            .events()
            .is_empty()
    );
    assert!(decoded.seek(&scene, 601).is_err());
    assert!(
        decoded
            .seek(&scene, 600)
            .unwrap()
            .advance()
            .unwrap()
            .is_none()
    );
}

#[test]
fn verification_stops_before_exposing_an_event_only_divergence() {
    let replay = sample();
    let changed = Scene::new("example", "city/docks", counter::<2>(1, 1)).unwrap();
    assert!(matches!(
        replay.verify(&changed),
        Err(Error::Incompatible { field: "rules", .. })
    ));
    let faulty = Scene::new("example", "city/docks", counter::<1>(1, 2)).unwrap();
    let mut playback = replay.seek(&faulty, 0).unwrap();
    let mut drawn = 0;
    while let Ok(Some(game)) = playback.advance() {
        drawn = game.tick();
    }
    assert_eq!(drawn, 498);
    assert_eq!(playback.runtime().tick(), drawn);
    assert!(matches!(
        playback.advance(),
        Err(Error::Diverged { tick: 499, .. })
    ));
}

#[test]
fn identity_is_checked_before_decoding_the_body() {
    let mut bytes = sample().encode().unwrap();
    let end = 10 + u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
    bytes.truncate(end);
    bytes.extend_from_slice(blake3::hash(&bytes).as_bytes());
    let envelope = Envelope::open(&bytes).unwrap();
    assert_eq!(envelope.identity().scene.as_str(), "city/docks");
    for (field, wrong) in [
        (
            "scene",
            Scene::new("example", "lab/docks", counter::<1>(1, 1)).unwrap(),
        ),
        (
            "target",
            Scene::new("other", "city/docks", counter(1, 1)).unwrap(),
        ),
        (
            "gameplay",
            Scene::new("example", "city/docks", counter(5, 1)).unwrap(),
        ),
        (
            "seed",
            Scene::configured("example", "city/docks", counter(1, 1), 9, &()).unwrap(),
        ),
        (
            "options",
            Scene::configured("example", "city/docks", counter(1, 1), 0, &12).unwrap(),
        ),
    ] {
        assert!(
            matches!(Recording::decode(&wrong,&bytes), Err(Error::Incompatible { field: actual, .. }) if field == actual)
        );
        assert_eq!(wrong.game().steps.get(), 0);
    }
    assert!(matches!(envelope.decode(&scene()), Err(Error::Codec(_))));
}

#[test]
fn corrupt_truncated_or_unordered_records_are_rejected() {
    let mut bytes = sample().encode().unwrap();
    for len in [0, 7, 32, bytes.len() - 1] {
        assert!(Recording::decode(&scene(), &bytes[..len]).is_err());
    }
    bytes[127] ^= 2;
    assert_eq!(
        Recording::decode(&scene(), &bytes).unwrap_err(),
        Error::BadFile("checksum mismatch")
    );
    assert!(Tape::new(10, vec![(2, vec![1]), (2, vec![2])]).is_err());
    assert!(Tape::new(10, vec![(0, vec![1])]).is_err());
    assert!(Tape::new(10, vec![(11, vec![1])]).is_err());
    assert!(Tape::<i32>::new(u64::MAX, vec![]).is_err());
}

#[test]
fn empty_runs_still_bind_the_initial_state_and_scene() {
    let run = |s: Scene<Counter>, n| record(s, n, Tape::new(0, vec![]).unwrap(), 0).unwrap();
    let a = run(scene(), 17);
    let b = run(scene(), 99);
    let other = run(
        Scene::new("example", "lab/docks", counter(1, 1)).unwrap(),
        17,
    );
    assert_ne!(a.final_digest(), b.final_digest());
    assert_ne!(a.final_digest(), other.final_digest());
    assert_eq!(*a.verify(&scene()).unwrap().state(), 17);
}

#[test]
fn saving_never_steps_and_overflow_recovers_at_the_absolute_tick() {
    let scene = scene();
    let mut recorder = Recorder::new(Runtime::new(scene.clone(), 0), 2, 2).unwrap();
    recorder.step(&[1]).unwrap();
    recorder.step(&[2]).unwrap();
    let first = recorder.recording().unwrap().encode().unwrap();
    assert_eq!(scene.game().steps.get(), 2);
    recorder.step(&[3]).unwrap();
    recorder.step(&[]).unwrap();
    assert_eq!(
        recorder.recording().unwrap_err(),
        Error::Truncated { tick: 3 }
    );
    let anchor = recorder.digest();
    recorder.begin().unwrap();
    for batch in [&[4][..], &[], &[5], &[]] {
        recorder.step(batch).unwrap();
    }
    let saved = recorder.recording().unwrap().encode().unwrap();
    assert_eq!(scene.game().steps.get(), 8);
    let recording = Recording::decode(&scene, &saved).unwrap();
    assert_eq!(recording.start(), 4);
    assert_eq!(recording.end(), 8);
    assert_eq!(recording.digest(4), Some(anchor));
    assert_eq!(recording.tape().at(1), &[4]);
    assert_eq!(recording.checkpoints().collect::<Vec<_>>(), [6, 8]);
    assert!(recording.seek(&scene, 3).is_err());
    assert_eq!(recording.seek(&scene, 7).unwrap().runtime().state(), &22);
    assert_eq!(scene.game().steps.get(), 9);
    assert_eq!(recording.verify(&scene).unwrap().state(), &23);
    assert_eq!(
        Recording::decode(&scene, &first)
            .unwrap()
            .verify(&scene)
            .unwrap()
            .state(),
        &5
    );
    let full = record(
        scene,
        0,
        Tape::new(
            8,
            vec![
                (1, vec![1]),
                (2, vec![2]),
                (3, vec![3]),
                (5, vec![4]),
                (7, vec![5]),
            ],
        )
        .unwrap(),
        0,
    )
    .unwrap();
    assert_eq!(recording.final_digest(), full.final_digest());
}

#[test]
fn every_sealed_digest_is_addressable_without_game_code() {
    let recording = sample();
    let bytes = recording.encode().unwrap();
    let envelope = Envelope::open(&bytes).unwrap();
    for tick in envelope.start()..=envelope.end() {
        assert_eq!(
            envelope.digest(tick).unwrap(),
            recording.digest(tick).unwrap()
        );
    }
    assert!(envelope.digest(envelope.end() + 1).is_err());
}
