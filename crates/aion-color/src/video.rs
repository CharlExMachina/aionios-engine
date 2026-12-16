//! BT.2100 non-constant-luminance Y'CbCr. Ten-bit limited range, D65.
//! The mastering target is a creative choice, independent of display brightness.
use crate::{
    Rgb, from_pq,
    output::{Signal, View},
};

pub const REFERENCE_WHITE: f64 = 203.;
pub const MASTER_PEAK: f64 = 1000.;

/// Relative linear Rec.709 to display-referred PQ codes. Quantize after
/// averaging the nonlinear chroma over a 2x2 cell for centered 4:2:0.
pub fn pq_codes(rgb: Rgb) -> Rgb {
    let [r, g, b] = View::hdr(Signal::Pq2020, REFERENCE_WHITE, MASTER_PEAK)
        .unwrap()
        .encode(rgb);
    let y = 0.2627 * r + 0.6780 * g + 0.0593 * b;
    [
        64. + 876. * y,
        512. + 448. * (b - y) / (1. - 0.0593),
        512. + 448. * (r - y) / (1. - 0.2627),
    ]
}

pub fn pq_rgb([y, cb, cr]: Rgb) -> Rgb {
    let y = (y - 64.) / 876.;
    let b = y + (cb - 512.) * ((1. - 0.0593) / 448.);
    let r = y + (cr - 512.) * ((1. - 0.2627) / 448.);
    [r, (y - 0.2627 * r - 0.0593 * b) / 0.6780, b]
}

/// Decode YUV codes to absolute linear Rec.2020 in cd/m². Legal-range PQ can
/// still overshoot at chroma edges. Keep those values in the diagnostic range.
pub fn decode(codes: [u16; 3]) -> Rgb {
    pq_rgb(codes.map(f64::from)).map(|c| from_pq(c.clamp(0., 1.)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::to_pq;
    #[test]
    fn linear_white_and_absolute_ramp() {
        for (n, code) in [
            (0., 64),
            (100., 509),
            (203., 573),
            (1000., 723),
            (10000., 940),
        ] {
            assert_eq!((64. + 876. * to_pq(n)).round() as u16, code);
            assert!((decode([code, 512, 512])[1] - n).abs() <= (n * 0.006_f64).max(0.01))
        }
        assert_eq!(pq_codes([1.; 3]).map(|v| v.round() as u16), [573, 512, 512]);
        for rgb in [[1., 0., 0.], [0.1, 0.3, 5.], [0., 0.6, 0.], [2.5, 1., 0.3]] {
            let pq = pq_rgb(pq_codes(rgb));
            let expected = View::hdr(Signal::Pq2020, REFERENCE_WHITE, MASTER_PEAK)
                .unwrap()
                .encode(rgb);
            for (a, b) in pq.into_iter().zip(expected) {
                assert!((a - b).abs() < 1e-10);
            }
        }
    }
}
