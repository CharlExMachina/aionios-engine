use crate::common::*;
use aion_session::{Pause, Refused};

#[test]
fn a_preview_shows_pending_commands_without_touching_the_committed_tick() {
    let mut s = edit::<Lamp<4096>>(0);
    let start = s.digest();
    s.submit(Cmd::Press).unwrap();
    s.submit(Cmd::Mark(5)).unwrap();
    let (shown, events) = s.shown();
    assert!(shown.held);
    assert_eq!(shown.marks, 5);
    assert!(events.is_empty(), "the latest edit's events only");
    s.submit(Cmd::Release).unwrap();
    assert_eq!(s.shown().1, &[Ev::Released]);
    assert_eq!(*s.state(), World::default());
    assert_eq!((s.tick(), s.digest()), (0, start));

    for n in 0..100 {
        s.submit(Cmd::Mark(n)).unwrap();
        s.submit(Cmd::Mark(-n)).unwrap();
    }
    s.step().unwrap();
    let mut batch = vec![Cmd::Press, Cmd::Mark(5), Cmd::Release];
    batch.extend((0..100).flat_map(|n| [Cmd::Mark(n), Cmd::Mark(-n)]));
    let mut twin = edit::<Lamp<4096>>(0);
    *twin.hooks_mut() = script(vec![(1, batch)]);
    twin.step().unwrap();
    assert_eq!(s.digest(), twin.digest());

    assert_eq!(s.shown(), (s.state(), &[Ev::Pressed, Ev::Released][..]));
    s.submit(Cmd::Mark(1)).unwrap();
    assert_eq!(s.shown().0.marks, 6);
}

#[test]
fn a_game_without_a_preview_shows_the_committed_state() {
    let mut s = edit::<Plain<4>>(0);
    s.submit(Cmd::Press).unwrap();
    assert!(!s.shown().0.held);
    s.step().unwrap();
    assert!(s.shown().0.held);
}

#[test]
fn paused_edits_keep_flowing_and_commit_on_a_frame_advance() {
    let mut s = edit::<Lamp<4096>>(0);
    s.pause(Pause::Player, 0).unwrap();
    s.submit(Cmd::Steer(1)).unwrap();
    s.submit(Cmd::Press).unwrap();
    s.pause(Pause::Player, 10).unwrap();
    assert_eq!(
        s.pending().len(),
        2,
        "untimed edits are not rested by a pause"
    );
    assert_eq!(s.advance(1_000_000), Err(Refused::Paused(Pause::Player)));
    assert_eq!(s.tick(), 0);
    s.step().unwrap();
    assert!(s.state().held && s.state().axis == 1);
    assert_eq!(s.paused(), Some(Pause::Player));
}

#[test]
fn a_loss_shows_the_frozen_tick_until_the_next_edit_or_commit() {
    let mut s = edit::<Lamp<4096>>(0);
    s.submit(Cmd::Press).unwrap();
    s.step().unwrap();
    s.submit(Cmd::Steer(1)).unwrap();
    let loss = s.lost(s.gate().epoch(), 0).unwrap();
    assert_eq!(loss.rested, 2);
    assert_eq!(s.pending(), &[Cmd::Steer(1), Cmd::Cancel, Cmd::Steer(0)]);
    let frozen = s.state().clone();
    assert_eq!(s.shown(), (&frozen, &[][..]));
    let e = loss.ticket.epoch;
    assert!(s.frame_ready(e, 1) && s.resume(e, 0));
    assert_eq!(s.shown(), (&frozen, &[][..]), "frozen after resume");
    s.submit(Cmd::Mark(1)).unwrap();
    let (shown, _) = s.shown();
    assert!(!shown.held && shown.axis == 0 && shown.marks == 1);
}
