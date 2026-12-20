#![cfg_attr(not(test), no_std)]
#![deny(clippy::arithmetic_side_effects)]

mod calc;
mod fixed;
mod vec3;
pub mod wide;

use core::fmt;

use serde::{Deserialize, Serialize};

pub const RULES: &str = env!("AION_MATH_RULES");

pub use calc::Calc;
pub use fixed::Fx;
pub use vec3::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MathError {
    Overflow,
    DivideByZero,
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

#[macro_export]
macro_rules! fx {
    (- $value:literal) => {
        const { $crate::Fx::lit(concat!("-", stringify!($value))) }
    };
    ($value:literal) => {
        const { $crate::Fx::lit(stringify!($value)) }
    };
}
