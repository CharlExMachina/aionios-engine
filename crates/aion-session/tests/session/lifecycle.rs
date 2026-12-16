use crate::common::*;
use aion_session::{Config, Pause, Progress, Refused, Session, Timed, Untimed};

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
    let mut s = live::<Lamp<8>, 16>(World::default(), 0);
    *s.hooks_mut() = script(vec![(1, vec![Cmd::Steer(1), Cmd::Press])]);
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
fn a_demo_mapper_that_drops_gameplay_keeps_the_script_and_owes_no_rest() {
    #[derive(Default)]
    struct Demo {
        keys: Keys,
        shortcuts: Vec<Key>,
    }
    impl aion_session::Mapper for Demo {
        type Command = Cmd;
        type Change = Key;
        fn map(&mut self, change: Key, _: &mut aion_session::Commands<'_, Cmd>) {
            let mut dropped = Vec::new();
            self.keys
                .map(change, &mut aion_session::Commands::new(&mut dropped));
            self.shortcuts.push(change);
        }
        fn clear(&mut self) {
            self.keys.clear();
            self.shortcuts.clear();
        }
    }
    let mut s: Session<Lamp<8>, Timed<Demo, 16, 4>, Stage> = Session::new(
        World::default(),
        0,
        Config::of::<Lamp<8>>(),
        Timed::new(Demo::default()),
        script(vec![(1, vec![Cmd::Steer(1)]), (3, vec![Cmd::Steer(0)])]),
    )
    .unwrap();
    s.push(0, 10, 10, Key::Down(0)).unwrap();
    s.advance(TICK_US + 1).unwrap();
    assert_eq!(s.mapper().shortcuts, [Key::Down(0)]);
    s.mapper_mut().shortcuts.clear();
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
