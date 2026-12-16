//! Small CPU reference functions. These are for display and capture, never for
//! the deterministic simulation. Negative scene values are not silently crushed.
#![forbid(unsafe_code)]

pub mod difference;
pub mod output;
pub mod video;

pub type Rgb = [f64; 3];

pub fn y709([r, g, b]: Rgb) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
pub fn y2020([r, g, b]: Rgb) -> f64 {
    0.2627 * r + 0.6780 * g + 0.0593 * b
}

/// IEC 61966-2-1. The linear portion extends below zero for diagnostics.
pub fn from_srgb(x: f64) -> f64 {
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}
pub fn to_srgb(x: f64) -> f64 {
    if x <= 0.0031308 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

const M1: f64 = 2610.0 / 16384.0;
const M2: f64 = 2523.0 / 32.0;
const C1: f64 = 3424.0 / 4096.0;
const C2: f64 = 2413.0 / 128.0;
const C3: f64 = 2392.0 / 128.0;

/// BT.2100 PQ full-range component EOTF, in cd/m². Reject invalid codes,
/// including infinities, so a malformed signal never appears to pass a test.
pub fn from_pq(value: f64) -> f64 {
    if !(0.0..=1.0).contains(&value) {
        return f64::NAN;
    }
    let p = value.powf(1.0 / M2);
    10000.0 * ((p - C1).max(0.0) / (C2 - C3 * p)).powf(1.0 / M1)
}
pub fn to_pq(nits: f64) -> f64 {
    if !(0.0..=10000.0).contains(&nits) {
        return f64::NAN;
    }
    let p = (nits / 10000.0).powf(M1);
    ((C1 + C2 * p) / (1.0 + C3 * p)).powf(M2)
}

// Linear RGB matrices from chromaticities, with common D65 white.
fn transform(c: Rgb, m: [Rgb; 3]) -> Rgb {
    m.map(|row| row[0] * c[0] + row[1] * c[1] + row[2] * c[2])
}
pub fn rec709_to_2020(c: Rgb) -> Rgb {
    transform(
        c,
        [
            [0.627403895935, 0.329283038378, 0.043313065687],
            [0.069097289358, 0.919540395075, 0.011362315567],
            [0.016391438875, 0.088013307877, 0.895595253248],
        ],
    )
}
pub fn rec2020_to_709(c: Rgb) -> Rgb {
    transform(
        c,
        [
            [1.660491002108, -0.587641138789, -0.072849863319],
            [-0.124550474522, 1.132899897126, -0.008349422604],
            [-0.018150763355, -0.100578898008, 1.118729661363],
        ],
    )
}
pub fn rec2020_to_p3(c: Rgb) -> Rgb {
    transform(
        c,
        [
            [1.343578252585, -0.282179670526, -0.061398582059],
            [-0.065297452790, 1.075787915849, -0.010490463059],
            [0.002821787262, -0.019598494524, 1.016776707262],
        ],
    )
}

/// Smallest of the three named RGB triangles containing the chromaticity.
/// Brightness limits are tested separately. Include matrix round-off at primaries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Gamut {
    Rec709,
    DisplayP3,
    Rec2020,
    Outside,
}
pub fn gamut_2020(c: Rgb) -> Gamut {
    let eps = -1e-7 * c.into_iter().fold(0.0, f64::max);
    let inside = |rgb: Rgb| rgb.into_iter().all(|v| v.is_finite() && v >= eps);
    if inside(rec2020_to_709(c)) {
        Gamut::Rec709
    } else if inside(rec2020_to_p3(c)) {
        Gamut::DisplayP3
    } else if inside(c) {
        Gamut::Rec2020
    } else {
        Gamut::Outside
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pq_uses_absolute_nits_and_full_range_code_points() {
        for (nits, code) in [
            (0., 0.),
            (100., 520.),
            (203., 594.),
            (400., 668.),
            (1000., 769.),
            (4000., 923.),
            (10000., 1023.),
        ] {
            assert_eq!((to_pq(nits) * 1023.).round(), code);
            assert!((from_pq(to_pq(nits)) - nits).abs() < 1e-7);
        }
        assert!((from_pq(0.5) - 92.245708994).abs() < 1e-6);
        assert!(from_pq(-0.01).is_nan());
        assert!(to_pq(10001.).is_nan());
    }
    #[test]
    fn display_white_is_neutral_and_matrix_does_not_clip() {
        for c in [
            [1., 1., 1.],
            [0.3, 0.29, 0.9],
            [1.5, -0.2, 0.2],
            [1., 0., 0.],
        ] {
            let r = rec2020_to_709(rec709_to_2020(c));
            for i in 0..3 {
                assert!((c[i] - r[i]).abs() < 1e-8);
            }
        }
        assert_eq!(gamut_2020(rec709_to_2020([1000., 0., 0.])), Gamut::Rec709);
        assert_eq!(gamut_2020([1., 0., 0.]), Gamut::Rec2020);
        assert_eq!(gamut_2020([-0.01, 0., 0.]), Gamut::Outside);
        assert!((from_srgb(0.5) - 0.21404114).abs() < 1e-7);
        for i in 0..=255 {
            let x = f64::from(i) / 255.;
            assert!((to_srgb(from_srgb(x)) - x).abs() < 1e-13);
        }
    }
}
