//! Standard gamepad positions. The primary stick uses right and down positive.
//! A standard web mapping can pass its first sixteen pressed bits directly.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Pad {
    pub x: i16,
    pub y: i16,
    pub buttons: u32,
}
impl Pad {
    pub fn new(x: f32, y: f32, buttons: u32) -> Self {
        let quantize = |v: f32| (v.clamp(-1., 1.) * 32767. + 0.5f32.copysign(v)) as i16;
        Self {
            x: quantize(x),
            y: quantize(y),
            buttons,
        }
    }
}
pub mod button {
    pub const SOUTH: u32 = 1;
    pub const EAST: u32 = 1 << 1;
    pub const WEST: u32 = 1 << 2;
    pub const NORTH: u32 = 1 << 3;
    pub const L1: u32 = 1 << 4;
    pub const R1: u32 = 1 << 5;
    pub const START: u32 = 1 << 9;
    pub const UP: u32 = 1 << 12;
    pub const DOWN: u32 = 1 << 13;
    pub const LEFT: u32 = 1 << 14;
    pub const RIGHT: u32 = 1 << 15;
}

/// A change on one stable controller slot, as every gamepad adapter reports
/// it (Apple Game Controller today; a later Linux adapter reports the same
/// shape). Platform-neutral: hosts handle it once for every platform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Connected {
        slot: usize,
        state: Pad,
        /// The adapter drains a hardware queue for this controller. When
        /// false it polls snapshots and can miss taps between polls.
        queued: bool,
    },
    /// History was lost. Cancel this slot, adopt the snapshot and require neutral.
    Resync {
        slot: usize,
        state: Pad,
    },
    Changed {
        slot: usize,
        state: Pad,
        /// How long before the poll the change happened, when the platform
        /// reports it (0 otherwise).
        age_us: u64,
    },
    Disconnected {
        slot: usize,
    },
}

/// A gamepad adapter. Poll on the host thread before stepping the
/// simulation, including while paused, to drain stale edges.
pub trait Source {
    /// Emit every change since the previous poll, in order.
    fn poll(&mut self, emit: impl FnMut(Event));
}
