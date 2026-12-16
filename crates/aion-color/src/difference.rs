//! D65 CIELAB and CIEDE2000 for matched SDR image comparisons.
//! See Sharma, Wu and Dalal (2005), DOI 10.1002/col.20070. Unit weights.
//! HDR signal checks belong in the original luminance domain.
use super::{Rgb, from_srgb};

/// Input is encoded sRGB in `[0,1]`, with the same D65 reference white for
/// both images. No D50 print conversion or automatic adaptation is applied.
pub fn lab_from_srgb(rgb: Rgb) -> [f64; 3] {
    let [r, g, b] = rgb.map(from_srgb);
    let curve = |t: f64| {
        let d = 6. / 29.;
        if t > d * d * d {
            t.cbrt()
        } else {
            t / (3. * d * d) + 4. / 29.
        }
    };
    let x = curve((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047);
    let y = curve(0.2126729 * r + 0.7151522 * g + 0.072175 * b);
    let z = curve((0.0193339 * r + 0.119192 * g + 0.9503041 * b) / 1.08883);
    [116. * y - 16., 500. * (x - y), 200. * (y - z)]
}

fn saturation(c: f64) -> f64 {
    let p = c.powi(7);
    (p / (p + 25_f64.powi(7))).sqrt()
}
fn hue(a: f64, b: f64) -> f64 {
    if a == 0. && b == 0. {
        return 0.;
    }
    b.atan2(a).to_degrees().rem_euclid(360.)
}

/// Angular quantities in degrees, including the discontinuity at 180°.
pub fn delta_e_2000([l1, a1, b1]: [f64; 3], [l2, a2, b2]: [f64; 3]) -> f64 {
    let c = (a1.hypot(b1) + a2.hypot(b2)) * 0.5;
    let k = 1. + 0.5 * (1. - saturation(c));
    let (a1, a2) = (a1 * k, a2 * k);
    let (c1, c2) = (a1.hypot(b1), a2.hypot(b2));
    let (h1, h2) = (hue(a1, b1), hue(a2, b2));
    let dl = l2 - l1;
    let dc = c2 - c1;
    let delta = h2 - h1;
    let sum = h1 + h2;
    let (dh, h) = if c1 * c2 == 0. {
        (0., sum)
    } else if delta.abs() <= 180. {
        (delta, sum * 0.5)
    } else {
        (
            delta - delta.signum() * 360.,
            (sum + if sum < 360. { 360. } else { -360. }) * 0.5,
        )
    };
    let dh = 2. * (c1 * c2).sqrt() * (dh * 0.5).to_radians().sin();
    let l = (l1 + l2) * 0.5;
    let c = (c1 + c2) * 0.5;
    let cos = |angle: f64| angle.to_radians().cos();
    let t = 1. - 0.17 * cos(h - 30.) + 0.24 * cos(2. * h) + 0.32 * cos(3. * h + 6.)
        - 0.20 * cos(4. * h - 63.);
    let sl = 1. + 0.015 * (l - 50.).powi(2) / (20. + (l - 50.).powi(2)).sqrt();
    let sc = 1. + 0.045 * c;
    let sh = 1. + 0.015 * c * t;
    let theta = 30. * (-((h - 275.) / 25.).powi(2)).exp();
    let rt = -2. * saturation(c) * (2. * theta).to_radians().sin();
    let (x, y, z) = (dl / sl, dc / sc, dh / sh);
    (x * x + y * y + z * z + rt * y * z).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_lab_pairs_and_symmetry() {
        for (a, b, expected) in [
            ([50., 2.6772, -79.7751], [50., 0., -82.7485], 2.0425),
            ([50., 3.1571, -77.2803], [50., 0., -82.7485], 2.8615),
            ([50., 0., 0.], [50., -1., 2.], 2.3669),
            ([50., 2.49, -0.001], [50., -2.49, 0.0009], 7.1792),
            ([50., 2.49, -0.001], [50., -2.49, 0.0011], 7.2195),
            (
                [60.2574, -34.0099, 36.2677],
                [60.4626, -34.1751, 39.4387],
                1.2644,
            ),
        ] {
            assert!((delta_e_2000(a, b) - expected).abs() < 0.00006);
            assert!((delta_e_2000(a, b) - delta_e_2000(b, a)).abs() < 1e-12);
        }
    }
    #[test]
    fn neutral_endpoints() {
        for (rgb, l) in [([0.; 3], 0.), ([1.; 3], 100.)] {
            let [v, a, b] = lab_from_srgb(rgb);
            assert!((v - l).abs() < 0.0001 && a.abs() < 0.0001 && b.abs() < 0.0001);
            assert_eq!(delta_e_2000([v, a, b], [v, a, b]), 0.);
        }
    }
}
