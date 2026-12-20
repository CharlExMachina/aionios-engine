use crate::common::*;
use aion_recovery::{Path, Phase};
use aion_session::{Config, Controls, Hooks, Pause, Played, Refused, Script, Session, Untimed};

#[test]
fn a_loss_freezes_rests_and_resumes_only_in_order_without_time_debt() {
    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    s.push(0, 10, 10, Key::Down(0)).unwrap();
    s.push(1, 20, 20, Key::Down(1)).unwrap();
    s.advance(TICK_US + 1).unwrap();
    s.push(0, TICK_US + 50, TICK_US + 50, Key::Down(3)).unwrap();
    let (tick, digest) = (s.tick(), s.digest());
    let old = s.gate().epoch();

    let loss = s.lost(old, 1_000_000).unwrap();
    assert_eq!(loss.ticket.path, Path::Preferred);
    assert!(loss.ticket.reconcile_input);
    assert_eq!(loss.ticket.sealed_tick, tick);
    assert_eq!(loss.rested, 2);
    assert_eq!(
        loss.progress.ticks, 0,
        "past the stall limit nothing is sealed"
    );
    assert_eq!(s.pending(), &[Cmd::Cancel, Cmd::Steer(0)]);
    assert_eq!(s.counters().discarded, 1);
    let epoch = loss.ticket.epoch;

    assert_eq!(
        s.push(0, 1_000_100, 1_000_100, Key::Down(0)),
        Err(Refused::Suspended)
    );
    assert_eq!(s.advance(1_100_000), Err(Refused::Suspended));
    assert_eq!(s.step(), Err(Refused::Suspended));
    assert_eq!((s.tick(), s.digest()), (tick, digest));

    assert_eq!(s.lost(old, 1_000_001), Err(Refused::OldEpoch));
    assert!(!s.resume(epoch, 2_000_000));
    assert!(!s.frame_ready(epoch, tick + 1));
    assert!(!s.frame_ready(old, tick));
    assert!(s.frame_ready(epoch, tick));
    assert!(!s.resume(old, 2_000_000));
    assert!(s.resume(epoch, 10_000_000));
    assert!(!s.resume(epoch, 10_000_000));

    assert_eq!(
        s.push(0, 9_000_000, 10_000_000, Key::Down(0)),
        Err(Refused::OldEpoch)
    );
    assert_eq!(s.advance(10_000_000 + 2 * TICK_US + 1).unwrap().ticks, 2);
    let w = s.state();
    assert!(!w.held && w.axis == 0);
    assert_eq!(w.cancels, 1);
}

#[test]
fn a_loss_seals_the_ticks_completed_before_it() {
    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    s.push(1, 10, 10, Key::Down(1)).unwrap();
    s.push(1, TICK_US + 10, TICK_US + 10, Key::Up(1)).unwrap();
    let loss = s.lost(s.gate().epoch(), TICK_US + 20).unwrap();
    assert_eq!(loss.progress.ticks, 1);
    assert_eq!(loss.ticket.sealed_tick, 1);
    assert_eq!(loss.rested, 1);
    assert_eq!(s.pending(), &[Cmd::Steer(0)]);
    assert_eq!(s.counters().discarded, 1);
}

#[test]
fn repeated_losses_reduce_then_end_in_inspect_only() {
    let mut s = edit::<Lamp<4096>>(0);
    let first = s.lost(s.gate().epoch(), 0).unwrap();
    assert_eq!(first.rested, 0);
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
    assert_eq!(s.lost(s.gate().epoch(), 4_000), Err(Refused::Suspended));
    assert_eq!(s.submit(Cmd::Mark(1)), Err(Refused::Suspended));
    assert!(s.recording().is_ok());

    let mut t = edit::<Lamp<4096>>(0);
    let loss = t.lost(t.gate().epoch(), 0).unwrap();
    assert!(t.exhausted(loss.ticket.epoch));
    assert_eq!(t.gate().phase(), Phase::InspectOnly);
    assert!(!t.resume(loss.ticket.epoch, 0));
}

#[derive(Clone, Default, PartialEq, Debug)]
struct Brittle(u32);
impl serde::Serialize for Brittle {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.0 >= 3 {
            return Err(serde::ser::Error::custom("not canonical"));
        }
        s.serialize_u32(self.0)
    }
}
#[derive(serde::Serialize, Default)]
struct Fragile;
impl aion_core::Game for Fragile {
    const TICK_HZ: u32 = 60;
    const RULES: &'static str = "fragile/1";
    type State = Brittle;
    type Command = u32;
    type Event = u32;
    fn step(&self, state: &mut Brittle, commands: &[u32], events: &mut Vec<u32>) {
        state.0 += commands.iter().sum::<u32>();
        events.push(state.0);
    }
}
impl Controls for Fragile {
    const PENDING: usize = 4;
    fn rest(_: &Brittle, _: &[u32], _: &mut Vec<u32>) {}
}

struct Feed(Vec<(u64, u32)>);
impl Script<u32> for Feed {
    fn commands(&self, tick: u64, out: &mut Vec<u32>) {
        out.extend(self.0.iter().filter(|(t, _)| *t == tick).map(|(_, c)| *c));
    }
}

#[derive(Default)]
struct Seen(Vec<u64>);
impl Hooks<Fragile> for Seen {
    fn committed(&mut self, tick: u64, _: &Brittle, _: &[u32], _: bool) {
        self.0.push(tick);
    }
}

fn fragile(at: Vec<(u64, u32)>) -> Session<Fragile, Played<Feed>, Seen> {
    Session::new(
        scene(),
        Brittle(0),
        0,
        Config::of::<Fragile>(),
        Played(Feed(at)),
        Seen::default(),
    )
    .unwrap()
}

fn edits() -> Session<Fragile, Untimed, Seen> {
    Session::new(
        scene(),
        Brittle(0),
        0,
        Config::of::<Fragile>(),
        Untimed,
        Seen::default(),
    )
    .unwrap()
}

#[test]
fn a_fault_publishes_nothing_and_stops_every_transition() {
    let mut s = fragile(vec![(1, 1), (3, 5)]);
    s.pause(Pause::Player, 0).unwrap();
    s.step().unwrap();
    assert!(s.unpause(0));
    let fault = s.advance(4 * 16_667).unwrap_err();
    assert!(matches!(fault, Refused::Fault(_)));
    assert_eq!((s.tick(), s.state()), (2, &Brittle(1)));
    assert_eq!(s.hooks().0, [1, 2]);
    assert!(
        s.pending().is_empty(),
        "the faulted tick's script is not pending"
    );
    assert_eq!(s.batches(), &[(1, vec![1])]);
    let digest = s.digest();
    let recording = s.recording().unwrap();
    assert_eq!(recording.final_digest(), digest);
    assert_eq!(recording.tape().ticks(), 2);
    assert_eq!(s.shown(), (&Brittle(1), &[][..]));

    assert_eq!(s.step(), Err(fault.clone()));
    assert_eq!(s.advance(1_000_000), Err(fault.clone()));
    assert_eq!(s.pause(Pause::Player, 0), Err(fault.clone()));
    assert_eq!(
        s.set_rate(core::num::NonZeroU32::MIN, 0),
        Err(fault.clone())
    );
    assert!(s.hooks_mut().is_err());
    assert!(!s.unpause(0));
    assert_eq!(s.lost(s.gate().epoch(), 0), Err(fault));
    assert!(!s.exhausted(s.gate().epoch()));
    assert_eq!((s.tick(), s.digest()), (2, digest));
    assert_eq!(s.hooks().0, [1, 2]);
    assert!(
        Session::new(
            scene(),
            Brittle(3),
            0,
            Config::of::<Fragile>(),
            Untimed,
            Seen::default()
        )
        .is_err()
    );
}

#[test]
fn a_fault_keeps_the_events_of_the_last_good_commit() {
    let mut s = edits();
    s.submit(1).unwrap();
    s.step().unwrap();
    assert_eq!(s.events(), &[(1, 1)]);
    s.submit(4).unwrap();
    assert!(matches!(s.step(), Err(Refused::Fault(_))));
    assert_eq!(
        s.events(),
        &[(1, 1)],
        "an immediate fault keeps the last output"
    );
    assert_eq!(s.submit(1), Err(s.step().unwrap_err()));

    let mut t = fragile(vec![(2, 1), (4, 5)]);
    assert_eq!(t.advance(16_667).unwrap().ticks, 1);
    assert_eq!(t.events(), &[(1, 0)]);
    assert!(matches!(t.advance(4 * 16_667), Err(Refused::Fault(_))));
    assert_eq!(
        t.events(),
        &[(2, 1), (3, 1)],
        "a later fault keeps the prefix"
    );
    assert_eq!(t.hooks().0, [1, 2, 3]);
}

#[test]
fn a_fault_while_paused_leaves_the_pause_unchangeable() {
    let mut s = edits();
    s.pause(Pause::Player, 0).unwrap();
    s.submit(4).unwrap();
    assert!(matches!(s.step(), Err(Refused::Fault(_))));
    assert_eq!(s.pending(), &[4]);
    assert_eq!(s.paused(), None);
    assert!(!s.unpause(0));
    assert_eq!(s.tick(), 0);
}

#[test]
fn a_fault_during_a_loss_seal_leaves_the_gate_live() {
    let mut s = fragile(vec![(1, 4)]);
    let epoch = s.gate().epoch();
    assert!(matches!(s.lost(epoch, 16_667), Err(Refused::Fault(_))));
    assert_eq!(s.gate().phase(), Phase::Live);
    assert_eq!(s.gate().epoch(), epoch);
    assert_eq!(s.tick(), 0);
}
