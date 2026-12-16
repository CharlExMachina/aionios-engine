//! Deterministic signed Q32.32 fixed-point arithmetic for simulation authority.
//!
//! * [`Fx`] stores `raw / 2^32` in an `i64`: about ±2.1 × 10⁹ with a
//!   resolution of 2⁻³² ≈ 0.233 nanometres per metre unit.
//! * Multiplication, division, scaling and square roots are computed exactly
//!   in 128-bit integers and rounded once, to nearest with ties to even. The
//!   rule is symmetric about zero (`round(−x) = −round(x)`), so a mirrored
//!   simulation stays bit-exact under negation.
//! * Narrowing back to `i64` is checked. Overflow, division by zero and
//!   domain errors return [`MathError`]. Nothing saturates, wraps or panics,
//!   and results never depend on the `overflow-checks` build setting.
//! * Operators on [`Fx`] build a [`Calc`]: a checked expression that keeps
//!   the first error in Rust's left-to-right evaluation order.
//! * Square roots and hypotenuses use exact integer square roots. There are
//!   no transcendental functions; bake such constants into rules instead.
//! * Floating point appears only in `to_f64`, for presentation.
//!
//! ```
//! use aion_math::{fx, Fx, Vec3};
//!
//! let start = Vec3::new(fx!(-1.5), fx!(0.25), fx!(3));
//! let end = Vec3::new(fx!(1.5), fx!(4.25), fx!(3));
//! let distance = start.distance(end)?;
//! assert_eq!(distance, fx!(5));
//! let per_tick = (distance * fx!(0.5)).mul_div(1, 120).get()?;
//! assert_eq!(per_tick, distance.checked_mul(Fx::HALF)?.mul_div(1, 120)?);
//! # Ok::<(), aion_math::MathError>(())
//! ```
#![cfg_attr(not(test), no_std)]

mod calc;
mod fixed;
mod vec3;
pub mod wide;

use core::fmt;

use serde::{Deserialize, Serialize};

pub use calc::Calc;
pub use fixed::Fx;
pub use vec3::Vec3;

/// Why a checked operation failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MathError {
    /// The exact result is outside the representable range.
    Overflow,
    /// Division by zero.
    DivideByZero,
    /// An argument outside the operation's domain, such as the square root of
    /// a negative number or normalizing a zero vector.
    Domain,
}

impl fmt::Display for MathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            MathError::Overflow => "fixed-point overflow",
            MathError::DivideByZero => "fixed-point division by zero",
            MathError::Domain => "fixed-point domain error",
        })
    }
}

impl core::error::Error for MathError {}

/// A compile-time [`Fx`] constant from a decimal literal, rounded once to
/// nearest with ties to even. An invalid or out-of-range literal does not
/// compile.
///
/// ```
/// use aion_math::{fx, Fx};
/// assert_eq!(fx!(0.5), Fx::HALF);
/// assert_eq!(fx!(-1.064).raw(), -4_569_845_203);
/// assert_eq!(fx!(1e-6).raw(), 4_295);
/// ```
#[macro_export]
macro_rules! fx {
    (- $value:literal) => {
        const { $crate::Fx::lit(concat!("-", stringify!($value))) }
    };
    ($value:literal) => {
        const { $crate::Fx::lit(stringify!($value)) }
    };
}
