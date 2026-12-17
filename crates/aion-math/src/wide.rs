use crate::MathError;

pub const fn div_round(n: i128, d: i128) -> Result<i128, MathError> {
    if d == 0 {
        return Err(MathError::DivideByZero);
    }
    let negative = (n < 0) != (d < 0);
    let numerator = n.unsigned_abs();
    let divisor = d.unsigned_abs();
    let Some(quotient) = numerator.checked_div(divisor) else {
        return Err(MathError::DivideByZero);
    };
    let Some(remainder) = numerator.checked_rem(divisor) else {
        return Err(MathError::DivideByZero);
    };
    let Some(twice) = remainder.checked_mul(2) else {
        return Err(MathError::Overflow);
    };
    let round_up = twice > divisor || (twice == divisor && quotient & 1 == 1);
    let magnitude = if round_up {
        match quotient.checked_add(1) {
            Some(q) => q,
            None => return Err(MathError::Overflow),
        }
    } else {
        quotient
    };
    signed(magnitude, negative)
}

pub const fn div_round_u128(n: u128, d: u128) -> Result<u128, MathError> {
    let Some(quotient) = n.checked_div(d) else {
        return Err(MathError::DivideByZero);
    };
    let Some(remainder) = n.checked_rem(d) else {
        return Err(MathError::DivideByZero);
    };
    let Some(rest) = d.checked_sub(remainder) else {
        return Err(MathError::Overflow);
    };
    let round_up = remainder > rest || (remainder == rest && quotient & 1 == 1);
    if round_up {
        match quotient.checked_add(1) {
            Some(q) => Ok(q),
            None => Err(MathError::Overflow),
        }
    } else {
        Ok(quotient)
    }
}

pub const fn shr_round(n: i128, bits: u32) -> Result<i128, MathError> {
    if bits == 0 || bits > 126 {
        return Err(MathError::Domain);
    }
    let (Some(floor), Some(unit), Some(half)) = (
        n.checked_shr(bits),
        1_i128.checked_shl(bits),
        1_i128.checked_shl(bits.wrapping_sub(1)),
    ) else {
        return Err(MathError::Domain);
    };
    let remainder = n & unit.wrapping_sub(1);
    let round_up = remainder > half || (remainder == half && floor & 1 == 1);
    if round_up {
        match floor.checked_add(1) {
            Some(q) => Ok(q),
            None => Err(MathError::Overflow),
        }
    } else {
        Ok(floor)
    }
}

pub const fn sqrt_round(n: u128) -> u128 {
    let root = n.isqrt();
    let square = root.wrapping_mul(root);
    let excess = n.wrapping_sub(square);
    if excess > root {
        root.wrapping_add(1)
    } else {
        root
    }
}

pub const fn narrow(n: i128) -> Result<i64, MathError> {
    if n < i64::MIN as i128 || n > i64::MAX as i128 {
        Err(MathError::Overflow)
    } else {
        Ok(n as i64)
    }
}

const fn signed(magnitude: u128, negative: bool) -> Result<i128, MathError> {
    if negative {
        if magnitude > (i128::MAX as u128).wrapping_add(1) {
            Err(MathError::Overflow)
        } else {
            Ok((magnitude as i128).wrapping_neg())
        }
    } else if magnitude > i128::MAX as u128 {
        Err(MathError::Overflow)
    } else {
        Ok(magnitude as i128)
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;

    #[test]
    fn halves_round_to_even_symmetrically() {
        for (n, d, q) in [
            (1, 2, 0),
            (3, 2, 2),
            (5, 2, 2),
            (7, 2, 4),
            (-1, 2, 0),
            (-3, 2, -2),
            (-5, 2, -2),
            (5, -2, -2),
            (-5, -2, 2),
            (7, 3, 2),
            (8, 3, 3),
            (-8, 3, -3),
            (0, 9, 0),
        ] {
            assert_eq!(div_round(n, d), Ok(q), "{n}/{d}");
        }
    }

    #[test]
    fn shift_matches_division() {
        for n in -4100_i128..4100 {
            for bits in 1..6 {
                assert_eq!(shr_round(n, bits), div_round(n, 1 << bits), "{n} >> {bits}");
            }
        }
        assert_eq!(shr_round(3 << 31, 32), Ok(2));
        assert_eq!(shr_round(-(3 << 31), 32), Ok(-2));
        assert_eq!(shr_round(1 << 31, 32), Ok(0));
        assert_eq!(shr_round(-(1 << 31), 32), Ok(0));
        assert_eq!(shr_round(1, 0), Err(MathError::Domain));
    }

    #[test]
    fn unsigned_division_rounds_half_even() {
        assert_eq!(div_round_u128(5, 2), Ok(2));
        assert_eq!(div_round_u128(7, 2), Ok(4));
        assert_eq!(div_round_u128(u128::MAX, u128::MAX), Ok(1));
        assert_eq!(div_round_u128(u128::MAX, 2), Ok(1 << 127));
        assert_eq!(div_round_u128(1, 0), Err(MathError::DivideByZero));
    }

    #[test]
    fn division_failures_are_reported() {
        assert_eq!(div_round(1, 0), Err(MathError::DivideByZero));
        assert_eq!(div_round(i128::MIN, -1), Err(MathError::Overflow));
        assert_eq!(div_round(i128::MIN, 1), Ok(i128::MIN));
        assert_eq!(div_round(i128::MAX, 1), Ok(i128::MAX));
        assert_eq!(narrow(i64::MAX as i128 + 1), Err(MathError::Overflow));
        assert_eq!(narrow(i64::MIN as i128), Ok(i64::MIN));
    }

    #[test]
    fn square_roots_round_to_nearest() {
        for n in 0_u128..20_000 {
            let r = sqrt_round(n);
            let exact = (n as f64).sqrt();
            assert!((r as f64 - exact).abs() <= 0.5, "{n}");
        }
        assert_eq!(sqrt_round(u128::MAX), 1 << 64);
        assert_eq!(sqrt_round((1 << 64) - 1), 1 << 32);
    }
}
