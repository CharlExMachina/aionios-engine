//! An owned game state, an explicit command order and a single writer per tick.
//! No wall clock, renderer, global registry or dependency on a particular math model.
#![forbid(unsafe_code)]

use std::panic::{RefUnwindSafe, catch_unwind};

/// A game chooses a rate once. All persistent information belongs to State.
pub trait Game {
    const TICK_HZ: u32;
    /// Change this identifier when rules, constants, or authoritative assets change.
    const RULES: &'static str;
    type State;
    type Command;
    type Event;

    fn step(state: &mut Self::State, commands: &[Self::Command], events: &mut Vec<Self::Event>);
}

/// Session time is separate from any scene-local time the game may reset.
pub struct Runtime<G: Game> {
    tick: u64,
    state: G::State,
    events: Vec<G::Event>,
}

impl<G: Game> Runtime<G> {
    pub fn new(initial: G::State) -> Self {
        Self::from_checkpoint(0, initial)
    }

    pub fn from_checkpoint(tick: u64, state: G::State) -> Self {
        assert!(G::TICK_HZ != 0, "a simulation requires a nonzero tick rate");
        Self {
            tick,
            state,
            events: Vec::new(),
        }
    }

    /// Borrow the ordered event slice until the next tick. No implicit observers.
    #[inline]
    pub fn step(&mut self, commands: &[G::Command]) -> &[G::Event] {
        let next = self.tick.checked_add(1).expect("session tick overflow");
        self.events.clear();
        G::step(&mut self.state, commands, &mut self.events);
        self.tick = next;
        &self.events
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn state(&self) -> &G::State {
        &self.state
    }
    pub fn events(&self) -> &[G::Event] {
        &self.events
    }
    pub fn into_state(self) -> G::State {
        self.state
    }
}

/// Stable key for a command. Sources increment their sequence within a tick.
#[derive(Debug, Eq, Ord, PartialEq, PartialOrd, Copy, Clone)]
pub struct Stamp {
    pub tick: u64,
    pub source: u32,
    pub sequence: u32,
}

#[derive(Debug, Eq, PartialEq)]
pub enum InputError {
    OutOfBounds(Stamp),
    Duplicate(Stamp),
}

/// Seal input before stepping. A stable identity is required even for simultaneous edges.
pub fn seal<C>(last: u64, mut edges: Vec<(Stamp, C)>) -> Result<Vec<(u64, Vec<C>)>, InputError> {
    edges.sort_unstable_by_key(|e| e.0);
    let mut batches: Vec<(u64, Vec<C>)> = Vec::new();
    let mut previous = None;
    for (stamp, cmd) in edges {
        if stamp.tick == 0 || stamp.tick > last {
            return Err(InputError::OutOfBounds(stamp));
        }
        if Some(stamp) == previous {
            return Err(InputError::Duplicate(stamp));
        }
        if batches.last().is_none_or(|pair| pair.0 != stamp.tick) {
            batches.push((stamp.tick, Vec::new()));
        }
        batches.last_mut().unwrap().1.push(cmd);
        previous = Some(stamp);
    }
    Ok(batches)
}

/// The job's only input is its stable world index. Return slots are in index order.
/// A job panic is reported in that slot with unwind-enabled builds. Never reuse
/// a partially stepped world. Single-worker jobs also run on threadless Wasm.
pub fn run_batch<R, F>(worlds: usize, workers: usize, job: F) -> Vec<std::thread::Result<R>>
where
    R: Send,
    F: Fn(usize) -> R + Sync + RefUnwindSafe,
{
    let run = |index| catch_unwind(|| job(index));
    let count = workers.max(1).min(worlds);
    if count <= 1 || cfg!(target_family = "wasm") {
        return (0..worlds).map(run).collect();
    }
    // One atomic acquisition per *world*, never per tick. Scoping lets jobs borrow
    // a single immutable input recording or asset store without reference counts.
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let mut jobs = Vec::with_capacity(count);
        for _ in 0..count {
            jobs.push(scope.spawn(|| {
                let mut finished = Vec::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= worlds {
                        break;
                    }
                    finished.push((i, run(i)));
                }
                finished
            }));
        }
        let mut ordered: Vec<_> = (0..worlds).map(|_| None).collect();
        for handle in jobs {
            for (i, outcome) in handle.join().expect("worker failed outside the job") {
                ordered[i] = Some(outcome);
            }
        }
        ordered.into_iter().map(Option::unwrap).collect()
    })
}

/// SplitMix64 with an explicit, checkpointable state. Give unrelated systems
/// separate words so a cosmetic draw cannot change gameplay randomness.
#[inline]
pub fn random_word(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_is_total_and_repeated_stamps_are_invalid() {
        let a = Stamp {
            tick: 8,
            source: 1,
            sequence: 0,
        };
        let b = Stamp { source: 2, ..a };
        let c = Stamp { sequence: 1, ..a };
        assert_eq!(
            seal(8, vec![(b, 3), (c, 2), (a, 1)]).unwrap(),
            vec![(8, vec![1, 2, 3])]
        );
        assert_eq!(seal(8, vec![(a, 1), (a, 2)]), Err(InputError::Duplicate(a)));
        assert_eq!(seal(7, vec![(a, 1)]), Err(InputError::OutOfBounds(a)));
    }

    #[test]
    fn concurrent_and_inline_work_are_ordered_and_isolated() {
        for workers in [0, 1, 3, 12] {
            let results = run_batch(9, workers, |i| {
                assert_ne!(i, 5);
                i * i
            });
            for (i, result) in results.into_iter().enumerate() {
                assert_eq!(result.ok(), (i != 5).then_some(i * i));
            }
            assert!(run_batch(0, workers, |_| ()).is_empty());
        }
    }

    #[test]
    fn checkpointed_random_stream_continues() {
        let mut a = 0;
        assert_eq!(random_word(&mut a), 0xe220a8397b1dcdaf);
        let mut b = a;
        assert_eq!(random_word(&mut a), random_word(&mut b));
    }
}
