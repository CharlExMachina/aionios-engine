//! Same input stream, same digests: across host frame schedules, and between
//! a live session and replays of its recording.
mod common;
use aion_replay::{Digest, Recording};
use aion_session::{Config, RecordError, Session};
use common::*;
use std::collections::BTreeSet;

/// Ten seconds of timestamped key edges from four sources. Each source's
/// stamps are monotone and every press is followed by its release.
fn stream() -> Vec<(u64, usize, Key)> {
    let mut rng = Rng(7);
    let mut out = Vec::new();
    let mut at = [1_000u64; 4];
    for i in 0..600u64 {
        let source = (i % 4) as usize;
        let key = [0u8, 1, 2, 3][source];
        at[source] += 20_000 + rng.below(40_000);
        out.push((at[source], source, Key::Down(key)));
        at[source] += 1 + rng.below(30_000);
        out.push((at[source], source, Key::Up(key)));
    }
    out.sort_by_key(|e| e.0);
    out
}

struct Live {
    tape: Vec<(u64, Vec<Cmd>)>,
    digest: Digest,
    /// (tick, digest) after every advance call.
    marks: Vec<(u64, Digest)>,
    recording: Recording<World, Cmd>,
}

/// Drive a live session at one of several frame cadences with jitter.
/// `stamped` false is the negative control: every edge is stamped with the
/// frame time it was delivered at.
fn live(schedule: u64, stamped: bool) -> Live {
    let events = stream();
    let mut s: Session<Roomy, 256, 4> =
        Session::new(World::default(), 0, Config::of::<Roomy>()).unwrap();
    let (mut now, mut next, mut frame, mut marks) = (0u64, 0, 0u64, Vec::new());
    while now < 30_000_000 {
        let hz = [30, 50, 60, 90, 120, 144, 165, 240][(schedule % 8) as usize];
        let stride = 1_000_000 / hz;
        let jitter = ((frame + 17) * 1217 + schedule * 6991) % (1 + stride / 3);
        let interval = if schedule < 8 {
            stride
        } else {
            stride + jitter - stride / 6
        };
        now = (now + interval).min(30_000_000);
        while next < events.len() && events[next].0 <= now {
            let (at, source, key) = events[next];
            s.push(source, if stamped { at } else { now }, now, key)
                .unwrap();
            next += 1;
        }
        s.advance(now).unwrap();
        marks.push((s.tick(), s.digest()));
        frame += 1;
    }
    assert_eq!(s.tick(), 3600);
    assert_eq!(s.counters().overflows, 0);
    assert_eq!(s.counters().samples, 1200);
    Live {
        tape: s.batches().to_vec(),
        digest: s.digest(),
        marks,
        recording: s.recording().unwrap(),
    }
}

#[test]
fn every_frame_schedule_commits_the_same_ticks_and_digests() {
    let runs: Vec<_> = (0..16).map(|s| live(s, true)).collect();
    let tapes: BTreeSet<_> = runs.iter().map(|r| format!("{:?}", r.tape)).collect();
    let digests: BTreeSet<_> = runs.iter().map(|r| r.digest).collect();
    assert_eq!(tapes.len(), 1);
    assert_eq!(digests.len(), 1);
    let control: BTreeSet<_> = (0..16).map(|s| live(s, false).digest).collect();
    assert!(
        control.len() > 1,
        "frame-stamped input depends on the schedule"
    );
}

#[test]
fn the_live_chain_equals_the_replayed_recording_at_every_observed_tick() {
    let run = live(11, true);
    for (tick, digest) in &run.marks {
        assert_eq!(run.recording.digest(*tick), Some(*digest), "tick {tick}");
    }
    assert_eq!(run.recording.final_digest(), run.digest);
    run.recording.verify::<Roomy>().unwrap();

    // Round trip through the file format, then replay from a checkpoint.
    let bytes = run.recording.encode().unwrap();
    let decoded = Recording::<World, Cmd>::decode(&bytes).unwrap();
    assert_eq!(decoded.final_digest(), run.digest);
    decoded.verify::<Roomy>().unwrap();
    assert!(decoded.checkpoints().count() >= 2);
    decoded.replay::<Roomy>(2400, 3600).unwrap();

    // A fresh session fed the sealed tape reproduces every tick's digest.
    let mut playback: Session<Roomy, 256, 4> =
        Session::new(World::default(), 0, Config::of::<Roomy>()).unwrap();
    let mut tape = decoded.tape().clone();
    while playback.tick() < tape.ticks() {
        playback.step_with(&mut tape).unwrap();
        assert_eq!(
            Some(playback.digest()),
            decoded.digest(playback.tick()),
            "tick {}",
            playback.tick()
        );
    }
    assert_eq!(playback.batches(), &run.tape[..]);
}

#[test]
fn a_truncated_recording_is_refused_while_play_continues() {
    let config = Config {
        record_limit: 3,
        ..Config::of::<Roomy>()
    };
    let mut s: Session<Roomy, 16, 4> = Session::new(World::default(), 0, config).unwrap();
    for n in 0..3 {
        s.submit(Cmd::Mark(n)).unwrap();
    }
    s.step().unwrap();
    assert!(s.recording().is_ok());
    s.submit(Cmd::Mark(9)).unwrap();
    s.step().unwrap();
    assert!(s.truncated());
    assert_eq!(s.recording().unwrap_err(), RecordError::Truncated);
    assert_eq!(s.tape().unwrap_err(), RecordError::Truncated);
    assert_eq!(s.state().marks, 12);
}

#[test]
fn rested_commands_are_recorded_like_any_other() {
    let mut s = session::<8>(0);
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

/// Presentation observes every committed tick in order, also when one
/// advance commits several, and a script feeds a demo without live input.
#[test]
fn hooks_see_each_committed_tick_and_script_a_demo() {
    #[derive(Default)]
    struct Stage {
        seen: Vec<(u64, i64, usize)>,
    }
    impl aion_session::Hooks<Roomy> for Stage {
        fn script(&mut self, tick: u64, commands: &mut Vec<Cmd>) {
            if tick == 2 {
                commands.push(Cmd::Steer(1));
            }
        }
        fn committed(&mut self, tick: u64, state: &World, events: &[Ev]) {
            self.seen.push((tick, state.x, events.len()));
        }
    }
    let mut s: Session<Roomy, 16, 4> =
        Session::new(World::default(), 0, Config::of::<Roomy>()).unwrap();
    let mut stage = Stage::default();
    assert_eq!(s.advance_with(5 * TICK_US + 5, &mut stage), Ok(5));
    assert_eq!(
        stage.seen,
        [(1, 0, 0), (2, 1, 1), (3, 2, 1), (4, 3, 1), (5, 4, 1)]
    );
    assert_eq!(s.events().len(), 4);
    assert_eq!(s.events()[0], (2, Ev::Moved(1)));
    assert_eq!(s.tape().unwrap().at(2), &[Cmd::Steer(1)]);
}
