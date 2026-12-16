use serde::{Deserialize, Serialize};

use crate::wide::{narrow, shr_round, sqrt_round};
use crate::{Fx, MathError};

/// A fixed-point 3-vector. Components are public; operations are checked.
///
/// Dot products, lengths and distances accumulate exact 128-bit products and
/// round once, so they do not depend on component order beyond the sum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Vec3 {
    /// X component.
    pub x: Fx,
    /// Y component.
    pub y: Fx,
    /// Z component.
    pub z: Fx,
}

macro_rules! component_wise {
    ($a:expr, $b:expr, $op:ident) => {
        match ($a.x.$op($b.x), $a.y.$op($b.y), $a.z.$op($b.z)) {
            (Ok(x), Ok(y), Ok(z)) => Ok(Vec3 { x, y, z }),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Err(e),
        }
    };
}

impl Vec3 {
    /// The zero vector.
    pub const ZERO: Vec3 = Vec3::new(Fx::ZERO, Fx::ZERO, Fx::ZERO);

    /// A vector from components.
    pub const fn new(x: Fx, y: Fx, z: Fx) -> Vec3 {
        Vec3 { x, y, z }
    }

    /// `self + rhs`, exact.
    pub const fn checked_add(self, rhs: Vec3) -> Result<Vec3, MathError> {
        component_wise!(self, rhs, checked_add)
    }

    /// `self − rhs`, exact.
    pub const fn checked_sub(self, rhs: Vec3) -> Result<Vec3, MathError> {
        component_wise!(self, rhs, checked_sub)
    }

    /// `self × s`, one rounding per component.
    pub const fn checked_scale(self, s: Fx) -> Result<Vec3, MathError> {
        match (
            self.x.checked_mul(s),
            self.y.checked_mul(s),
            self.z.checked_mul(s),
        ) {
            (Ok(x), Ok(y), Ok(z)) => Ok(Vec3 { x, y, z }),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Err(e),
        }
    }

    /// `−self`.
    pub const fn checked_neg(self) -> Result<Vec3, MathError> {
        match (
            self.x.checked_neg(),
            self.y.checked_neg(),
            self.z.checked_neg(),
        ) {
            (Ok(x), Ok(y), Ok(z)) => Ok(Vec3 { x, y, z }),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Err(e),
        }
    }

    /// `self · rhs` from the exact sum of products, rounded once.
    pub const fn dot(self, rhs: Vec3) -> Result<Fx, MathError> {
        let terms = [
            wide_mul(self.x, rhs.x),
            wide_mul(self.y, rhs.y),
            wide_mul(self.z, rhs.z),
        ];
        match sum3(terms) {
            Ok(sum) => round_wide(sum),
            Err(e) => Err(e),
        }
    }

    /// `self × rhs`; each component is an exact difference of products,
    /// rounded once.
    pub const fn cross(self, rhs: Vec3) -> Result<Vec3, MathError> {
        let (a, b) = (self, rhs);
        let x = diff(wide_mul(a.y, b.z), wide_mul(a.z, b.y));
        let y = diff(wide_mul(a.z, b.x), wide_mul(a.x, b.z));
        let z = diff(wide_mul(a.x, b.y), wide_mul(a.y, b.x));
        match (x, y, z) {
            (Ok(x), Ok(y), Ok(z)) => Ok(Vec3 { x, y, z }),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Err(e),
        }
    }

    /// The exact squared length in Q64.64. Never overflows: each square is at
    /// most 2^126.
    pub const fn length_squared_wide(self) -> u128 {
        self.x
            .square_wide()
            .wrapping_add(self.y.square_wide())
            .wrapping_add(self.z.square_wide())
    }

    /// Length from the exact squared length, rounded once.
    pub const fn length(self) -> Result<Fx, MathError> {
        let root = sqrt_round(self.length_squared_wide());
        if root > i64::MAX as u128 {
            Err(MathError::Overflow)
        } else {
            Ok(Fx::from_raw(root as i64))
        }
    }

    /// The exact squared distance in Q64.64.
    pub const fn distance_squared_wide(self, rhs: Vec3) -> Result<u128, MathError> {
        match self.checked_sub(rhs) {
            Ok(d) => Ok(d.length_squared_wide()),
            Err(e) => Err(e),
        }
    }

    /// Distance to `rhs`, rounded once.
    pub const fn distance(self, rhs: Vec3) -> Result<Fx, MathError> {
        match self.checked_sub(rhs) {
            Ok(d) => d.length(),
            Err(e) => Err(e),
        }
    }

    /// `self + (to − self) × t` per component.
    pub const fn lerp(self, to: Vec3, t: Fx) -> Result<Vec3, MathError> {
        match to.checked_sub(self) {
            Ok(d) => match d.checked_scale(t) {
                Ok(step) => self.checked_add(step),
                Err(e) => Err(e),
            },
            Err(e) => Err(e),
        }
    }

    /// The unit vector in the same direction, each component divided by the
    /// rounded length. A zero vector is a domain error.
    pub const fn normalize(self) -> Result<Vec3, MathError> {
        let length = match self.length() {
            Ok(l) => l,
            Err(e) => return Err(e),
        };
        if length.raw() == 0 {
            return Err(MathError::Domain);
        }
        match (
            self.x.checked_div(length),
            self.y.checked_div(length),
            self.z.checked_div(length),
        ) {
            (Ok(x), Ok(y), Ok(z)) => Ok(Vec3 { x, y, z }),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Err(e),
        }
    }

    /// Converts for presentation only.
    pub fn to_f64(self) -> [f64; 3] {
        [self.x.to_f64(), self.y.to_f64(), self.z.to_f64()]
    }
}

/// Exact Q64.64 product; |a × b| <= 2^126 always fits.
const fn wide_mul(a: Fx, b: Fx) -> i128 {
    (a.raw() as i128).wrapping_mul(b.raw() as i128)
}

const fn sum3(terms: [i128; 3]) -> Result<i128, MathError> {
    match terms[0].checked_add(terms[1]) {
        Some(ab) => match ab.checked_add(terms[2]) {
            Some(sum) => Ok(sum),
            None => Err(MathError::Overflow),
        },
        None => Err(MathError::Overflow),
    }
}

const fn diff(a: i128, b: i128) -> Result<Fx, MathError> {
    match a.checked_sub(b) {
        Some(d) => round_wide(d),
        None => Err(MathError::Overflow),
    }
}

const fn round_wide(q64: i128) -> Result<Fx, MathError> {
    match shr_round(q64, Fx::FRAC_BITS) {
        Ok(q) => match narrow(q) {
            Ok(raw) => Ok(Fx::from_raw(raw)),
            Err(e) => Err(e),
        },
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx;

    fn v(x: Fx, y: Fx, z: Fx) -> Vec3 {
        Vec3::new(x, y, z)
    }

    #[test]
    fn lengths_and_distances_use_exact_squares() {
        let a = v(fx!(3), fx!(4), fx!(12));
        assert_eq!(a.length(), Ok(fx!(13)));
        assert_eq!(a.length_squared_wide(), 169_u128 << 64);
        let b = v(fx!(1), fx!(1), fx!(1));
        assert_eq!(a.distance(b), v(fx!(2), fx!(3), fx!(11)).length());
        assert_eq!(a.distance_squared_wide(b), Ok((4 + 9 + 121_u128) << 64));
        let huge = v(Fx::MAX, Fx::MAX, Fx::MAX);
        assert_eq!(huge.length(), Err(MathError::Overflow));
        assert!(huge.distance(v(Fx::MIN, Fx::ZERO, Fx::ZERO)).is_err());
    }

    #[test]
    fn products_round_once() {
        let a = v(fx!(0.5), Fx::EPSILON, fx!(-2));
        let b = v(fx!(0.5), Fx::HALF, fx!(0.25));
        // 0.25 + 0.5 ulp - 0.5: one rounding of the exact sum.
        assert_eq!(a.dot(b), Ok(fx!(-0.25)));
        let x = v(Fx::ONE, Fx::ZERO, Fx::ZERO);
        let y = v(Fx::ZERO, Fx::ONE, Fx::ZERO);
        assert_eq!(x.cross(y), Ok(v(Fx::ZERO, Fx::ZERO, Fx::ONE)));
        assert_eq!(y.cross(x), Ok(v(Fx::ZERO, Fx::ZERO, Fx::NEG_ONE)));
    }

    #[test]
    fn lerp_and_normalize() {
        let a = v(fx!(-1), fx!(2), fx!(0.5));
        let b = v(fx!(3), fx!(-2), fx!(0.5));
        assert_eq!(a.lerp(b, Fx::HALF), Ok(v(fx!(1), Fx::ZERO, fx!(0.5))));
        assert_eq!(a.lerp(b, Fx::ZERO), Ok(a));
        assert_eq!(a.lerp(b, Fx::ONE), Ok(b));
        assert_eq!(
            v(fx!(0), fx!(0), fx!(2)).normalize(),
            Ok(v(Fx::ZERO, Fx::ZERO, Fx::ONE))
        );
        assert_eq!(Vec3::ZERO.normalize(), Err(MathError::Domain));
        let n = v(fx!(3), fx!(0), fx!(-4)).normalize().unwrap();
        assert_eq!(n, v(fx!(0.6), Fx::ZERO, fx!(-0.8)));
        assert_eq!(a.to_f64(), [-1.0, 2.0, 0.5]);
    }

    #[test]
    fn mirroring_is_exact() {
        let a = v(fx!(0.731), fx!(-0.25), fx!(2.375));
        let b = v(fx!(-1.027), fx!(3.56), fx!(2.375));
        let m = |p: Vec3| v(p.x.checked_neg().unwrap(), p.y, p.z);
        let t = fx!(0.33);
        assert_eq!(m(a).lerp(m(b), t).map(m), a.lerp(b, t));
        assert_eq!(m(a).distance(m(b)), a.distance(b));
        assert_eq!(m(a).normalize().map(m), a.normalize());
    }
}
