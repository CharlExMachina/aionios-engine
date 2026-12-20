use crate::common::*;
use aion_session::{Config, Pause, Progress, Refused, Session, Untimed};

fn holding() -> World {
    World {
        held: true,
        axis: 1,
        ..World::default()
    }
}

#[test]
fn a_session_that_starts_holding_rests_on_overflow_before_any_input() {
    let mut s = live::<Lamp<4>, 1>(holding(), 0);
    s.push(0, 10, 10, Key::Up(3)).unwrap();
    assert_eq!(
        s.push(0, 20, 20, Key::Up(0)),
        Err(Refused::Full { discarded: 1 })
    );
    assert_eq!(s.pending(), &[Cmd::Cancel, Cmd::Steer(0)]);
    s.step().unwrap();
    assert!(!s.state().held && s.state().axis == 0);
}

#[test]
fn a_session_that_starts_holding_rests_on_loss_and_pause_before_any_input() {
    let mut s = edit::<Lamp<4>>(0);
    assert_eq!(s.lost(s.gate().epoch(), 0).unwrap().rested, 0);
    let mut held: Edit<Lamp<4>> = Session::new(
        scene(),
        holding(),
        0,
        Config::of::<Lamp<4>>(),
        Untimed,
        Stage::default(),
    )
    .unwrap();
    assert_eq!(held.lost(held.gate().epoch(), 0).unwrap().rested, 2);
    let mut paused = live::<Lamp<4>, 16>(holding(), 0);
    paused.pause(Pause::Player, 0).unwrap();
    assert_eq!(paused.pending(), &[Cmd::Cancel, Cmd::Steer(0)]);
}

#[test]
fn a_neutral_game_with_a_blanket_clear_adds_nothing_before_input() {
    let mut s = live::<Plain<4>, 16>(World::default(), 0);
    s.pause(Pause::Player, 0).unwrap();
    assert!(s.unpause(10));
    s.lost(s.gate().epoch(), 20).unwrap();
    assert!(s.pending().is_empty());
    let mut held = live::<Plain<4>, 16>(holding(), 0);
    held.pause(Pause::Player, 0).unwrap();
    assert_eq!(held.pending(), &[Cmd::Clear]);
}

#[test]
fn a_loss_during_a_pause_keeps_the_pause_after_resume() {
    let mut s = edit::<Lamp<8>>(0);
    s.pause(Pause::Player, 0).unwrap();
    let loss = s.lost(s.gate().epoch(), 0).unwrap();
    assert_eq!(s.paused(), Some(Pause::Player));
    assert_eq!(s.submit(Cmd::Press), Err(Refused::Suspended));
    assert_eq!(s.step(), Err(Refused::Suspended));
    s.pause(Pause::Focus, 5).unwrap();
    assert_eq!(s.paused(), Some(Pause::Focus));
    assert!(s.frame_ready(loss.ticket.epoch, 0));
    assert!(s.resume(loss.ticket.epoch, 1_000_000));
    assert_eq!(s.paused(), Some(Pause::Focus));
    assert_eq!(s.advance(2_000_000), Err(Refused::Paused(Pause::Focus)));
    assert!(s.unpause(3_000_000));
    assert_eq!(s.advance(3_000_000 + TICK_US + 1).unwrap().ticks, 1);
}

#[test]
fn unpausing_during_a_loss_resumes_straight_into_play() {
    let mut s = edit::<Lamp<8>>(0);
    s.pause(Pause::Player, 0).unwrap();
    let loss = s.lost(s.gate().epoch(), 0).unwrap();
    assert!(s.unpause(1));
    assert!(!s.unpause(2));
    assert_eq!(s.paused(), None);
    assert!(s.frame_ready(loss.ticket.epoch, 0));
    assert!(s.resume(loss.ticket.epoch, 1_000_000));
    assert_eq!(s.advance(1_000_000 + TICK_US + 1).unwrap().ticks, 1);
}

#[test]
fn refusals_change_nothing() {
    let mut s = live::<Lamp<8>, 16>(World::default(), 0);
    s.pause(Pause::Player, 0).unwrap();
    assert!(s.unpause(100));
    s.push(1, 110, 110, Key::Down(1)).unwrap();
    s.advance(3 * TICK_US).unwrap();
    let events = s.events().to_vec();
    let counters = *s.counters();
    assert!(!events.is_empty());
    assert_eq!(
        s.push(9, 5_000_000, 3 * TICK_US, Key::Down(2)),
        Err(Refused::InvalidSource)
    );
    assert_eq!(
        s.push(0, 50, 3 * TICK_US, Key::Down(0)),
        Err(Refused::OldEpoch)
    );
    assert_eq!(*s.counters(), counters);
    s.pause(Pause::Player, 3 * TICK_US).unwrap();
    let events = s.events().to_vec();
    let pending = s.pending().to_vec();
    assert_eq!(s.advance(4 * TICK_US), Err(Refused::Paused(Pause::Player)));
    assert_eq!(
        s.interrupt(4 * TICK_US, 4 * TICK_US),
        Err(Refused::Paused(Pause::Player))
    );
    assert_eq!(
        s.push(0, 4 * TICK_US, 4 * TICK_US, Key::Down(0)),
        Err(Refused::Paused(Pause::Player))
    );
    assert_eq!(s.events(), &events[..]);
    assert_eq!(s.pending(), &pending[..]);
    assert_eq!(*s.counters(), {
        let mut c = counters;
        c.rests += 1;
        c
    });
}

#[test]
fn a_resumed_clock_never_starts_before_the_input_epoch() {
    let mut s = live::<Lamp<8>, 16>(World::default(), 0);
    s.advance(1_000).unwrap();
    s.pause(Pause::Player, 50_000).unwrap();
    assert!(s.unpause(3_000));
    assert_eq!(s.input_epoch_us(), 50_000);
    assert_eq!(
        s.advance(3_000 + 2 * TICK_US + 1).unwrap(),
        Progress::default()
    );
    s.push(0, 50_000, 50_000, Key::Down(0)).unwrap();
    assert_eq!(s.advance(50_000 + TICK_US + 1).unwrap().ticks, 1);
    assert!(s.state().held);
}

#[test]
fn scripted_holds_are_not_rested_by_pauses_losses_or_focus_loss() {
    let mut s = demo::<Lamp<8>, _>(Keys::default(), vec![(1, vec![Cmd::Steer(1), Cmd::Press])]);
    s.step().unwrap();
    s.pause(Pause::Player, 10).unwrap();
    assert!(s.unpause(20));
    assert_eq!(s.interrupt(30, 30).unwrap().ticks, 1);
    assert!(s.unpause(40));
    let loss = s.lost(s.gate().epoch(), 50).unwrap();
    assert_eq!(loss.rested, 0);
    assert!(s.pending().is_empty());
    assert_eq!(s.batches().len(), 1);
    assert!(s.state().held && s.state().axis == 1);
}

#[test]
fn a_live_tap_in_a_scripted_session_leaves_the_script_hold_alone() {
    let mut s = demo::<Lamp<8>, _>(Keys::default(), vec![(1, vec![Cmd::Steer(1)])]);
    s.push(0, 10, 10, Key::Down(0)).unwrap();
    s.push(0, 20, 20, Key::Up(0)).unwrap();
    let loss = s.lost(s.gate().epoch(), 9_000).unwrap();
    assert_eq!((loss.progress.ticks, loss.rested), (1, 0));
    assert!(s.pending().is_empty());
    let e = loss.ticket.epoch;
    assert!(s.frame_ready(e, 1) && s.resume(e, 9_001));
    s.step().unwrap();
    assert_eq!(s.state().x, 2);
    assert_eq!(s.state().presses, 0, "live gameplay never enters a script");
    assert_eq!(s.batches(), &[(1, vec![Cmd::Steer(1)])]);

    let mut t = demo::<Lamp<8>, _>(
        Keys::default(),
        vec![(1, vec![Cmd::Steer(1)]), (2, vec![Cmd::Steer(0)])],
    );
    t.push(0, 10, 10, Key::Down(0)).unwrap();
    t.advance(2 * TICK_US + 1).unwrap();
    t.pause(Pause::Player, 2 * TICK_US + 2).unwrap();
    let loss = t.lost(t.gate().epoch(), 2 * TICK_US + 3).unwrap();
    assert_eq!(loss.rested, 0);
    assert!(t.pending().is_empty());
    assert!(!t.state().held && t.state().axis == 0);
}

#[test]
fn a_restart_never_rewinds_behind_a_lifecycle_stamp_at_tick_zero() {
    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    s.pause(Pause::Player, 500_000).unwrap();
    assert!(s.unpause(500_001));
    assert!(
        !s.start_clock(1_000),
        "only a fresh clock starts at a frame"
    );
    assert_eq!(s.advance(20_000).unwrap().ticks, 0);
    assert_eq!(s.advance(500_001 + TICK_US + 1).unwrap().ticks, 1);

    let mut u = edit::<Lamp<4096>>(0);
    u.pause(Pause::Player, 50_000).unwrap();
    assert!(u.unpause(3_000));
    assert_eq!(u.advance(20_000).unwrap().ticks, 0);
    assert_eq!(u.advance(50_000 + TICK_US + 1).unwrap().ticks, 1);

    let mut l = edit::<Lamp<4096>>(0);
    let loss = l.lost(l.gate().epoch(), 5_000).unwrap();
    assert!(l.frame_ready(loss.ticket.epoch, 0) && l.resume(loss.ticket.epoch, 2_000));
    assert_eq!(l.advance(12_000).unwrap().ticks, 0);
    let mut m = live::<Lamp<4096>, 16>(World::default(), 0);
    let loss = m.lost(m.gate().epoch(), 5_000).unwrap();
    assert!(m.frame_ready(loss.ticket.epoch, 0) && m.resume(loss.ticket.epoch, 2_000));
    assert_eq!(m.advance(12_000).unwrap().ticks, 0);

    let mut r = live::<Lamp<4096>, 16>(World::default(), 0);
    assert_eq!(r.advance(100_000).unwrap().ticks, 12);
    r.pause(Pause::Player, 50_000).unwrap();
    assert!(r.unpause(60_000));
    assert_eq!(r.advance(100_000).unwrap().ticks, 0, "a late pause stamp");
}

#[test]
fn a_demo_mapper_that_drops_gameplay_keeps_the_script_and_owes_no_rest() {
    #[derive(Default)]
    struct Menu {
        keys: Keys,
        shortcuts: Vec<Key>,
    }
    impl aion_session::Mapper for Menu {
        type Command = Cmd;
        type Change = Key;
        fn map(
            &mut self,
            change: Key,
            out: &mut aion_session::Commands<'_, Cmd>,
        ) -> aion_session::Flow {
            self.shortcuts.push(change);
            self.keys.map(change, out)
        }
        fn clear(&mut self) {
            self.keys.clear();
            self.shortcuts.clear();
        }
    }
    let mut s = demo::<Lamp<8>, _>(
        Menu::default(),
        vec![(1, vec![Cmd::Steer(1)]), (3, vec![Cmd::Steer(0)])],
    );
    s.push(0, 10, 10, Key::Down(0)).unwrap();
    s.advance(TICK_US + 1).unwrap();
    assert_eq!(s.mapper().shortcuts, [Key::Down(0)]);
    s.mapper_mut().unwrap().shortcuts.clear();
    s.lost(s.gate().epoch(), TICK_US + 2).unwrap();
    assert!(s.pending().is_empty());
    let e = s.gate().epoch();
    assert!(s.frame_ready(e, 1) && s.resume(e, TICK_US + 3));
    s.advance(TICK_US + 3 + 2 * TICK_US + 1).unwrap();
    assert_eq!(
        s.batches(),
        &[(1, vec![Cmd::Steer(1)]), (3, vec![Cmd::Steer(0)])]
    );
}
