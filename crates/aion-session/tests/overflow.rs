//! The overflow rule at capacity, for untimed commands, the timed queue and
//! commands mapped at commit time, plus the never-stuck guarantee.
mod common;
use aion_recovery::Phase;
use aion_session::{Counters, Pause, Refused, Session};
use common::*;

#[test]
fn a_full_tick_refuses_the_input_and_rests_every_held_control_once() {
    let mut s = session::<8>(0);
    s.submit(Cmd::Press).unwrap();
    s.submit(Cmd::Steer(1)).unwrap();
    for n in 0..6 {
        s.submit(Cmd::Mark(n)).unwrap();
    }
    let accepted = s.pending().to_vec();
    assert_eq!(accepted.len(), 8);
    assert!(s.preview().0.held);

    assert_eq!(s.submit(Cmd::Mark(99)), Err(Refused::Full { discarded: 0 }));
    assert_eq!(&s.pending()[..8], &accepted[..], "nothing accepted is lost");
    assert_eq!(&s.pending()[8..], &[Cmd::Cancel, Cmd::Steer(0)]);
    let (preview, _) = s.preview();
    assert!(!preview.held && preview.axis == 0, "the preview is at rest");

    // The player's own release and stop now find nothing to end.
    assert_eq!(s.submit(Cmd::Release), Err(Refused::Full { discarded: 0 }));
    assert_eq!(s.submit(Cmd::Steer(0)), Err(Refused::Full { discarded: 0 }));
    assert_eq!(s.submit(Cmd::Press), Err(Refused::Full { discarded: 0 }));
    assert_eq!(
        s.pending().len(),
        10,
        "one rest batch per overflow, not per refusal"
    );
    assert_eq!(s.counters().overflows, 4);
    assert_eq!(s.counters().rests, 1);
    assert_eq!(s.counters().peak_pending, 10);

    s.step().unwrap();
    let w = s.state();
    assert!(!w.held && w.axis == 0);
    assert_eq!((w.presses, w.releases, w.cancels, w.marks), (1, 0, 1, 15));
    assert!(s.pending().is_empty());
    s.submit(Cmd::Press).unwrap();
    s.step().unwrap();
    assert!(s.state().held, "the next tick accepts input again");
}

#[test]
fn a_refused_press_is_refused_whole_and_overwrites_nothing() {
    let mut s = session::<8>(0);
    for n in 0..8 {
        s.submit(Cmd::Mark(n)).unwrap();
    }
    assert_eq!(s.submit(Cmd::Press), Err(Refused::Full { discarded: 0 }));
    let marks: Vec<_> = (0..8).map(Cmd::Mark).collect();
    assert_eq!(
        s.pending(),
        &marks[..],
        "nothing was held, so the rest is empty"
    );
    s.step().unwrap();
    assert!(!s.state().held);
    assert_eq!(s.state().presses, 0);
}

#[test]
fn a_full_timed_queue_ends_the_epoch_and_cancels_the_committed_hold() {
    let mut s = session::<8>(0);
    s.push(0, 100, 100, Key::Down(0)).unwrap();
    assert_eq!(s.advance(TICK_US + 1), Ok(1));
    assert!(s.state().held);

    // Sixteen queued samples fill the queue; the release is among them.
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
    assert_eq!(s.queued(), 0);
    assert_eq!(s.input_epoch_us(), overflow);
    assert_eq!(s.pending(), &[Cmd::Cancel], "the hold ends with a cancel");
    assert_eq!(s.counters().discarded, 16);

    // Callbacks from the old epoch are refused; the cleared mapper ignores
    // the release of a press it no longer knows.
    assert_eq!(
        s.push(0, overflow - 1, overflow, Key::Up(0)),
        Err(Refused::OldEpoch)
    );
    s.push(0, overflow + 1, overflow + 1, Key::Up(0)).unwrap();
    assert_eq!(s.advance(2 * TICK_US + 1), Ok(1));
    let w = s.state();
    assert!(!w.held);
    assert_eq!((w.presses, w.releases, w.cancels), (1, 0, 1));
    assert_eq!(s.counters().stale, 1);
}

#[test]
fn commands_mapped_at_commit_obey_the_same_rule() {
    let mut s = session::<8>(0);
    s.push(0, 10, 10, Key::Down(0)).unwrap();
    for i in 0..11u64 {
        let key = if i % 2 == 0 { Key::Down(1) } else { Key::Up(1) };
        s.push(1, 20 + i, 20 + i, key).unwrap();
    }
    // Press, -1, 0, -1, 0, -1, 0, -1 fit; the ninth command does not.
    assert_eq!(s.advance(TICK_US + 1), Ok(1));
    assert_eq!(s.counters().overflows, 1);
    assert_eq!(s.counters().discarded, 3);
    assert_eq!(s.counters().peak_pending, 10);
    let w = s.state();
    assert!(!w.held && w.axis == 0);
    assert_eq!((w.presses, w.cancels), (1, 1));
    let tape = s.tape().unwrap();
    let tick = tape.at(1);
    assert_eq!(tick.len(), 10);
    assert_eq!(&tick[8..], &[Cmd::Cancel, Cmd::Steer(0)]);
}

#[test]
fn scripted_commands_are_sealed_and_never_capped() {
    let mut s = session::<8>(0);
    let mut tape = aion_replay::Tape::new(1, vec![(1, (0..20).map(Cmd::Mark).collect())]).unwrap();
    s.step_with(&mut tape).unwrap();
    assert_eq!(s.state().marks, 190);
    assert_eq!(s.counters().overflows, 0);
}

/// Random interleavings of timed keys, untimed commands, floods, pauses,
/// losses and steps. Whatever overflows, once every device is released the
/// game holds nothing, and a tick never exceeds the cap by more than one
/// rest batch.
#[test]
fn no_interleaving_leaves_a_control_held() {
    let (mut finished, mut overflows, mut rests) = (0, 0, 0);
    for seed in 0..300 {
        let run = stress::<true>(seed).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        finished += u32::from(run.finished);
        overflows += run.counters.overflows;
        rests += run.counters.rests;
    }
    assert!(
        finished > 200,
        "most runs reach the final release: {finished}"
    );
    assert!(
        overflows > 1000 && rests > 1000,
        "{overflows} overflows, {rests} rests"
    );
}

/// Negative control: with rest commands that end nothing, the same
/// interleavings do leave controls held, so the check above can fail.
#[test]
fn the_check_catches_a_game_whose_rest_ends_nothing() {
    let stuck = (0..300)
        .filter(|&seed| stress::<false>(seed).is_err())
        .count();
    assert!(stuck > 30, "only {stuck} stuck runs");
}

/// Physical keys with per-source monotone stamps, as the input contract asks.
struct Device {
    down: [bool; 4],
    stamp: [u64; 4],
}
impl Device {
    fn toggle<const R: bool>(
        &mut self,
        s: &mut Session<Lamp<8, R>, 16, 4>,
        at: u64,
        now: u64,
        k: usize,
    ) {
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

fn stress<const R: bool>(seed: u64) -> Result<Run, String> {
    let mut s = session_with::<8, R>(0);
    let mut rng = Rng(seed);
    let mut now = 0u64;
    let mut dev = Device {
        down: [false; 4],
        stamp: [0; 4],
    };
    let mut held = false;
    let mut steer = false;
    for _ in 0..400 {
        match rng.below(13) {
            0..=3 => {
                let k = rng.below(4) as usize;
                let at = now.saturating_sub(rng.below(3 * TICK_US));
                dev.toggle(&mut s, at, now, k);
            }
            4..=5 => {
                held = !held;
                let _ = s.submit(if held { Cmd::Press } else { Cmd::Release });
            }
            6 => {
                steer = !steer;
                let _ = s.submit(Cmd::Steer(i8::from(steer)));
            }
            7 => {
                for n in 0..10 {
                    let _ = s.submit(Cmd::Mark(n));
                }
            }
            8 => {
                for _ in 0..20 {
                    let k = 1 + rng.below(2) as usize;
                    dev.toggle(&mut s, now, now, k);
                }
            }
            9 => {
                now += rng.below(40_000);
                let _ = s.advance(now);
            }
            10 => {
                if s.paused().is_some() {
                    s.unpause(now);
                } else {
                    s.pause(Pause::Player, now).unwrap();
                }
            }
            11 => {
                let e = s.gate().epoch();
                match s.gate().phase() {
                    Phase::Live => {
                        // Mostly spaced past the gate's 30 s budget window.
                        if rng.below(8) != 0 {
                            now += 31_000_000;
                        }
                        let loss = s.lost(e, now).unwrap();
                        assert_eq!(loss.ticket.epoch, s.gate().epoch());
                    }
                    Phase::WaitingForFrame => {
                        let tick = s.tick();
                        assert!(s.frame_ready(e, tick));
                    }
                    Phase::WaitingForResume => assert!(s.resume(e, now)),
                    Phase::InspectOnly => {}
                }
            }
            _ => {
                let _ = s.step();
            }
        }
        if s.pending().len() > 8 + 2 {
            return Err(format!("{} pending", s.pending().len()));
        }
    }
    let e = s.gate().epoch();
    if s.gate().phase() == Phase::WaitingForFrame {
        let tick = s.tick();
        assert!(s.frame_ready(e, tick));
    }
    if s.gate().phase() == Phase::WaitingForResume {
        assert!(s.resume(e, now));
    }
    if s.gate().phase() == Phase::InspectOnly {
        let (w, _) = s.preview();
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
    let _ = s.submit(Cmd::Release);
    let _ = s.submit(Cmd::Steer(0));
    for _ in 0..100_000 {
        if s.queued() == 0 && s.pending().is_empty() {
            break;
        }
        s.step().unwrap();
    }
    let w = s.state();
    if w.held || w.axis != 0 {
        return Err(format!("stuck {w:?}"));
    }
    Ok(Run {
        finished: true,
        counters: *s.counters(),
    })
}

/// A mapper that coalesces movement into the tick's last command, as the
/// input contract recommends. Coalescing never consumes capacity, and a
/// refused sample is undone whole, amendment included.
#[test]
fn coalescing_mappers_see_the_tick_and_are_undone_whole() {
    #[derive(Default)]
    struct Glide;
    impl aion_session::Mapper<Cmd> for Glide {
        type Change = Cmd;
        fn map(&mut self, change: Cmd, out: &mut Vec<Cmd>) {
            match (change, out.last_mut()) {
                (Cmd::Steer(a), Some(Cmd::Steer(b))) => *b = a,
                (Cmd::Mark(n), Some(Cmd::Mark(m))) => {
                    // Amends, then appends: refused at capacity.
                    *m += n;
                    out.push(Cmd::Mark(0));
                }
                _ => out.push(change),
            }
        }
        fn clear(&mut self) {}
    }
    struct Drift;
    impl aion_core::Game for Drift {
        const TICK_HZ: u32 = 120;
        const RULES: &'static str = "drift/1";
        type State = World;
        type Command = Cmd;
        type Event = Ev;
        fn step(w: &mut World, commands: &[Cmd], events: &mut Vec<Ev>) {
            Lamp::<2>::step(w, commands, events)
        }
    }
    impl aion_session::Controls for Drift {
        const PENDING: usize = 2;
        type Mapper = Glide;
        fn rest(w: &World, out: &mut Vec<Cmd>) {
            Lamp::<2>::rest(w, out)
        }
        fn preview(w: &mut World, c: &Cmd, events: &mut Vec<Ev>) {
            Lamp::<2>::preview(w, c, events)
        }
    }
    let mut s: Session<Drift, 16, 1> =
        Session::new(World::default(), 0, aion_session::Config::of::<Drift>()).unwrap();
    for (i, c) in [Cmd::Press, Cmd::Steer(1), Cmd::Steer(-1), Cmd::Steer(1)]
        .into_iter()
        .enumerate()
    {
        s.push(0, 10 + i as u64, 20, c).unwrap();
    }
    s.push(0, 20, 20, Cmd::Mark(3)).unwrap();
    assert_eq!(s.advance(TICK_US + 1), Ok(1));
    // Press and one coalesced Steer(1) fit in two; the mark did not, and the
    // overflow rested the hold and the steering.
    assert_eq!(
        s.tape().unwrap().at(1),
        &[Cmd::Press, Cmd::Steer(1), Cmd::Cancel, Cmd::Steer(0)]
    );
    assert_eq!(s.counters().overflows, 1);

    // An amend-then-append sample at capacity leaves the amended command as
    // it was.
    s.submit(Cmd::Mark(1)).unwrap();
    s.submit(Cmd::Mark(2)).unwrap();
    s.push(0, 2 * TICK_US, 2 * TICK_US, Cmd::Mark(5)).unwrap();
    assert_eq!(s.advance(2 * TICK_US + 1), Ok(1));
    assert_eq!(s.tape().unwrap().at(2), &[Cmd::Mark(1), Cmd::Mark(2)]);
    assert_eq!(s.state().marks, 3);
}
