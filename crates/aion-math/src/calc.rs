use core::ops::{Add, Div, Mul, Neg, Sub};

use crate::{Fx, MathError};

/// A checked fixed-point expression.
///
/// Arithmetic operators on [`Fx`] produce a `Calc` instead of panicking or
/// wrapping. Each operation rounds as its `checked_*` method does, operands
/// evaluate left to right as in any Rust expression, and the first error in
/// that order is kept. Finish with [`Calc::get`]:
///
/// ```
/// use aion_math::{fx, Fx, MathError};
///
/// let rise = (fx!(1.75) - fx!(0.5)) * fx!(2) + Fx::HALF;
/// assert_eq!(rise.get()?, fx!(3));
/// assert_eq!((Fx::MAX + Fx::ONE).get(), Err(MathError::Overflow));
/// assert_eq!((Fx::ONE / Fx::ZERO).get(), Err(MathError::DivideByZero));
/// # Ok::<(), MathError>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "a Calc holds a checked result; finish it with .get()"]
pub struct Calc(Result<Fx, MathError>);

impl Calc {
    /// Wraps a checked result.
    pub const fn new(result: Result<Fx, MathError>) -> Calc {
        Calc(result)
    }

    /// The value, or the first error.
    pub const fn get(self) -> Result<Fx, MathError> {
        self.0
    }

    /// The value, discarding the error.
    pub const fn ok(self) -> Option<Fx> {
        match self.0 {
            Ok(v) => Some(v),
            Err(_) => None,
        }
    }

    /// Applies `f` to the value, keeping an earlier error.
    pub fn then(self, f: impl FnOnce(Fx) -> Result<Fx, MathError>) -> Calc {
        Calc(self.0.and_then(f))
    }

    /// The smaller value.
    pub fn min(self, other: impl Into<Calc>) -> Calc {
        self.zip(other.into(), |a, b| Ok(a.min(b)))
    }

    /// The larger value.
    pub fn max(self, other: impl Into<Calc>) -> Calc {
        self.zip(other.into(), |a, b| Ok(a.max(b)))
    }

    /// `max(lo, min(self, hi))`, as [`Fx::clamp`].
    pub fn clamp(self, lo: impl Into<Calc>, hi: impl Into<Calc>) -> Calc {
        let (lo, hi) = (lo.into(), hi.into());
        match (self.0, lo.0, hi.0) {
            (Ok(v), Ok(lo), Ok(hi)) => Calc(Ok(v.clamp(lo, hi))),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Calc(Err(e)),
        }
    }

    /// `|self|`.
    pub fn abs(self) -> Calc {
        self.then(Fx::checked_abs)
    }

    /// −1, 0 or 1.
    pub fn signum(self) -> Calc {
        self.then(|v| Ok(v.signum()))
    }

    /// Square root, rounded to nearest.
    pub fn sqrt(self) -> Calc {
        self.then(Fx::sqrt)
    }

    /// `self × num ÷ den` with a single rounding.
    pub fn mul_div(self, num: i64, den: i64) -> Calc {
        self.then(|v| v.mul_div(num, den))
    }

    fn zip(self, rhs: Calc, f: impl FnOnce(Fx, Fx) -> Result<Fx, MathError>) -> Calc {
        match (self.0, rhs.0) {
            (Ok(a), Ok(b)) => Calc(f(a, b)),
            (Err(e), _) | (_, Err(e)) => Calc(Err(e)),
        }
    }
}

impl From<Fx> for Calc {
    fn from(value: Fx) -> Calc {
        Calc(Ok(value))
    }
}

impl From<Result<Fx, MathError>> for Calc {
    fn from(result: Result<Fx, MathError>) -> Calc {
        Calc(result)
    }
}

impl From<Calc> for Result<Fx, MathError> {
    fn from(calc: Calc) -> Result<Fx, MathError> {
        calc.0
    }
}

macro_rules! operator {
    ($trait:ident, $method:ident, $checked:ident) => {
        impl $trait<Fx> for Fx {
            type Output = Calc;
            fn $method(self, rhs: Fx) -> Calc {
                Calc(self.$checked(rhs))
            }
        }
        impl $trait<Calc> for Fx {
            type Output = Calc;
            fn $method(self, rhs: Calc) -> Calc {
                Calc::from(self).zip(rhs, Fx::$checked)
            }
        }
        impl $trait<Fx> for Calc {
            type Output = Calc;
            fn $method(self, rhs: Fx) -> Calc {
                self.zip(Calc::from(rhs), Fx::$checked)
            }
        }
        impl $trait<Calc> for Calc {
            type Output = Calc;
            fn $method(self, rhs: Calc) -> Calc {
                self.zip(rhs, Fx::$checked)
            }
        }
    };
}

operator!(Add, add, checked_add);
operator!(Sub, sub, checked_sub);
operator!(Mul, mul, checked_mul);
operator!(Div, div, checked_div);

impl Neg for Fx {
    type Output = Calc;
    fn neg(self) -> Calc {
        Calc(self.checked_neg())
    }
}

impl Neg for Calc {
    type Output = Calc;
    fn neg(self) -> Calc {
        self.then(Fx::checked_neg)
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use crate::{Fx, MathError, fx};

    #[test]
    fn expressions_follow_rust_precedence_and_round_per_operation() {
        let t = fx!(0.3);
        let eased = t * t * (fx!(3) - Fx::TWO * t);
        let expected = t
            .checked_mul(t)
            .and_then(|tt| tt.checked_mul(fx!(3).checked_sub(Fx::TWO.checked_mul(t)?)?));
        assert_eq!(eased.get(), expected);
    }

    #[test]
    fn the_first_error_in_evaluation_order_wins() {
        let overflow = Fx::MAX + Fx::ONE;
        let divide = Fx::ONE / Fx::ZERO;
        assert_eq!((overflow + divide).get(), Err(MathError::Overflow));
        assert_eq!((divide + overflow).get(), Err(MathError::DivideByZero));
        assert_eq!((-Fx::MIN).get(), Err(MathError::Overflow));
        assert_eq!(
            (Fx::ONE + Fx::ONE).clamp(Fx::ZERO, overflow).get(),
            Err(MathError::Overflow)
        );
        assert_eq!(divide.min(Fx::ONE).get(), Err(MathError::DivideByZero));
        assert_eq!((Fx::NEG_ONE * Fx::ONE).sqrt().get(), Err(MathError::Domain));
    }

    #[test]
    fn helpers_match_fx_methods() {
        let x = fx!(-1.75);
        assert_eq!((x * Fx::ONE).abs().get(), Ok(fx!(1.75)));
        assert_eq!((x * Fx::ONE).signum().get(), Ok(Fx::NEG_ONE));
        assert_eq!((x * Fx::ONE).mul_div(1, 120).get(), x.mul_div(1, 120));
        assert_eq!((x * Fx::ONE).max(Fx::ZERO).get(), Ok(Fx::ZERO));
        assert_eq!((x * Fx::ONE).clamp(Fx::ONE, Fx::ZERO).get(), Ok(Fx::ONE));
    }
}
