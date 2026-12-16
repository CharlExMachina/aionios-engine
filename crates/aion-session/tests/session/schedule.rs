use crate::common::*;
use aion_replay::{Digest, Recording};
use aion_session::{Counters, Pause};
use std::collections::BTreeSet;

const END: u64 = 16_000_000;

#[derive(Clone, Copy, Debug)]
enum Event {
    Key(usize, Key),
    Focus,
    Pause,
    Unpause,
    Loss,
    Resume,
}

fn boundary(anchor: u64, t: u64) -> u64 {
    let k = (t - anchor) * u64::from(HZ) / 1_000_000;
    anchor + k * 1_000_000 / u64::from(HZ)
}

fn stream() -> Vec<(u64, Event)> {
    let mut rng = Rng(11);
    let mut out = Vec::new();
    let (mut t, mut anchor, mut losses) = (1_000u64, 0u64, 0);
    while t < END - 1_500_000 {
        let segment = t + 300_000 + rng.below(600_000);
        let mut at = [t; 4];
        for (source, stamp) in at.iter_mut().enumerate() {
            while *stamp < segment {
                let mut down = *stamp + 15_000 + rng.below(50_000);
                if rng.below(4) == 0 {
                    down = boundary(anchor, down).max(*stamp + 1);
                }
                *stamp = down;
                out.push((*stamp, Event::Key(source, Key::Down(source as u8))));
                *stamp += 1 + rng.below(25_000);
                out.push((*stamp, Event::Key(source, Key::Up(source as u8))));
            }
        }
        for _ in 0..rng.below(3) {
            let mut f = t + rng.below(segment - t);
            for n in 0..4 + rng.below(6) {
                f += 1 + rng.below(400);
                let key = if n % 2 == 0 { Key::Down(1) } else { Key::Up(1) };
                out.push((f, Event::Key(1, key)));
            }
        }
        let mut c = segment + rng.below(30_000);
        if rng.below(2) == 0 {
            c = boundary(anchor, c);
        }
        let u = c + 40_000 + rng.below(250_000);
        let (stop, go) = match rng.below(3) {
            0 => (Event::Focus, Event::Unpause),
            1 => (Event::Pause, Event::Unpause),
            _ if losses < 2 => {
                losses += 1;
                (Event::Loss, Event::Resume)
            }
            _ => (Event::Focus, Event::Unpause),
        };
        out.push((c, stop));
        out.push((c + 1 + rng.below(u - c - 1), Event::Key(0, Key::Down(0))));
        out.push((u, go));
        anchor = u;
        t = u;
    }
    out.sort_by_key(|e| e.0);
    out
}

pub struct Run {
    pub tape: Vec<(u64, Vec<Cmd>)>,
    pub digest: Digest,
    pub marks: Vec<(u64, Digest)>,
    pub recording: Recording<World, Cmd>,
    pub counters: Counters,
    pub epoch: u64,
}

pub fn drive(schedule: u64, stamped: bool) -> Run {
    let events = stream();
    let mut s = live::<Lamp<3>, 1024>(World::default(), 0);
    let (mut now, mut next, mut frame, mut marks) = (0u64, 0, 0u64, Vec::new());
    while now < END {
        let hz = [30, 50, 60, 90, 120, 144, 165, 240][(schedule % 8) as usize];
        let stride = 1_000_000 / hz;
        let jitter = ((frame + 17) * 1217 + schedule * 6991) % (1 + stride / 3);
        let interval = if schedule < 8 {
            stride
        } else {
            stride + jitter - stride / 6
        };
        now = (now + interval).min(END);
        while next < events.len() && events[next].0 <= now {
            let (at, event) = events[next];
            match event {
                Event::Key(source, key) => {
                    let _ = s.push(source, if stamped { at } else { now }, now, key);
                }
                Event::Focus => {
                    let _ = s.interrupt(at, now);
                }
                Event::Pause => {
                    let _ = s.pause(Pause::Player, at);
                }
                Event::Unpause => {
                    s.unpause(at);
                }
                Event::Loss => {
                    if let Ok(loss) = s.lost(s.gate().epoch(), at) {
                        assert!(s.frame_ready(loss.ticket.epoch, loss.ticket.sealed_tick));
                    }
                }
                Event::Resume => {
                    s.resume(s.gate().epoch(), at);
                }
            }
            next += 1;
        }
        let _ = s.advance(now);
        marks.push((s.tick(), s.digest()));
        frame += 1;
    }
    Run {
        tape: s.batches().to_vec(),
        digest: s.digest(),
        marks,
        recording: s.recording().unwrap(),
        counters: *s.counters(),
        epoch: s.gate().epoch().id(),
    }
}

#[test]
fn every_frame_schedule_commits_the_same_ticks_through_overflows_pauses_focus_and_loss() {
    let runs: Vec<_> = (0..16).map(|s| drive(s, true)).collect();
    let tapes: BTreeSet<_> = runs.iter().map(|r| format!("{:?}", r.tape)).collect();
    let digests: BTreeSet<_> = runs.iter().map(|r| r.digest).collect();
    assert_eq!(tapes.len(), 1);
    assert_eq!(digests.len(), 1);
    let first = &runs[0];
    assert!(first.counters.overflows >= 5, "{:?}", first.counters);
    assert!(first.counters.rests >= 10, "{:?}", first.counters);
    assert_eq!(first.counters.late, 0);
    assert_eq!(first.epoch, 2, "two device losses");
    assert!(first.recording.tape().ticks() > 1_000);
    for run in &runs {
        assert_eq!(run.counters.overflows, first.counters.overflows);
        assert_eq!(run.counters.rests, first.counters.rests);
    }
    let control: BTreeSet<_> = (0..16).map(|s| drive(s, false).digest).collect();
    assert!(
        control.len() > 1,
        "frame-stamped input depends on the schedule"
    );
}

#[test]
fn a_slow_frame_and_a_split_frame_agree_after_a_mapping_overflow() {
    let run = |split: bool| {
        let mut s = live::<Lamp<1>, 16>(World::default(), 0);
        s.push(0, 10, 10, Key::Down(0)).unwrap();
        s.push(0, 20, 20, Key::Up(0)).unwrap();
        let mut dropped = 0;
        if split {
            dropped += s.advance(9_000).unwrap().dropped;
        }
        s.push(1, 10_000, 10_000, Key::Down(1)).unwrap();
        dropped += s.advance(17_000).unwrap().dropped;
        (s.batches().to_vec(), s.digest(), dropped)
    };
    let (tape, digest, dropped) = run(false);
    assert_eq!(
        tape,
        [
            (1, vec![Cmd::Press, Cmd::Cancel]),
            (2, vec![Cmd::Steer(-1)])
        ]
    );
    assert_eq!(dropped, 1);
    assert_eq!(run(true), (tape, digest, dropped));
}
