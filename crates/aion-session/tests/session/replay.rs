use crate::common::*;
use crate::schedule::drive;
use aion_core::replay::Recording;
use aion_session::{Config, Played, Session, Untimed};

#[test]
fn the_live_chain_equals_the_replayed_recording_at_every_observed_tick() {
    let run = drive(11, true);
    for (tick, digest) in &run.marks {
        assert_eq!(run.recording.digest(*tick), Some(*digest), "tick {tick}");
    }
    assert_eq!(run.recording.final_digest(), run.digest);
    run.recording.verify(&scene::<Lamp<3>>()).unwrap();

    let bytes = run.recording.encode().unwrap();
    let decoded = Recording::<World, Cmd>::decode(&scene::<Lamp<3>>(), &bytes).unwrap();
    let end = decoded.tape().ticks();
    assert_eq!(decoded.final_digest(), run.digest);
    assert!(decoded.checkpoints().count() >= 1);
    decoded.replay(&scene::<Lamp<3>>(), end / 2, end).unwrap();

    let mut playback: Replay<Lamp<3>> = Session::new(
        scene(),
        World::default(),
        0,
        Config::of::<Lamp<3>>(),
        Played(decoded.tape().clone()),
        Stage::default(),
    )
    .unwrap();
    while playback.tick() < end {
        playback.step().unwrap();
        assert_eq!(Some(playback.digest()), decoded.digest(playback.tick()));
    }
    assert_eq!(playback.batches(), &run.tape[..]);
}

#[test]
fn a_truncated_recording_is_refused_while_play_continues() {
    let config = Config {
        record_limit: 3,
        ..Config::of::<Lamp<4096>>()
    };
    let mut s: Edit<Lamp<4096>> = Session::new(
        scene(),
        World::default(),
        0,
        config,
        Untimed,
        Stage::default(),
    )
    .unwrap();
    for n in 0..3 {
        s.submit(Cmd::Mark(n)).unwrap();
    }
    s.step().unwrap();
    assert!(s.recording().is_ok());
    s.submit(Cmd::Mark(9)).unwrap();
    s.step().unwrap();
    assert!(s.truncated());
    assert_eq!(
        s.recording().unwrap_err(),
        aion_core::replay::Error::Truncated { tick: 2 }
    );
    assert_eq!(s.batches().len(), 1);
    assert_eq!(s.state().marks, 12);
}

#[test]
fn rested_commands_are_recorded_like_any_other() {
    let mut s = edit::<Lamp<8>>(0);
    s.submit(Cmd::Press).unwrap();
    for n in 0..7 {
        s.submit(Cmd::Mark(n)).unwrap();
    }
    assert!(s.submit(Cmd::Release).is_err());
    s.step().unwrap();
    let recording = s.recording().unwrap();
    assert_eq!(recording.tape().at(1).last(), Some(&Cmd::Cancel));
    assert_eq!(recording.final_digest(), s.digest());
}

#[test]
fn one_large_tick_does_not_make_later_batches_expensive() {
    let mut s = edit::<Lamp<4096>>(0);
    for n in 0..4096 {
        s.submit(Cmd::Mark(n)).unwrap();
    }
    s.step().unwrap();
    for _ in 0..10 {
        s.submit(Cmd::Mark(1)).unwrap();
        s.step().unwrap();
    }
    let lengths: usize = s.batches().iter().map(|(_, b)| b.len()).sum();
    let retained: usize = s.batches().iter().map(|(_, b)| b.capacity()).sum();
    assert_eq!(lengths, 4096 + 10);
    assert_eq!(retained, lengths);

    let mut batches = vec![(1, (0..5000).map(Cmd::Mark).collect())];
    batches.extend((2..12).map(|t| (t, vec![Cmd::Mark(1)])));
    let mut p = replay::<Lamp<4096>>(batches);
    for _ in 0..11 {
        p.step().unwrap();
    }
    let lengths: usize = p.batches().iter().map(|(_, b)| b.len()).sum();
    let retained: usize = p.batches().iter().map(|(_, b)| b.capacity()).sum();
    assert_eq!(lengths, 5000 + 10);
    assert_eq!(retained, lengths);
}
