//! Host-side scheduling. The simulation never reads a clock.
use core::num::NonZeroU32;

const US: u64 = 1_000_000;

/// Local timestamps, in microseconds. `sealed` is the last complete tick at
/// `origin_us`. Start another epoch on resume, not a debt of paused time.
#[derive(Clone, Copy, Debug)]
pub struct Timeline {
    origin_us: u64,
    sealed: u64,
    hz: NonZeroU32,
}

impl Timeline {
    pub const fn new(hz: NonZeroU32, origin_us: u64, sealed: u64) -> Self {
        Self {
            hz,
            origin_us,
            sealed,
        }
    }
    pub fn origin_us(&self) -> u64 {
        self.origin_us
    }
    pub fn anchor_tick(&self) -> u64 {
        self.sealed
    }
    /// Latest complete simulation interval at this time.
    pub fn through(&self, now_us: u64) -> u64 {
        let elapsed = now_us.saturating_sub(self.origin_us);
        self.sealed
            .saturating_add(elapsed.saturating_mul(self.hz.get().into()) / US)
    }
    /// Inclusive event cutoff for the given tick. Rational boundaries are
    /// computed from the epoch, never by adding rounded tick durations.
    pub fn cutoff(&self, tick: u64) -> u64 {
        let elapsed = tick.saturating_sub(self.sealed);
        self.origin_us
            .saturating_add(elapsed.saturating_mul(US) / u64::from(self.hz.get()))
    }
    /// Host presentation fraction in millionths of a tick.
    pub fn fraction(&self, now_us: u64) -> u32 {
        ((now_us.saturating_sub(self.origin_us) % US) * u64::from(self.hz.get()) % US) as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample<T> {
    pub at_us: u64,
    pub source: usize,
    pub change: T,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejected {
    OldEpoch,
    InvalidSource,
    Full,
}

/// A bounded time-ordered queue. Monotone input is O(1) on both ends.
/// Equal timestamps retain arrival order. Only events from the same physical
/// source are clamped against one another. Changing devices cannot reorder
/// a press and release on one device. On overflow, cancel held controls and
/// start a fresh epoch. Never silently drop a release or overwrite a press.
pub struct Queue<T, const N: usize, const SOURCES: usize> {
    ring: [Option<Sample<T>>; N],
    last: [u64; SOURCES],
    front: usize,
    len: usize,
    epoch_us: u64,
}

impl<T, const N: usize, const SOURCES: usize> Default for Queue<T, N, SOURCES> {
    fn default() -> Self {
        Self {
            ring: [const { None }; N],
            last: [0; SOURCES],
            front: 0,
            len: 0,
            epoch_us: 0,
        }
    }
}

impl<T, const N: usize, const SOURCES: usize> Queue<T, N, SOURCES> {
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn reset(&mut self, origin_us: u64) {
        while self.pop_through(u64::MAX).is_some() {}
        self.last.fill(origin_us);
        self.epoch_us = origin_us;
        self.front = 0;
    }
    /// Returns true when a backward device clock was clamped. As each
    /// completed tick consumes its bucket, late input can affect only the
    /// next unsealed tick. Old-epoch callbacks are rejected outright.
    pub fn push(&mut self, source: usize, at_us: u64, change: T) -> Result<bool, Rejected> {
        if at_us < self.epoch_us {
            return Err(Rejected::OldEpoch);
        }
        let last = self.last.get_mut(source).ok_or(Rejected::InvalidSource)?;
        if self.len >= N {
            return Err(Rejected::Full);
        }
        let clamp = at_us < *last;
        *last = at_us.max(*last);
        let time = *last;
        let mut at = self.len;
        while at > 0 {
            let prev = (self.front + at - 1) % N;
            if self.ring[prev].as_ref().is_some_and(|e| e.at_us <= time) {
                break;
            }
            self.ring[(self.front + at) % N] = self.ring[prev].take();
            at -= 1;
        }
        self.ring[(self.front + at) % N] = Some(Sample {
            source,
            at_us: time,
            change,
        });
        self.len += 1;
        Ok(clamp)
    }
    pub fn pop_through(&mut self, cutoff_us: u64) -> Option<Sample<T>> {
        if self.len == 0 || self.ring[self.front].as_ref()?.at_us > cutoff_us {
            return None;
        }
        let out = self.ring[self.front].take();
        self.front = (self.front + 1) % N;
        self.len -= 1;
        out
    }
}
