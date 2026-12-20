use crate::common::*;
use aion_core::replay::{Digest, Recording, Tape};
use aion_session::{
    Commands, Config, Counters, Flow, Mapper, Pause, Played, Progress, Refused, Session, Timed,
};
use core::num::NonZeroU32;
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
    Rate(u32),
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
        if rng.below(2) == 0 {
            let rate = [30, 60, 120, 144, 240][rng.below(5) as usize];
            out.push((t + rng.below(segment - t), Event::Rate(rate)));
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

trait Host {
    fn push(&mut self, source: usize, at: u64, now: u64, key: Key);
    fn interrupt(&mut self, at: u64, now: u64);
    fn pause(&mut self, at: u64);
    fn unpause(&mut self, at: u64);
    fn lose(&mut self, at: u64);
    fn resume(&mut self, at: u64);
    fn rate(&mut self, rate: u32, at: u64);
    fn advance(&mut self, now: u64) -> Result<Progress, Refused>;
    fn mark(&self) -> (u64, Digest);
}

macro_rules! host {
    ($t:ty) => {
        impl Host for $t {
            fn push(&mut self, source: usize, at: u64, now: u64, key: Key) {
                let _ = Session::push(self, source, at, now, key);
            }
            fn interrupt(&mut self, at: u64, now: u64) {
                let _ = Session::interrupt(self, at, now);
            }
            fn pause(&mut self, at: u64) {
                let _ = Session::pause(self, Pause::Player, at);
            }
            fn unpause(&mut self, at: u64) {
                Session::unpause(self, at);
            }
            fn lose(&mut self, at: u64) {
                if let Ok(loss) = self.lost(self.gate().epoch(), at) {
                    assert!(self.frame_ready(loss.ticket.epoch, loss.ticket.sealed_tick));
                }
            }
            fn resume(&mut self, at: u64) {
                Session::resume(self, self.gate().epoch(), at);
            }
            fn rate(&mut self, rate: u32, at: u64) {
                let _ = self.set_rate(NonZeroU32::new(rate).unwrap(), at);
            }
            fn advance(&mut self, now: u64) -> Result<Progress, Refused> {
                Session::advance(self, now)
            }
            fn mark(&self) -> (u64, Digest) {
                (self.tick(), self.digest())
            }
        }
    };
}

host!(Live<Lamp<3>, 1024>);
host!(Scripted);

fn play<S: Host>(s: &mut S, schedule: u64, stamped: bool) -> Vec<(u64, Digest)> {
    let events = stream();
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
            let at = if stamped { at } else { now };
            match event {
                Event::Key(source, key) => s.push(source, at, now, key),
                Event::Focus => s.interrupt(at, now),
                Event::Pause => s.pause(at),
                Event::Unpause => s.unpause(at),
                Event::Loss => s.lose(at),
                Event::Resume => s.resume(at),
                Event::Rate(rate) => s.rate(rate, at),
            }
            next += 1;
        }
        let _ = s.advance(now);
        marks.push(s.mark());
        frame += 1;
    }
    marks
}

pub fn drive(schedule: u64, stamped: bool) -> Run {
    let mut s = live::<Lamp<3>, 1024>(World::default(), 0);
    let marks = play(&mut s, schedule, stamped);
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
    let rates = stream()
        .iter()
        .filter(|e| matches!(e.1, Event::Rate(_)))
        .count();
    assert!(rates >= 5, "{rates} rate changes");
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

#[derive(Default)]
struct Tally(Vec<Key>);

impl Mapper for Tally {
    type Command = Cmd;
    type Change = Key;
    fn map(&mut self, change: Key, out: &mut Commands<'_, Cmd>) -> Flow {
        self.0.push(change);
        out.push(Cmd::Press);
        Flow::Continue
    }
    fn clear(&mut self) {}
}

type Scripted = Session<Lamp<3>, Timed<Tally, 1024, 4, Played<Tape<Cmd>>>, Stage>;

fn track() -> Vec<(u64, Vec<Cmd>)> {
    let mut rng = Rng(5);
    let (mut tick, mut held, mut out) = (0, false, Vec::new());
    while tick < 1_500 {
        tick += 1 + rng.below(60);
        let command = if rng.below(2) == 0 {
            held = !held;
            if held { Cmd::Press } else { Cmd::Release }
        } else {
            Cmd::Steer([-1, 0, 1][rng.below(3) as usize])
        };
        out.push((tick, vec![command]));
    }
    out
}

struct Show {
    tape: Vec<(u64, Vec<Cmd>)>,
    digest: Digest,
    keys: Vec<Key>,
    rests: u64,
}

fn scripted(schedule: u64) -> Show {
    let mut s: Scripted = Session::new(
        scene(),
        World::default(),
        0,
        Config::of::<Lamp<3>>(),
        Timed::played(Tally::default(), tape(track())),
        Stage::default(),
    )
    .unwrap();
    play(&mut s, schedule, true);
    Show {
        tape: s.batches().to_vec(),
        digest: s.digest(),
        keys: s.mapper().0.clone(),
        rests: s.counters().rests,
    }
}

#[test]
fn every_frame_schedule_commits_the_same_script_while_live_samples_only_reach_the_mapper() {
    let runs: Vec<_> = (0..16).map(scripted).collect();
    let first = &runs[0];
    let committed = first.tape.last().unwrap().0;
    assert!(committed > 1_000);
    let expected: Vec<_> = track().into_iter().filter(|b| b.0 <= committed).collect();
    assert_eq!(first.tape, expected, "the script alone reaches the ticks");
    assert!(
        first.keys.len() > 500,
        "{} samples dispatched",
        first.keys.len()
    );
    assert_eq!(first.rests, 0);
    for run in &runs {
        assert_eq!(run.tape, first.tape);
        assert_eq!(run.digest, first.digest);
        assert_eq!(
            run.keys, first.keys,
            "live samples reach the mapper in stamp order"
        );
    }
}
