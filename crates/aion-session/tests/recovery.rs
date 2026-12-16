//! Input epochs, pauses, stalls, focus loss and the device-loss gate.
mod common;
use aion_recovery::{Path, Phase};
use aion_session::{Config, Controls, Direct, Pause, Refused, Session};
use common::*;

#[test]
fn a_loss_freezes_rests_and_resumes_only_in_order_without_time_debt() {
    let mut s = session::<4096>(0);
    s.submit(Cmd::Press).unwrap();
    s.submit(Cmd::Steer(1)).unwrap();
    s.step().unwrap();
    s.push(0, 100, 100, Key::Down(3)).unwrap();
    let (tick, digest) = (s.tick(), s.digest());
    let old = s.gate().epoch();

    let loss = s.lost(old, 1_000_000).unwrap();
    assert_eq!(loss.ticket.path, Path::Preferred);
    assert!(loss.ticket.reconcile_input);
    assert_eq!(loss.ticket.sealed_tick, tick);
    assert_eq!((loss.rested, loss.discarded), (2, 1));
    assert_eq!(s.pending(), &[Cmd::Cancel, Cmd::Steer(0)]);
    let epoch = loss.ticket.epoch;
    assert_ne!(epoch, old);

    assert_eq!(s.submit(Cmd::Press), Err(Refused::Suspended));
    assert_eq!(
        s.push(0, 1_000_100, 1_000_100, Key::Down(0)),
        Err(Refused::Suspended)
    );
    assert_eq!(s.advance(1_100_000), Err(Refused::Suspended));
    assert_eq!(s.step(), Err(Refused::Suspended));
    assert_eq!((s.tick(), s.digest()), (tick, digest));

    assert!(s.lost(old, 1_000_001).is_none(), "stale epoch");
    assert!(!s.resume(epoch, 2_000_000), "resume needs a frame first");
    assert!(!s.frame_ready(epoch, tick + 1), "wrong tick");
    assert!(!s.frame_ready(old, tick), "stale epoch");
    assert!(s.frame_ready(epoch, tick));
    assert!(!s.resume(old, 2_000_000), "stale epoch");
    assert!(s.resume(epoch, 10_000_000));
    assert!(!s.resume(epoch, 10_000_000), "resume happens once");

    // Nine seconds of recovery are not owed: the clock restarts at resume.
    assert_eq!(
        s.push(0, 9_000_000, 10_000_000, Key::Down(0)),
        Err(Refused::OldEpoch)
    );
    assert_eq!(s.advance(10_000_000 + 2 * TICK_US + 1), Ok(2));
    let w = s.state();
    assert!(!w.held && w.axis == 0);
    assert_eq!(w.cancels, 1);
    assert_eq!(s.tick(), tick + 2);
}

#[test]
fn repeated_losses_reduce_then_end_in_inspect_only() {
    let mut s = session::<4096>(0);
    let first = s.lost(s.gate().epoch(), 0).unwrap();
    assert_eq!(first.rested, 0, "nothing entered the simulation");
    let during = s.lost(first.ticket.epoch, 1_000).unwrap();
    assert!(!during.ticket.reconcile_input);
    assert_eq!(during.ticket.path, Path::Reduced);
    assert!(s.frame_ready(during.ticket.epoch, 0));
    assert!(s.resume(during.ticket.epoch, 2_000));
    s.submit(Cmd::Press).unwrap();
    let third = s.lost(s.gate().epoch(), 3_000).unwrap();
    assert_eq!(third.ticket.path, Path::InspectOnly);
    assert_eq!(third.rested, 1);
    assert_eq!(s.gate().phase(), Phase::InspectOnly);
    assert!(s.lost(s.gate().epoch(), 4_000).is_none());
    assert_eq!(s.submit(Cmd::Mark(1)), Err(Refused::Suspended));
    assert!(
        s.recording().is_ok(),
        "the committed record stays exportable"
    );

    let mut t = session::<4096>(0);
    let loss = t.lost(t.gate().epoch(), 0).unwrap();
    assert!(t.exhausted(loss.ticket.epoch));
    assert_eq!(t.gate().phase(), Phase::InspectOnly);
}

#[test]
fn a_pause_rests_device_holds_and_restarts_the_epoch_without_debt() {
    let mut s = session::<4096>(0);
    s.push(0, 10, 10, Key::Down(0)).unwrap();
    s.push(1, 20, 20, Key::Down(1)).unwrap();
    assert_eq!(s.advance(TICK_US + 1), Ok(1));
    assert!(s.state().held && s.state().axis == -1);
    s.push(0, TICK_US + 5, TICK_US + 5, Key::Up(0)).unwrap();

    s.pause(Pause::Player, TICK_US + 10).unwrap();
    assert_eq!(s.queued(), 0);
    assert_eq!(s.counters().discarded, 1);
    assert_eq!(s.pending(), &[Cmd::Cancel, Cmd::Steer(0)]);
    s.pause(Pause::Focus, TICK_US + 11).unwrap();
    assert_eq!(s.paused(), Some(Pause::Focus));
    assert_eq!(s.pending().len(), 2, "pausing again rests nothing");

    assert!(s.unpause(5_000_000));
    assert!(!s.unpause(5_000_001));
    assert_eq!(s.input_epoch_us(), 5_000_000);
    // Releases of keys pressed before the pause find a cleared mapper.
    s.push(1, 5_000_010, 5_000_010, Key::Up(1)).unwrap();
    assert_eq!(s.advance(5_000_000 + TICK_US + 1), Ok(1));
    let w = s.state();
    assert!(!w.held && w.axis == 0);
    assert_eq!((w.releases, w.cancels), (0, 1));

    // With no device command since that rest, a pause appends nothing.
    s.pause(Pause::Player, 5_100_000).unwrap();
    assert!(s.pending().is_empty());
}

#[test]
fn a_stall_pauses_instead_of_catching_up() {
    let mut s = session::<4096>(0);
    assert_eq!(s.advance(100_000), Ok(12));
    assert_eq!(s.advance(400_000), Err(Refused::Paused(Pause::Stall)));
    assert_eq!(s.tick(), 12);
    assert_eq!(s.counters().stalls, 1);
    assert!(s.unpause(400_000));
    assert_eq!(s.advance(400_000 + TICK_US + 1), Ok(1));
}

#[test]
fn focus_loss_commits_through_the_lost_instant_and_rests_in_that_tick() {
    let mut s = session::<4096>(0);
    s.push(1, 1_000, 1_000, Key::Down(1)).unwrap();
    s.push(1, 9_000, 9_000, Key::Up(1)).unwrap();
    assert_eq!(s.interrupt(5_000, 20_000), Ok(1));
    assert_eq!(s.tick(), 1);
    assert_eq!(s.paused(), Some(Pause::Focus));
    assert_eq!(s.tape().unwrap().at(1), &[Cmd::Steer(-1), Cmd::Steer(0)]);
    assert_eq!(s.state().x, 0, "the rest lands in the same tick");
    assert_eq!(
        s.counters().discarded,
        1,
        "the later release left with the epoch"
    );
    assert_eq!(
        s.interrupt(30_000, 30_000),
        Err(Refused::Paused(Pause::Focus))
    );

    let mut late = session::<4096>(0);
    assert_eq!(late.interrupt(10, 500_000), Ok(0));
    assert_eq!(late.paused(), Some(Pause::Focus));
    assert_eq!(late.tick(), 0);
}

#[test]
fn the_clock_starts_at_the_first_frame_and_samples_are_conditioned() {
    let mut s = session::<4096>(0);
    s.push(0, 50, 50, Key::Down(0)).unwrap();
    assert!(s.start_clock(1_000_000));
    assert_eq!(s.advance(1_000_000 + TICK_US + 1), Ok(1));
    assert!(
        s.state().held,
        "an edge queued before the first frame joins tick 1"
    );
    assert!(!s.start_clock(2_000_000));

    // Future stamps clamp to now; a backward stamp clamps to its source.
    s.push(1, 1_020_000, 1_010_000, Key::Down(1)).unwrap();
    s.push(1, 1_005_000, 1_011_000, Key::Up(1)).unwrap();
    assert_eq!(s.counters().clamps, 2);
    // Stamps inside the committed tick join the next one and are counted
    // (the backward stamp above was one).
    s.push(2, 1_000_100, 1_011_000, Key::Down(2)).unwrap();
    assert_eq!(s.counters().late, 2);
    assert_eq!(
        s.push(4, 1_011_000, 1_011_000, Key::Up(2)),
        Err(Refused::InvalidSource)
    );
    assert_eq!(s.counters().invalid, 1);
    assert_eq!(s.advance(1_000_000 + 2 * TICK_US + 1), Ok(1));
    assert_eq!(
        s.tape().unwrap().at(2),
        &[Cmd::Steer(1), Cmd::Steer(-1), Cmd::Steer(1)]
    );
}

/// A state whose serialization fails once its count reaches 3.
#[derive(Clone, Default)]
struct Brittle(u32);
impl serde::Serialize for Brittle {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.0 >= 3 {
            return Err(serde::ser::Error::custom("not canonical"));
        }
        s.serialize_u32(self.0)
    }
}
struct Fragile;
impl aion_core::Game for Fragile {
    const TICK_HZ: u32 = 60;
    const RULES: &'static str = "fragile/1";
    type State = Brittle;
    type Command = u32;
    type Event = ();
    fn step(state: &mut Brittle, commands: &[u32], _: &mut Vec<()>) {
        state.0 += commands.iter().sum::<u32>();
    }
}
impl Controls for Fragile {
    const PENDING: usize = 4;
    type Mapper = Direct;
    fn rest(_: &Brittle, _: &mut Vec<u32>) {}
}

#[test]
fn a_digest_fault_is_a_value_and_stops_the_session() {
    let mut s: Session<Fragile> = Session::new(Brittle(0), 0, Config::of::<Fragile>()).unwrap();
    s.submit(1).unwrap();
    s.step().unwrap();
    s.submit(5).unwrap();
    let fault = s.step().unwrap_err();
    assert!(matches!(fault, Refused::Fault(_)));
    assert!(s.fault().is_some());
    assert_eq!(s.submit(1), Err(fault.clone()));
    assert_eq!(s.advance(1_000), Err(fault.clone()));
    assert_eq!(s.pause(Pause::Player, 0), Err(fault));
    assert!(s.lost(s.gate().epoch(), 0).is_none());
    assert!(Session::<Fragile>::new(Brittle(3), 0, Config::of::<Fragile>()).is_err());
}
