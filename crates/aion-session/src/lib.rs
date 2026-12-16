#![forbid(unsafe_code)]

mod input;
mod session;

pub use input::{Commands, Mapper, Timed, Untimed};
pub use session::Session;

use aion_core::Game;
use aion_recovery::Ticket;
use aion_replay::Digest;
use core::num::NonZeroU32;
use serde::Serialize;
use std::fmt;

pub trait Controls:
    Game<State: Clone + Serialize, Command: Clone + Serialize, Event: Clone + Serialize>
{
    const PENDING: usize;
    fn rest(state: &Self::State, live: &[Self::Command], commands: &mut Vec<Self::Command>);
    fn preview(state: &mut Self::State, command: &Self::Command, events: &mut Vec<Self::Event>) {
        let _ = (state, command, events);
    }
}

pub trait Hooks<G: Game> {
    fn script(&mut self, tick: u64, commands: &mut Vec<G::Command>) {
        let _ = (tick, commands);
    }
    fn committed(&mut self, tick: u64, state: &G::State, events: &[G::Event], last: bool) {
        let _ = (tick, state, events, last);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Pause {
    Player,
    Focus,
    Stall,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Suspended,
    Paused(Pause),
    Full { discarded: usize },
    OldEpoch,
    InvalidSource,
    Fault(aion_replay::Error),
}
impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Suspended => f.write_str("input suspended until recovery resumes"),
            Self::Paused(Pause::Player) => f.write_str("paused by the player"),
            Self::Paused(Pause::Focus) => f.write_str("paused on focus loss"),
            Self::Paused(Pause::Stall) => f.write_str("paused after a host stall"),
            Self::Full { discarded } => write!(
                f,
                "input overflow: held controls rested, {discarded} queued samples discarded"
            ),
            Self::OldEpoch => f.write_str("callback from an earlier epoch"),
            Self::InvalidSource => f.write_str("invalid input source"),
            Self::Fault(e) => write!(f, "digest chain fault: {e}"),
        }
    }
}
impl std::error::Error for Refused {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordError {
    Truncated,
    Mismatch { live: Digest, replayed: Digest },
    Replay(aion_replay::Error),
}
impl From<aion_replay::Error> for RecordError {
    fn from(e: aion_replay::Error) -> Self {
        Self::Replay(e)
    }
}
impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("recording limit reached"),
            Self::Mismatch { live, replayed } => write!(
                f,
                "live digest {} differs from replayed {}",
                aion_replay::hex(*live),
                aion_replay::hex(*replayed)
            ),
            Self::Replay(e) => write!(f, "{e}"),
        }
    }
}
impl std::error::Error for RecordError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub rate: NonZeroU32,
    pub max_gap_us: u64,
    pub record_limit: usize,
    pub save_every: u64,
}
impl Config {
    pub fn of<G: Game>() -> Self {
        let rate = const {
            match NonZeroU32::new(G::TICK_HZ) {
                Some(rate) => rate,
                None => panic!("a session needs a nonzero tick rate"),
            }
        };
        Self {
            rate,
            max_gap_us: 150_000,
            record_limit: 262_144,
            save_every: u64::from(rate.get()) * 10,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Counters {
    pub samples: u64,
    pub clamps: u64,
    pub late: u64,
    pub overflows: u64,
    pub discarded: u64,
    pub rests: u64,
    pub stalls: u64,
    pub peak_queue: usize,
    pub peak_pending: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub ticks: u64,
    pub dropped: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loss {
    pub ticket: Ticket,
    pub rested: usize,
    pub progress: Progress,
}
