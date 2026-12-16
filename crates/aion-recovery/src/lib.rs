//! A small, host-side state machine for presentation failure. It deliberately
//! has no access to game state, replay hashes, a clock or a rendering API.
//! Keep one per interactive session. Sealed CPU jobs never need a gate.
#![no_std]
#![forbid(unsafe_code)]

/// A completion may publish only if its ticket is still current.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Epoch(u64);
impl Epoch {
    pub const fn id(self) -> u64 {
        self.0
    }
    pub const fn from_id(id: u64) -> Self {
        Self(id)
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Phase {
    Live,
    WaitingForFrame,
    WaitingForResume,
    InspectOnly,
}
/// The host maps 'Reduced' to a cheaper verified path. If no such path is
/// available it calls 'exhausted' and keeps input replay export available.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Path {
    Preferred,
    Reduced,
    InspectOnly,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub epoch: Epoch,
    pub path: Path,
    /// Cancel held input and clear axis state once per interrupted session.
    /// Submit those commands on the first unsealed tick using normal recording.
    pub reconcile_input: bool,
    pub sealed_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gate {
    epoch: Epoch,
    phase: Phase,
    path: Path,
    sealed_tick: u64,
    last_fault: Option<u64>,
    losses: u8,
}
impl Default for Gate {
    fn default() -> Self {
        Self::new()
    }
}
impl Gate {
    pub const fn new() -> Self {
        Self {
            epoch: Epoch(0),
            phase: Phase::Live,
            path: Path::Preferred,
            sealed_tick: 0,
            last_fault: None,
            losses: 0,
        }
    }
    pub const fn epoch(&self) -> Epoch {
        self.epoch
    }
    pub const fn phase(&self) -> Phase {
        self.phase
    }
    pub const fn path(&self) -> Path {
        self.path
    }
    pub const fn accepts_input(&self) -> bool {
        matches!(self.phase, Phase::Live)
    }

    /// Call this from a device/context fault. Elapsed host milliseconds control
    /// the retry budget only. They never advance or otherwise enter a world.
    /// A stale completion cannot consume a new generation's retry allowance.
    pub fn lost(&mut self, epoch: Epoch, tick: u64, now_ms: u64) -> Option<Ticket> {
        if epoch != self.epoch || self.phase == Phase::InspectOnly {
            return None;
        }
        let reconcile_input = self.accepts_input();
        if reconcile_input {
            self.sealed_tick = tick;
            if self
                .last_fault
                .is_none_or(|t| now_ms.saturating_sub(t) >= 30_000)
            {
                self.losses = 0;
            }
        }
        self.losses = self.losses.saturating_add(1);
        self.last_fault = Some(now_ms);
        self.path = match self.losses {
            1 => self.path,
            2 => Path::Reduced,
            _ => Path::InspectOnly,
        };
        if let Some(id) = self.epoch.0.checked_add(1) {
            self.epoch = Epoch(id);
        } else {
            self.path = Path::InspectOnly;
        }
        self.phase = if self.path == Path::InspectOnly {
            Phase::InspectOnly
        } else {
            Phase::WaitingForFrame
        };
        Some(Ticket {
            epoch: self.epoch,
            path: self.path,
            reconcile_input,
            sealed_tick: self.sealed_tick,
        })
    }
    /// Submit once the host has redrawn the frozen tick with all required
    /// player cues and checked its error scope. Never resumes by itself.
    pub fn frame_ready(&mut self, epoch: Epoch, tick: u64) -> bool {
        if epoch != self.epoch || tick != self.sealed_tick || self.phase != Phase::WaitingForFrame {
            return false;
        }
        self.phase = Phase::WaitingForResume;
        true
    }
    pub fn resume(&mut self, epoch: Epoch) -> bool {
        if epoch != self.epoch || self.phase != Phase::WaitingForResume {
            return false;
        }
        self.phase = Phase::Live;
        true
    }
    pub fn exhausted(&mut self, epoch: Epoch) -> bool {
        if epoch != self.epoch || self.phase == Phase::Live {
            return false;
        }
        self.phase = Phase::InspectOnly;
        self.path = Path::InspectOnly;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_completions_cannot_publish_or_burn_budget() {
        let mut g = Gate::new();
        let old = g.epoch();
        let first = g.lost(old, 120, 0).unwrap();
        assert!(first.reconcile_input);
        assert_eq!(g.lost(old, 120, 1), None);
        assert!(!g.resume(first.epoch));
        let second = g.lost(first.epoch, 121, 2).unwrap();
        assert_eq!(second.sealed_tick, 120);
        assert_eq!(second.path, Path::Reduced);
        assert!(!second.reconcile_input);
        assert!(!g.frame_ready(second.epoch, 121));
        assert!(g.frame_ready(second.epoch, 120));
        assert!(!g.frame_ready(first.epoch, 120));
        assert!(!g.exhausted(first.epoch));
        assert!(!g.resume(first.epoch));
        assert!(!g.accepts_input());
        assert!(g.resume(second.epoch));
        assert!(g.accepts_input());
        assert!(!g.resume(second.epoch));
    }
    #[test]
    fn no_retry_loop_and_no_invisible_resume() {
        let mut g = Gate::new();
        for m in [0, 1, 80_000] {
            g.lost(g.epoch(), 12, m).unwrap();
        }
        assert_eq!(g.phase(), Phase::InspectOnly);
        assert!(g.lost(g.epoch(), 12, 160_000).is_none());
        assert!(!g.frame_ready(g.epoch(), 12));
        assert!(!g.resume(g.epoch()));
    }
    #[test]
    fn stable_play_renews_budget() {
        let mut g = Gate::new();
        for m in [0, 31_000, 62_000] {
            let t = g.lost(g.epoch(), m, m).unwrap();
            assert!(t.reconcile_input);
            assert_eq!(t.path, Path::Preferred);
            assert!(g.frame_ready(t.epoch, m));
            assert!(g.resume(t.epoch));
        }
    }
}
