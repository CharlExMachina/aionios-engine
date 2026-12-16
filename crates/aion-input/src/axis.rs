//! Integer device conditioning. Right and up/down are game-defined. Map one
//! component for a horizontal platformer, independently of vertical input.

/// A symmetric axis with a distinct activation threshold. Nominal input
/// range is ±32767. Output is always -127..=127. Low-magnitude stick noise
/// stays at rest. Returning to the origin and reaching full travel are exact.
#[derive(Clone, Copy, Debug)]
pub struct Axis {
    inner: i32,
    outer: i32,
    wake: i32,
    value: i8,
}
impl Axis {
    /// The browser profile is a starting calibration for raw devices.
    /// Already-conditioned devices can use `FILTERED` to avoid a second dead zone.
    pub const RAW: Self = Self::new(3604, 4587, 31456);
    pub const FILTERED: Self = Self::new(0, 0, 32767);

    /// Set the neutral threshold, the wake threshold and full-scale point.
    pub const fn new(inner: u16, wake: u16, outer: u16) -> Self {
        assert!(inner <= wake && wake < outer && outer <= 32767);
        Self {
            inner: inner as i32,
            wake: wake as i32,
            outer: outer as i32,
            value: 0,
        }
    }
    pub fn value(&self) -> i8 {
        self.value
    }
    pub fn reset(&mut self) {
        self.value = 0;
    }
    pub fn sample(&mut self, signed: i16) -> i8 {
        let x = i32::from(signed);
        let amount = x.abs().min(self.outer);
        let sign = x.signum();
        let limit = if i32::from(self.value).signum() == sign {
            self.inner
        } else {
            self.wake
        };
        self.value = if amount <= limit {
            0
        } else {
            let span = self.outer - self.inner;
            let n = ((amount - self.inner) * 127 + span / 2) / span;
            (sign * n.max(1)) as i8
        };
        self.value
    }
}

/// Keep input edges distinct from device cancellations. A new independent
/// owner may press a held action again. Up is emitted only on final lift.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Press,
    Release,
    Cancel,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Hold(u64);
impl Hold {
    pub fn active(self) -> bool {
        self.0 != 0
    }
    pub fn owners(self) -> u64 {
        self.0
    }
    /// The mask may contain several aliases for the same action. A key
    /// repeat is a no-op. Losing an owner cannot release another owner's hold.
    pub fn update(&mut self, owners: u64, down: bool, cancel: bool) -> Option<Edge> {
        let before = self.0;
        if down && !cancel {
            self.0 |= owners;
            (self.0 != before).then_some(Edge::Press)
        } else {
            self.0 &= !owners;
            (before != 0 && self.0 == 0).then_some(if cancel {
                Edge::Cancel
            } else {
                Edge::Release
            })
        }
    }
}
