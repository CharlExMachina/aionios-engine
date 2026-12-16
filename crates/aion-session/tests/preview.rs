//! Paused edits preview on a disposable copy and never reach the digest.
mod common;
use aion_session::{Pause, Refused};
use common::*;

#[test]
fn a_preview_shows_pending_commands_without_touching_the_committed_tick() {
    let mut s = session::<4096>(0);
    let start = s.digest();
    s.submit(Cmd::Press).unwrap();
    s.submit(Cmd::Mark(5)).unwrap();
    let (preview, events) = s.preview();
    assert!(preview.held);
    assert_eq!(preview.marks, 5);
    assert_eq!(events, &[Ev::Pressed]);
    assert_eq!(s.shown().0, preview);
    assert_eq!(*s.state(), World::default(), "committed state unchanged");
    assert_eq!((s.tick(), s.digest()), (0, start));

    // Edits made in many small previews commit exactly like the same
    // commands submitted at once.
    for n in 0..100 {
        s.submit(Cmd::Mark(n)).unwrap();
        s.submit(Cmd::Mark(-n)).unwrap();
        let _ = s.preview();
    }
    s.step().unwrap();
    let mut twin = session::<4096>(0);
    let mut batch = vec![Cmd::Press, Cmd::Mark(5)];
    batch.extend((0..100).flat_map(|n| [Cmd::Mark(n), Cmd::Mark(-n)]));
    let mut tape = aion_replay::Tape::new(1, vec![(1, batch)]).unwrap();
    twin.step_with(&mut tape).unwrap();
    assert_eq!(s.digest(), twin.digest());
    assert_eq!(s.state(), twin.state());

    // After the commit the preview is the committed tick again, and a new
    // edit starts from it, not from the discarded copy.
    assert_eq!(s.preview(), (s.state(), &[Ev::Pressed][..]));
    s.submit(Cmd::Mark(1)).unwrap();
    assert_eq!(s.preview().0.marks, 6);
    assert!(s.preview().1.is_empty());
}

#[test]
fn a_game_without_a_preview_shows_the_committed_state() {
    struct Plain;
    impl aion_core::Game for Plain {
        const TICK_HZ: u32 = 60;
        const RULES: &'static str = "plain/1";
        type State = i64;
        type Command = i64;
        type Event = ();
        fn step(state: &mut i64, commands: &[i64], _: &mut Vec<()>) {
            *state += commands.iter().sum::<i64>();
        }
    }
    impl aion_session::Controls for Plain {
        const PENDING: usize = 4;
        type Mapper = aion_session::Direct;
        fn rest(_: &i64, _: &mut Vec<i64>) {}
    }
    let mut s: aion_session::Session<Plain> =
        aion_session::Session::new(0, 0, aion_session::Config::of::<Plain>()).unwrap();
    s.submit(7).unwrap();
    assert_eq!(*s.preview().0, 0);
    s.push(0, 1, 1, 5).unwrap();
    assert_eq!(s.advance(1_000_000 / 60 + 1), Ok(1));
    assert_eq!(*s.state(), 12, "untimed first, then the mapped sample");
}

#[test]
fn paused_edits_keep_flowing_and_commit_on_a_frame_advance() {
    let mut s = session::<4096>(0);
    s.pause(Pause::Player, 0).unwrap();
    s.submit(Cmd::Steer(1)).unwrap();
    s.submit(Cmd::Press).unwrap();
    assert_eq!(
        s.pending().len(),
        2,
        "untimed edits are not rested by a pause"
    );
    assert_eq!(
        s.push(0, 10, 10, Key::Down(0)),
        Err(Refused::Paused(Pause::Player))
    );
    assert_eq!(s.advance(1_000_000), Err(Refused::Paused(Pause::Player)));
    assert_eq!(s.tick(), 0);
    s.step().unwrap();
    assert_eq!(s.tick(), 1);
    assert!(s.state().held && s.state().axis == 1);
    assert_eq!(s.paused(), Some(Pause::Player));
}

#[test]
fn a_pending_loss_shows_the_frozen_tick() {
    let mut s = session::<4096>(0);
    s.submit(Cmd::Press).unwrap();
    let loss = s.lost(s.gate().epoch(), 0).unwrap();
    assert_eq!(loss.rested, 1);
    assert_eq!(s.pending(), &[Cmd::Press, Cmd::Cancel]);
    assert_eq!(s.shown(), (&World::default(), &[][..]));
    assert!(!s.preview().0.held && s.preview().0.cancels == 1);
}
