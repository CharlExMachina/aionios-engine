use crate::common::*;
use aion_core::Game;
use aion_recovery::Phase;
use aion_session::{Commands, Config, Counters, Flow, Mapper, Pause, Refused, Session, Timed};

#[test]
fn a_full_tick_refuses_the_input_and_rests_every_held_control_once() {
    let mut s = edit::<Lamp<8>>(0);
    s.submit(Cmd::Press).unwrap();
    s.submit(Cmd::Steer(1)).unwrap();
    for n in 0..6 {
        s.submit(Cmd::Mark(n)).unwrap();
    }
    let accepted = s.pending().to_vec();
    assert_eq!(s.submit(Cmd::Mark(99)), Err(Refused::Full { discarded: 0 }));
    assert_eq!(&s.pending()[..8], &accepted[..]);
    assert_eq!(&s.pending()[8..], &[Cmd::Cancel, Cmd::Steer(0)]);
    let (shown, _) = s.shown();
    assert!(!shown.held && shown.axis == 0);

    assert_eq!(s.submit(Cmd::Release), Err(Refused::Full { discarded: 0 }));
    assert_eq!(s.submit(Cmd::Steer(0)), Err(Refused::Full { discarded: 0 }));
    assert_eq!(s.submit(Cmd::Press), Err(Refused::Full { discarded: 0 }));
    assert_eq!(s.pending().len(), 10);
    assert_eq!(
        (
            s.counters().overflows,
            s.counters().rests,
            s.counters().peak_pending
        ),
        (4, 1, 10)
    );

    s.step().unwrap();
    let w = s.state();
    assert!(!w.held && w.axis == 0);
    assert_eq!((w.presses, w.releases, w.cancels, w.marks), (1, 0, 1, 15));
    s.submit(Cmd::Press).unwrap();
    s.step().unwrap();
    assert!(s.state().held);
}

#[test]
fn a_refused_press_is_refused_whole_and_overwrites_nothing() {
    let mut s = edit::<Lamp<8>>(0);
    for n in 0..8 {
        s.submit(Cmd::Mark(n)).unwrap();
    }
    assert_eq!(s.submit(Cmd::Press), Err(Refused::Full { discarded: 0 }));
    let marks: Vec<_> = (0..8).map(Cmd::Mark).collect();
    assert_eq!(s.pending(), &marks[..]);
    assert_eq!(s.counters().rests, 0);
    s.step().unwrap();
    assert_eq!(s.state().presses, 0);
}

#[test]
fn a_full_timed_queue_ends_the_epoch_and_cancels_the_committed_hold() {
    let mut s = live::<Lamp<8>, 16>(World::default(), 0);
    s.push(0, 100, 100, Key::Down(0)).unwrap();
    assert_eq!(s.advance(TICK_US + 1).unwrap().ticks, 1);
    assert!(s.state().held);

    let base = TICK_US + 10;
    s.push(0, base, base, Key::Up(0)).unwrap();
    for i in 1..16u64 {
        let key = if i % 2 == 1 { Key::Down(1) } else { Key::Up(1) };
        s.push(1, base + i, base + i, key).unwrap();
    }
    let overflow = base + 20;
    assert_eq!(
        s.push(2, overflow, overflow, Key::Down(2)),
        Err(Refused::Full { discarded: 16 })
    );
    assert_eq!(s.input_epoch_us(), overflow);
    assert_eq!(s.pending(), &[Cmd::Cancel]);
    assert_eq!(s.counters().discarded, 16);

    assert_eq!(
        s.push(0, overflow - 1, overflow, Key::Up(0)),
        Err(Refused::OldEpoch)
    );
    s.push(0, overflow + 1, overflow + 1, Key::Up(0)).unwrap();
    assert_eq!(s.advance(2 * TICK_US + 1).unwrap().ticks, 1);
    let w = s.state();
    assert!(!w.held);
    assert_eq!((w.presses, w.releases, w.cancels), (1, 0, 1));
}

#[test]
fn a_mapping_overflow_isolates_its_tick_and_reports_the_dropped_samples() {
    let mut s = live::<Lamp<8>, 16>(World::default(), 0);
    s.push(0, 10, 10, Key::Down(0)).unwrap();
    for i in 0..11u64 {
        let key = if i % 2 == 0 { Key::Down(1) } else { Key::Up(1) };
        s.push(1, 20 + i, 20 + i, key).unwrap();
    }
    s.push(2, TICK_US + 5, TICK_US + 5, Key::Down(2)).unwrap();
    let progress = s.advance(TICK_US + 6).unwrap();
    assert_eq!((progress.ticks, progress.dropped), (1, 4));
    assert_eq!(s.counters().overflows, 1);
    assert_eq!(s.input_epoch_us(), TICK_US + 1);
    let tick = &s.batches()[0].1;
    assert_eq!(tick.len(), 10);
    assert_eq!(&tick[8..], &[Cmd::Cancel, Cmd::Steer(0)]);
    assert_eq!(
        s.push(0, TICK_US, TICK_US + 7, Key::Up(0)),
        Err(Refused::OldEpoch)
    );
    s.advance(2 * TICK_US + 1).unwrap();
    assert_eq!(s.batches()[1], (2, vec![Cmd::Steer(1)]));
}

#[test]
fn scripted_commands_are_sealed_and_never_capped() {
    let mut s = replay::<Lamp<8>>(vec![(1, (0..20).map(Cmd::Mark).collect())]);
    s.step().unwrap();
    assert_eq!(s.state().marks, 190);
    assert_eq!(s.counters().overflows, 0);
}

#[test]
fn no_op_samples_do_not_rearm_the_rest_or_break_the_bound() {
    let mut s = live::<Plain<1>, 16>(World::default(), 0);
    s.push(0, 10, 10, Key::Down(0)).unwrap();
    s.advance(TICK_US + 1).unwrap();
    s.pause(Pause::Player, TICK_US + 2).unwrap();
    assert_eq!(s.pending(), &[Cmd::Clear]);
    assert!(s.unpause(TICK_US + 3));
    s.push(0, TICK_US + 4, TICK_US + 4, Key::Up(3)).unwrap();
    s.push(0, TICK_US + 5, TICK_US + 5, Key::Down(0)).unwrap();
    let progress = s.advance(2 * TICK_US + 4).unwrap();
    assert_eq!((progress.ticks, progress.dropped), (1, 1));
    assert_eq!(s.batches()[1], (2, vec![Cmd::Clear]));
    assert_eq!(s.counters().rests, 1);
    assert!(s.counters().peak_pending <= 2);
    s.pause(Pause::Player, 2 * TICK_US + 5).unwrap();
    assert!(s.pending().is_empty(), "nothing mapped since the last rest");
}

#[derive(Default)]
struct Glide;
impl Mapper for Glide {
    type Command = Cmd;
    type Change = Cmd;
    fn map(&mut self, change: Cmd, out: &mut Commands<'_, Cmd>) -> Flow {
        match (change, out.last_mut()) {
            (Cmd::Steer(a), Some(Cmd::Steer(b))) => *b = a,
            (Cmd::Mark(n), Some(Cmd::Mark(m))) => {
                *m += n;
                out.push(Cmd::Mark(0));
            }
            (change, _) => out.push(change),
        }
        Flow::Continue
    }
    fn clear(&mut self) {}
}

fn glide<const P: usize>() -> Session<Lamp<P>, Timed<Glide, 16, 1>, Stage> {
    Session::new(
        scene(),
        World::default(),
        0,
        Config::of::<Lamp<P>>(),
        Timed::new(Glide),
        Stage::default(),
    )
    .unwrap()
}

#[test]
fn a_coalescing_mapper_cannot_amend_the_rest() {
    let mut s = glide::<1>();
    s.push(0, 10, 10, Cmd::Steer(1)).unwrap();
    s.advance(TICK_US + 1).unwrap();
    s.pause(Pause::Player, TICK_US + 2).unwrap();
    assert_eq!(s.pending(), &[Cmd::Steer(0)]);
    assert!(s.unpause(TICK_US + 3));
    s.push(0, TICK_US + 4, TICK_US + 4, Cmd::Steer(1)).unwrap();
    let progress = s.advance(2 * TICK_US + 4).unwrap();
    assert_eq!(
        progress.dropped, 1,
        "an append past the cap, not an amendment"
    );
    assert_eq!(s.batches()[1], (2, vec![Cmd::Steer(0)]));
    assert_eq!(s.state().axis, 0);
}

#[test]
fn coalescing_mappers_see_the_tick_and_are_undone_whole() {
    let mut s = glide::<2>();
    for (i, c) in [Cmd::Press, Cmd::Steer(1), Cmd::Steer(-1), Cmd::Steer(1)]
        .into_iter()
        .enumerate()
    {
        s.push(0, 10 + i as u64, 20, c).unwrap();
    }
    s.push(0, 20, 20, Cmd::Mark(3)).unwrap();
    s.advance(TICK_US + 1).unwrap();
    assert_eq!(
        s.batches()[0].1,
        [Cmd::Press, Cmd::Steer(1), Cmd::Cancel, Cmd::Steer(0)]
    );

    s.push(0, 2 * TICK_US - 9, 2 * TICK_US - 9, Cmd::Mark(1))
        .unwrap();
    s.push(0, 2 * TICK_US - 8, 2 * TICK_US - 8, Cmd::Mark(2))
        .unwrap();
    s.advance(2 * TICK_US + 1).unwrap();
    assert_eq!(s.batches()[1].1, [Cmd::Mark(3), Cmd::Mark(0)]);

    s.push(0, 3 * TICK_US - 9, 3 * TICK_US - 9, Cmd::Mark(1))
        .unwrap();
    s.push(0, 3 * TICK_US - 8, 3 * TICK_US - 8, Cmd::Mark(1))
        .unwrap();
    s.push(0, 3 * TICK_US - 7, 3 * TICK_US - 7, Cmd::Mark(5))
        .unwrap();
    s.advance(3 * TICK_US + 1).unwrap();
    assert_eq!(
        s.batches()[2].1,
        [Cmd::Mark(2), Cmd::Mark(0)],
        "the refused amend-then-append leaves the amended command as it was"
    );
}

#[test]
fn a_mapper_fed_outside_the_session_reaches_no_tick() {
    let mut s = live::<Lamp<8>, 16>(World::default(), 0);
    s.pause(Pause::Player, 0).unwrap();
    let mut ignored = Vec::new();
    s.mapper_mut()
        .unwrap()
        .map(Key::Down(0), &mut Commands::new(&mut ignored));
    assert_eq!(ignored, [Cmd::Press]);
    assert!(s.unpause(10));
    s.push(0, 20, 20, Key::Up(0)).unwrap();
    s.advance(TICK_US + 11).unwrap();
    assert!(s.batches().is_empty(), "the unpause cleared the mapper");
}

struct Device {
    down: [bool; 4],
    stamp: [u64; 4],
}

impl Device {
    fn toggle<const R: bool>(&mut self, s: &mut Live<Lamp<8, R>>, at: u64, now: u64, k: usize) {
        self.down[k] = !self.down[k];
        let at = at.max(self.stamp[k]);
        self.stamp[k] = at;
        let change = if self.down[k] {
            Key::Down(k as u8)
        } else {
            Key::Up(k as u8)
        };
        let _ = s.push(k, at, now, change);
    }
}

struct Run {
    finished: bool,
    counters: Counters,
}

fn bounded(pending: usize, batches: &[(u64, Vec<Cmd>)]) -> Result<(), String> {
    match batches.iter().map(|(_, b)| b.len()).max() {
        Some(n) if n > 8 + 2 => Err(format!("a tick committed {n} commands")),
        _ if pending > 8 + 2 => Err(format!("{pending} pending")),
        _ => Ok(()),
    }
}

fn timed<const R: bool>(seed: u64) -> Result<Run, String> {
    let mut s = live::<Lamp<8, R>, 16>(World::default(), 0);
    let mut rng = Rng(seed);
    let mut now = 0u64;
    let mut dev = Device {
        down: [false; 4],
        stamp: [0; 4],
    };
    for _ in 0..400 {
        match rng.below(12) {
            0..=4 => {
                let k = rng.below(4) as usize;
                let at = now.saturating_sub(rng.below(3 * TICK_US));
                dev.toggle(&mut s, at, now, k);
            }
            5 => {
                for _ in 0..20 {
                    let k = 1 + rng.below(2) as usize;
                    dev.toggle(&mut s, now, now, k);
                }
            }
            6..=7 => {
                now += rng.below(40_000);
                let _ = s.advance(now);
            }
            8 => {
                if s.paused().is_some() {
                    s.unpause(now);
                } else {
                    s.pause(Pause::Player, now).unwrap();
                }
            }
            9 => {
                now += rng.below(2 * TICK_US);
                let _ = s.interrupt(now.saturating_sub(rng.below(TICK_US)), now);
            }
            10 => {
                let e = s.gate().epoch();
                match s.gate().phase() {
                    Phase::Live => {
                        if rng.below(8) != 0 {
                            now += 31_000_000;
                        }
                        s.lost(e, now).unwrap();
                    }
                    Phase::WaitingForFrame => assert!(s.frame_ready(e, s.tick())),
                    Phase::WaitingForResume => assert!(s.resume(e, now)),
                    Phase::InspectOnly => {}
                }
            }
            _ => {
                let _ = s.step();
            }
        }
        bounded(s.pending().len(), s.batches())?;
    }
    let e = s.gate().epoch();
    if s.gate().phase() == Phase::WaitingForFrame {
        assert!(s.frame_ready(e, s.tick()));
    }
    if s.gate().phase() == Phase::WaitingForResume {
        assert!(s.resume(e, now));
    }
    if s.gate().phase() == Phase::InspectOnly {
        let mut w = s.state().clone();
        Lamp::<8>.step(&mut w, s.pending(), &mut Vec::new());
        if w.held || w.axis != 0 {
            return Err(format!("the final loss left {w:?}"));
        }
        return Ok(Run {
            finished: false,
            counters: *s.counters(),
        });
    }
    s.unpause(now);
    for k in 0..4 {
        if dev.down[k] {
            dev.toggle(&mut s, now, now, k);
        }
    }
    for _ in 0..3 {
        s.step().unwrap();
    }
    bounded(s.pending().len(), s.batches())?;
    let w = s.state();
    if w.held || w.axis != 0 {
        return Err(format!("stuck {w:?}"));
    }
    Ok(Run {
        finished: true,
        counters: *s.counters(),
    })
}

fn untimed<const R: bool>(seed: u64) -> Result<Run, String> {
    let mut s = edit::<Lamp<8, R>>(0);
    let mut rng = Rng(seed);
    let mut now = 0u64;
    let (mut held, mut steer) = (false, false);
    for _ in 0..400 {
        match rng.below(10) {
            0..=2 => {
                held = !held;
                let _ = s.submit(if held { Cmd::Press } else { Cmd::Release });
            }
            3 => {
                steer = !steer;
                let _ = s.submit(Cmd::Steer(i8::from(steer)));
            }
            4 => {
                for n in 0..10 {
                    let _ = s.submit(Cmd::Mark(n));
                }
            }
            5 => {
                now += rng.below(40_000);
                let _ = s.advance(now);
            }
            6 => {
                if s.paused().is_some() {
                    s.unpause(now);
                } else {
                    s.pause(Pause::Player, now).unwrap();
                }
            }
            7 => {
                let e = s.gate().epoch();
                match s.gate().phase() {
                    Phase::Live => {
                        if rng.below(8) != 0 {
                            now += 31_000_000;
                        }
                        s.lost(e, now).unwrap();
                    }
                    Phase::WaitingForFrame => assert!(s.frame_ready(e, s.tick())),
                    Phase::WaitingForResume => assert!(s.resume(e, now)),
                    Phase::InspectOnly => {}
                }
            }
            _ => {
                let _ = s.step();
            }
        }
        bounded(s.pending().len(), s.batches())?;
    }
    let e = s.gate().epoch();
    if s.gate().phase() == Phase::WaitingForFrame {
        assert!(s.frame_ready(e, s.tick()));
    }
    if s.gate().phase() == Phase::WaitingForResume {
        assert!(s.resume(e, now));
    }
    if s.gate().phase() == Phase::InspectOnly {
        let mut w = s.state().clone();
        Lamp::<8>.step(&mut w, s.pending(), &mut Vec::new());
        if w.held || w.axis != 0 {
            return Err(format!("the final loss left {w:?}"));
        }
        return Ok(Run {
            finished: false,
            counters: *s.counters(),
        });
    }
    for (down, end) in [(held, Cmd::Release), (steer, Cmd::Steer(0))] {
        while down && s.submit(end).is_err() {
            s.step().unwrap();
        }
    }
    s.step().unwrap();
    bounded(s.pending().len(), s.batches())?;
    let w = s.state();
    if w.held || w.axis != 0 {
        return Err(format!("stuck {w:?}"));
    }
    Ok(Run {
        finished: true,
        counters: *s.counters(),
    })
}

fn tally(runs: impl Iterator<Item = Result<Run, String>>) -> (u32, u64, u64) {
    let (mut finished, mut overflows, mut rests) = (0, 0, 0);
    for (seed, run) in runs.enumerate() {
        let run = run.unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        finished += u32::from(run.finished);
        overflows += run.counters.overflows;
        rests += run.counters.rests;
    }
    (finished, overflows, rests)
}

#[test]
fn no_timed_interleaving_leaves_a_control_held_or_a_tick_unbounded() {
    let (finished, overflows, rests) = tally((0..300).map(timed::<true>));
    assert!(finished > 200, "{finished} runs reached the final release");
    assert!(
        overflows > 300 && rests > 500,
        "{overflows} overflows, {rests} rests"
    );
}

#[test]
fn no_untimed_interleaving_leaves_a_control_held_or_a_tick_unbounded() {
    let (finished, overflows, rests) = tally((0..300).map(untimed::<true>));
    assert!(finished > 200, "{finished} runs reached the final release");
    assert!(
        overflows > 300 && rests > 300,
        "{overflows} overflows, {rests} rests"
    );
}

#[test]
fn the_checks_catch_a_game_whose_rest_ends_nothing() {
    let timed = (0..300)
        .filter(|&seed| timed::<false>(seed).is_err())
        .count();
    let untimed = (0..300)
        .filter(|&seed| untimed::<false>(seed).is_err())
        .count();
    assert!(
        timed > 30 && untimed > 30,
        "{timed} and {untimed} stuck runs"
    );
}
