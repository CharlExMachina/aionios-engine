//! Reference output transform for extended, linear Rec.709 with D65 white.
//! Keep display negotiation in the platform host. An intermediate texture or
//! an adapter advertising float support alone says nothing about a display.
use super::{Rgb, rec709_to_2020, to_pq, to_srgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// Encoded sRGB. Use a plain UNORM attachment to avoid a second encode.
    Srgb,
    /// Full-range PQ with Rec.2020 primaries.
    Pq2020,
    /// Linear Rec.709. 1.0 represents 80 cd/m².
    ScRgb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    signal: Signal,
    paper: f64,
    peak: f64,
}

/// An observation for a single output surface, invalidated on display,
/// color-space, OS HDR or device changes. Configuring is not verification.
#[derive(Clone, Copy, Debug)]
pub struct OutputProbe {
    pub signal: Signal,
    pub configured: bool,
    pub verified: bool,
    pub peak_nits: f64,
}

impl View {
    /// Preserve the approved SDR code values through unity. The corresponding
    /// nits are unknown, so both levels here are relative.
    pub const SDR: Self = Self {
        signal: Signal::Srgb,
        paper: 1.,
        peak: 1.,
    };

    /// Request an explicit offscreen reference. Validate again after narrowing
    /// values for GPU uniforms so the shoulder cannot have a zero denominator.
    pub fn hdr(signal: Signal, paper: f64, peak: f64) -> Option<Self> {
        if signal == Signal::Srgb
            || !paper.is_finite()
            || !peak.is_finite()
            || paper < 1.
            || peak > 10_000.
            || peak as f32 <= paper as f32
        {
            return None;
        }
        Some(Self {
            signal,
            paper,
            peak,
        })
    }
    /// Prefer the host's first verified HDR path with usable headroom.
    /// Graphics quality tiers, frame rate and simulation are independent.
    pub fn select(paper: f64, outputs: &[OutputProbe]) -> Self {
        outputs
            .iter()
            .filter(|p| p.configured && p.verified)
            .find_map(|p| Self::hdr(p.signal, paper, p.peak_nits))
            .unwrap_or(Self::SDR)
    }
    pub const fn signal(self) -> Signal {
        self.signal
    }
    pub const fn paper(self) -> f64 {
        self.paper
    }
    pub const fn peak(self) -> f64 {
        self.peak
    }

    /// Reference transform for a *paint-calibrated* input. Preserve midtones
    /// and share one highlight gain among channels. This avoids shifting
    /// hue when one primary reaches the knee before the others.
    pub fn encode(self, rgb: Rgb) -> Rgb {
        if rgb.iter().any(|v| !v.is_finite()) {
            return [f64::NAN; 3];
        }
        if self.signal == Signal::Srgb {
            return rgb.map(|x| to_srgb(x.clamp(0., 1.)));
        }
        let high = rgb.into_iter().fold(1., f64::max);
        let excess = high - 1.;
        let range = self.peak / self.paper - 1.;
        let mapped = 1. + range * (excess / (excess + range));
        let nits = rgb.map(|x| x * (mapped / high) * self.paper);
        match self.signal {
            Signal::ScRgb => nits.map(|v| v / 80.),
            Signal::Pq2020 => rec709_to_2020(nits).map(|v| to_pq(v.clamp(0., self.peak))),
            Signal::Srgb => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{from_pq, rec2020_to_709};
    #[test]
    fn no_unverified_signal_or_collapsed_shoulder() {
        let mut probe = OutputProbe {
            signal: Signal::Pq2020,
            configured: true,
            verified: false,
            peak_nits: 1000.,
        };
        assert_eq!(View::select(203., &[]), View::SDR);
        assert_eq!(View::select(203., &[probe]), View::SDR);
        probe.verified = true;
        assert_eq!(View::select(203., &[probe]).signal(), Signal::Pq2020);
        probe.configured = false;
        assert_eq!(View::select(203., &[probe]), View::SDR);
        for broken in [0., 203., 203.000_000_1, 10_001., f64::NAN, f64::INFINITY] {
            let p = OutputProbe {
                configured: true,
                peak_nits: broken,
                ..probe
            };
            assert_eq!(View::select(203., &[p]), View::SDR);
        }
    }
    #[test]
    fn ramp_and_chromatic_patches_obey_output_contract() {
        let pq = View::hdr(Signal::Pq2020, 203., 1000.).unwrap();
        let sc = View::hdr(Signal::ScRgb, 203., 1000.).unwrap();
        let mut previous = -1.;
        for i in 0..=16_384 {
            let f = i as f64 / 256.;
            let rgb = [f, 0.42 * f, 0.125 * f];
            let a = rec2020_to_709(pq.encode(rgb).map(from_pq));
            let b = sc.encode(rgb).map(|v| 80. * v);
            assert!(a[0] > previous && a[0] <= 1000.);
            for k in 0..3 {
                assert!((a[k] - b[k]).abs() < 2e-8);
                if f <= 1. {
                    assert!((a[k] - rgb[k] * 203.).abs() < 2e-8);
                }
            }
            assert!((a[1] - 0.42 * a[0]).abs() < 2e-8);
            previous = a[0];
        }
        assert_eq!(sc.encode([1.; 3]), [203. / 80.; 3]);
        assert!(sc.encode([-0.1, 0.35, 0.6])[0] < 0.);
        assert!(View::SDR.encode([f64::INFINITY; 3])[0].is_nan());
    }
}
