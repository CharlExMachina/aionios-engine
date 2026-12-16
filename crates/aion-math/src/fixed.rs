use core::fmt;

use serde::{Deserialize, Serialize};

use crate::MathError;
use crate::wide::{div_round, narrow, shr_round, sqrt_round};

const ONE_RAW: i64 = 1 << 32;
const ONE_WIDE: i128 = 1 << 32;

/// Signed Q32.32 fixed-point number, stored as `raw / 2^32` in an `i64`.
///
/// The range is about ±2.1 × 10⁹ with a resolution of 2⁻³² ≈ 2.33 × 10⁻¹⁰.
/// Serialized as the raw `i64`. Ordering and equality compare raw values.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Fx(i64);

impl Fx {
    /// Number of fractional bits.
    pub const FRAC_BITS: u32 = 32;
    /// 0.
    pub const ZERO: Fx = Fx(0);
    /// 1.
    pub const ONE: Fx = Fx(ONE_RAW);
    /// −1.
    pub const NEG_ONE: Fx = Fx(-ONE_RAW);
    /// 2.
    pub const TWO: Fx = Fx(2 * ONE_RAW);
    /// 0.5.
    pub const HALF: Fx = Fx(ONE_RAW / 2);
    /// The smallest positive value, 2⁻³².
    pub const EPSILON: Fx = Fx(1);
    /// The most negative value.
    pub const MIN: Fx = Fx(i64::MIN);
    /// The most positive value.
    pub const MAX: Fx = Fx(i64::MAX);

    /// Wraps a raw Q32.32 value.
    pub const fn from_raw(raw: i64) -> Fx {
        Fx(raw)
    }

    /// The raw Q32.32 value.
    pub const fn raw(self) -> i64 {
        self.0
    }

    /// An integer value. Every `i32` is representable.
    pub const fn from_int(n: i32) -> Fx {
        // |n| <= 2^31, so n * 2^32 stays within i64.
        Fx((n as i64).wrapping_mul(ONE_RAW))
    }

    /// `num / den`, rounded to nearest with ties to even.
    pub const fn from_ratio(num: i64, den: i64) -> Result<Fx, MathError> {
        // |num| * 2^32 <= 2^95 fits in i128.
        match div_round((num as i128).wrapping_mul(ONE_WIDE), den as i128) {
            Ok(q) => from_wide(q),
            Err(e) => Err(e),
        }
    }

    /// `milli / 1000`, rounded to nearest with ties to even.
    pub const fn from_milli(milli: i64) -> Result<Fx, MathError> {
        Fx::from_ratio(milli, 1000)
    }

    /// A decimal literal such as `"0.2387"`, `"-1.064"` or `"1e-6"`, rounded once
    /// to nearest with ties to even. Underscores are ignored.
    ///
    /// Intended for constants: inside a `const` item or the [`fx!`](crate::fx)
    /// macro an invalid or out-of-range literal is a compile error. Called at
    /// run time it panics on such input; use [`Fx::parse`] for untrusted text.
    pub const fn lit(text: &str) -> Fx {
        match Fx::parse(text) {
            Ok(value) => value,
            Err(_) => panic!("invalid or out-of-range Q32.32 literal"),
        }
    }

    /// Parses a decimal literal (see [`Fx::lit`]) without panicking.
    ///
    /// Accepts an optional sign, up to 27 significant digits, an optional
    /// fraction and an optional exponent of up to three digits. A value more
    /// than 38 decimal places below one rounds to zero.
    pub const fn parse(text: &str) -> Result<Fx, MathError> {
        match parse_decimal(text.as_bytes()) {
            Ok(raw) => Ok(Fx(raw)),
            Err(e) => Err(e),
        }
    }

    /// `self + rhs`, exact.
    pub const fn checked_add(self, rhs: Fx) -> Result<Fx, MathError> {
        match self.0.checked_add(rhs.0) {
            Some(raw) => Ok(Fx(raw)),
            None => Err(MathError::Overflow),
        }
    }

    /// `self - rhs`, exact.
    pub const fn checked_sub(self, rhs: Fx) -> Result<Fx, MathError> {
        match self.0.checked_sub(rhs.0) {
            Some(raw) => Ok(Fx(raw)),
            None => Err(MathError::Overflow),
        }
    }

    /// `self × rhs`, computed exactly in 128 bits and rounded once.
    pub const fn checked_mul(self, rhs: Fx) -> Result<Fx, MathError> {
        // |a × b| <= 2^126 is exact in i128.
        let product = (self.0 as i128).wrapping_mul(rhs.0 as i128);
        match shr_round(product, Fx::FRAC_BITS) {
            Ok(q) => from_wide(q),
            Err(e) => Err(e),
        }
    }

    /// `self ÷ rhs`, computed exactly in 128 bits and rounded once.
    pub const fn checked_div(self, rhs: Fx) -> Result<Fx, MathError> {
        // |a| × 2^32 <= 2^95 is exact in i128.
        match div_round((self.0 as i128).wrapping_mul(ONE_WIDE), rhs.0 as i128) {
            Ok(q) => from_wide(q),
            Err(e) => Err(e),
        }
    }

    /// `self × num ÷ den` with a single rounding, for exact rational scaling
    /// such as `÷ 120` or `× 40 ÷ 11`.
    pub const fn mul_div(self, num: i64, den: i64) -> Result<Fx, MathError> {
        // |raw × num| <= 2^126 is exact in i128.
        match div_round((self.0 as i128).wrapping_mul(num as i128), den as i128) {
            Ok(q) => from_wide(q),
            Err(e) => Err(e),
        }
    }

    /// `−self`. Fails only for [`Fx::MIN`].
    pub const fn checked_neg(self) -> Result<Fx, MathError> {
        match self.0.checked_neg() {
            Some(raw) => Ok(Fx(raw)),
            None => Err(MathError::Overflow),
        }
    }

    /// `|self|`. Fails only for [`Fx::MIN`].
    pub const fn checked_abs(self) -> Result<Fx, MathError> {
        match self.0.checked_abs() {
            Some(raw) => Ok(Fx(raw)),
            None => Err(MathError::Overflow),
        }
    }

    /// Square root, rounded to nearest. Negative input is a domain error.
    pub const fn sqrt(self) -> Result<Fx, MathError> {
        if self.0 < 0 {
            return Err(MathError::Domain);
        }
        // sqrt(raw / 2^32) × 2^32 = sqrt(raw × 2^32); raw × 2^32 < 2^95.
        let root = sqrt_round((self.0 as u128).wrapping_mul(ONE_WIDE as u128));
        // root <= 2^47.5, always representable.
        Ok(Fx(root as i64))
    }

    /// `sqrt(a² + b²)` from the exact 128-bit sum of squares, rounded once.
    pub const fn hypot(a: Fx, b: Fx) -> Result<Fx, MathError> {
        // Each square is at most 2^126, so the sum fits in u128.
        match a.square_wide().checked_add(b.square_wide()) {
            Some(sum) => from_unsigned(sqrt_round(sum)),
            None => Err(MathError::Overflow),
        }
    }

    /// The exact square in Q64.64 (`raw²`), for comparing magnitudes without
    /// a square root.
    pub const fn square_wide(self) -> u128 {
        let m = self.0.unsigned_abs() as u128;
        // m <= 2^63, so m² <= 2^126.
        m.wrapping_mul(m)
    }

    /// −1, 0 or 1.
    pub const fn signum(self) -> Fx {
        if self.0 > 0 {
            Fx::ONE
        } else if self.0 < 0 {
            Fx::NEG_ONE
        } else {
            Fx::ZERO
        }
    }

    /// The smaller value.
    pub const fn min(self, other: Fx) -> Fx {
        if other.0 < self.0 { other } else { self }
    }

    /// The larger value.
    pub const fn max(self, other: Fx) -> Fx {
        if other.0 > self.0 { other } else { self }
    }

    /// `max(lo, min(self, hi))`. Never panics: when `lo > hi` the result is `lo`.
    pub const fn clamp(self, lo: Fx, hi: Fx) -> Fx {
        self.min(hi).max(lo)
    }

    /// True when below zero.
    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    /// True when above zero.
    pub const fn is_positive(self) -> bool {
        self.0 > 0
    }

    /// Converts for presentation only. Never feed the result back into
    /// authoritative state.
    pub fn to_f64(self) -> f64 {
        self.0 as f64 / ONE_RAW as f64
    }
}

impl fmt::Debug for Fx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fx({:?})", self.to_f64())
    }
}

impl fmt::Display for Fx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.to_f64(), f)
    }
}

const fn from_wide(q: i128) -> Result<Fx, MathError> {
    match narrow(q) {
        Ok(raw) => Ok(Fx(raw)),
        Err(e) => Err(e),
    }
}

const fn from_unsigned(q: u128) -> Result<Fx, MathError> {
    if q > i64::MAX as u128 {
        Err(MathError::Overflow)
    } else {
        Ok(Fx(q as i64))
    }
}

const MAX_DIGITS: u32 = 27;
const MAX_POWER: u32 = 38;

/// Parses `[+-]digits[.digits][(e|E)[+-]digits]` into a rounded raw value.
// Index arithmetic stays below the slice length, which is at most isize::MAX.
#[allow(clippy::arithmetic_side_effects)]
const fn parse_decimal(b: &[u8]) -> Result<i64, MathError> {
    let len = b.len();
    let mut i = 0;
    let mut negative = false;
    if len > 0 && (b[0] == b'-' || b[0] == b'+') {
        negative = b[0] == b'-';
        i = 1;
    }
    let mut mantissa: i128 = 0;
    let mut digits: u32 = 0;
    let mut significant: u32 = 0;
    let mut scale: u32 = 0;
    let mut point = false;
    while i < len {
        let c = b[i];
        if c.is_ascii_digit() {
            let digit = (c - b'0') as i128;
            // Leading zeros do not grow the mantissa and are not capped.
            if mantissa != 0 || digit != 0 {
                if significant == MAX_DIGITS {
                    return Err(MathError::Overflow);
                }
                mantissa = mantissa * 10 + digit;
                significant += 1;
            }
            digits += 1;
            if point {
                scale += 1;
            }
        } else if c == b'.' && !point {
            point = true;
        } else if c == b'_' {
            // Digit separator.
        } else if c == b'e' || c == b'E' {
            break;
        } else {
            return Err(MathError::Domain);
        }
        i += 1;
    }
    if digits == 0 {
        return Err(MathError::Domain);
    }
    let mut exponent: i32 = 0;
    if i < len {
        i += 1;
        let mut exp_negative = false;
        if i < len && (b[i] == b'-' || b[i] == b'+') {
            exp_negative = b[i] == b'-';
            i += 1;
        }
        let mut exp_digits = 0;
        while i < len {
            let c = b[i];
            if !c.is_ascii_digit() || exp_digits == 3 {
                return Err(MathError::Domain);
            }
            exponent = exponent * 10 + (c - b'0') as i32;
            exp_digits += 1;
            i += 1;
        }
        if exp_digits == 0 {
            return Err(MathError::Domain);
        }
        if exp_negative {
            exponent = -exponent;
        }
    }
    if negative {
        mantissa = -mantissa;
    }
    // mantissa < 10^27 < 2^90, so mantissa × 2^32 < 2^122.
    let scaled = mantissa * ONE_WIDE;
    let power = exponent - scale as i32;
    let raw = if power >= 0 {
        if power as u32 > MAX_POWER {
            return Err(MathError::Overflow);
        }
        let mut value = scaled;
        let mut k = 0;
        while k < power {
            value = match value.checked_mul(10) {
                Some(v) => v,
                None => return Err(MathError::Overflow),
            };
            k += 1;
        }
        value
    } else {
        let depth = (-power) as u32;
        if depth > MAX_POWER {
            // Far below the resolution: rounds to zero.
            0
        } else {
            match div_round(scaled, 10_i128.pow(depth)) {
                Ok(v) => v,
                Err(e) => return Err(e),
            }
        }
    };
    narrow(raw)
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;

    const fn raw(text: &str) -> i64 {
        Fx::lit(text).raw()
    }

    #[test]
    fn literals_round_once_to_nearest_even() {
        assert_eq!(raw("1"), 1 << 32);
        assert_eq!(raw("-1"), -(1 << 32));
        assert_eq!(raw("0.5"), 1 << 31);
        assert_eq!(raw("+0.25"), 1 << 30);
        assert_eq!(raw("2.82"), (2.82_f64 * 4294967296.0).round() as i64);
        assert_eq!(raw("0.2387"), 1_025_208_694); // 0.2387 × 2^32 = 1025208693.5552
        assert_eq!(raw("-0.2387"), -1_025_208_694);
        assert_eq!(raw("1e-6"), 4295);
        assert_eq!(raw("1E+2"), 100 << 32);
        assert_eq!(raw("12_500e-4"), raw("1.25"));
        // Exactly half of the resolution ties to even (zero), symmetrically.
        assert_eq!(raw("0.00000000011641532182693481445312500"), 0);
        assert_eq!(raw("-0.00000000011641532182693481445312500"), 0);
        // Three halves of the resolution round up to two.
        assert_eq!(raw("0.00000000034924596548080444335937500"), 2);
        assert_eq!(raw("-0.00000000034924596548080444335937500"), -2);
        assert_eq!(raw("1e-60"), 0);
    }

    #[test]
    fn malformed_literals_are_rejected() {
        for text in [
            "", "-", ".", "1.2.3", "1e", "1e+", "0x10", "1f", "1e1000", "9e30",
        ] {
            assert!(Fx::parse(text).is_err(), "{text}");
        }
        assert_eq!(Fx::parse("2147483647.9999999997"), Ok(Fx::MAX));
        assert_eq!(Fx::parse("2147483648"), Err(MathError::Overflow));
        assert_eq!(Fx::parse("-2147483648"), Ok(Fx::MIN));
    }

    #[test]
    fn multiplication_and_division_round_half_even() {
        let e = Fx::EPSILON;
        // 1.5 ulp × 0.5 = 0.75 ulp → 1; 1 ulp × 0.5 = 0.5 ulp → 0 (even).
        assert_eq!(Fx::from_raw(3).checked_mul(Fx::HALF), Ok(Fx::from_raw(2)));
        assert_eq!(e.checked_mul(Fx::HALF), Ok(Fx::ZERO));
        assert_eq!(Fx::from_raw(-1).checked_mul(Fx::HALF), Ok(Fx::ZERO));
        assert_eq!(Fx::from_raw(-3).checked_mul(Fx::HALF), Ok(Fx::from_raw(-2)));
        assert_eq!(
            Fx::ONE.checked_div(Fx::from_int(3)),
            Ok(Fx::from_raw(1_431_655_765))
        );
        assert_eq!(
            Fx::NEG_ONE.checked_div(Fx::from_int(3)),
            Ok(Fx::from_raw(-1_431_655_765))
        );
        assert_eq!(Fx::from_int(7).mul_div(1, 120), Fx::from_ratio(7, 120));
        assert_eq!(Fx::ONE.checked_div(Fx::ZERO), Err(MathError::DivideByZero));
        assert_eq!(Fx::MAX.checked_mul(Fx::TWO), Err(MathError::Overflow));
        assert_eq!(Fx::MAX.checked_add(e), Err(MathError::Overflow));
        assert_eq!(Fx::MIN.checked_neg(), Err(MathError::Overflow));
        assert_eq!(Fx::MIN.checked_abs(), Err(MathError::Overflow));
    }

    #[test]
    fn operations_are_symmetric_about_zero() {
        // −x mirrors x. Only Fx::MIN = −2^31 lacks a positive counterpart.
        let mirrored =
            |negative: Result<Fx, MathError>, positive: Result<Fx, MathError>| match positive {
                Ok(p) => negative == p.checked_neg(),
                Err(_) => negative.is_err() || negative == Ok(Fx::MIN),
            };
        let samples = [
            1_i64,
            2,
            3,
            7,
            1 << 31,
            3 << 31,
            123_456_789_012,
            9_876_543_210,
        ];
        let mut quotients = 0;
        for &a in &samples {
            for &b in &samples {
                let (pa, pb) = (Fx::from_raw(a), Fx::from_raw(b));
                let (na, nb) = (Fx::from_raw(-a), Fx::from_raw(-b));
                let mul = pa.checked_mul(pb);
                assert!(mirrored(na.checked_mul(pb), mul), "{a} × {b}");
                assert_eq!(na.checked_mul(nb), mul);
                // Large ÷ tiny overflows; the overflow is symmetric too.
                let div = pa.checked_div(pb);
                quotients += i32::from(div.is_ok());
                assert!(mirrored(na.checked_div(pb), div), "{a} ÷ {b}");
                assert!(mirrored(pa.checked_div(nb), div), "{a} ÷ −{b}");
                assert_eq!(na.checked_div(nb), div);
                assert_eq!(pa.mul_div(-7, 3), na.mul_div(7, 3));
            }
        }
        assert!(quotients > 40);
        assert_eq!(Fx::HALF.checked_div(Fx::EPSILON), Err(MathError::Overflow));
        assert_eq!(
            Fx::HALF.checked_neg().unwrap().checked_div(Fx::EPSILON),
            Ok(Fx::MIN)
        );
    }

    #[test]
    fn roots_are_correctly_rounded() {
        assert_eq!(Fx::from_int(4).sqrt(), Ok(Fx::TWO));
        assert_eq!(Fx::ZERO.sqrt(), Ok(Fx::ZERO));
        assert_eq!(Fx::NEG_ONE.sqrt(), Err(MathError::Domain));
        assert_eq!(Fx::TWO.sqrt().unwrap().raw(), 6_074_001_000); // √2 × 2^32 = 6074000999.95
        assert_eq!(
            Fx::hypot(Fx::from_int(3), Fx::from_int(-4)),
            Ok(Fx::from_int(5))
        );
        assert_eq!(Fx::hypot(Fx::MAX, Fx::MAX), Err(MathError::Overflow));
        for raw in [
            1_i64,
            2,
            3,
            1000,
            1 << 20,
            123_456_789,
            98_765_432_109,
            i64::MAX,
        ] {
            let root = Fx::from_raw(raw).sqrt().unwrap().raw() as i128;
            let target = raw as i128 * (1 << 32);
            // root is the nearest integer to sqrt(target).
            assert!((2 * root - 1) * (2 * root - 1) <= 4 * target, "{raw}");
            assert!(4 * target < (2 * root + 1) * (2 * root + 1), "{raw}");
        }
    }

    #[test]
    fn clamp_matches_max_of_min() {
        let (a, b) = (Fx::from_int(1), Fx::from_int(2));
        assert_eq!(Fx::ZERO.clamp(a, b), a);
        assert_eq!(Fx::from_int(3).clamp(a, b), b);
        assert_eq!(Fx::from_int(3).clamp(b, a), b);
        assert_eq!(Fx::ZERO.clamp(b, a), b);
        assert_eq!(Fx::from_int(-5).signum(), Fx::NEG_ONE);
        assert_eq!(Fx::ZERO.signum(), Fx::ZERO);
    }

    #[test]
    fn presentation_conversion_is_exact_for_moderate_values() {
        assert_eq!(Fx::lit("0.5").to_f64(), 0.5);
        assert_eq!(Fx::from_raw(1).to_f64(), 1.0 / 4294967296.0);
        assert_eq!(format!("{:?}", Fx::lit("-1.25")), "Fx(-1.25)");
        assert_eq!(format!("{}", Fx::lit("2.5")), "2.5");
    }
}
