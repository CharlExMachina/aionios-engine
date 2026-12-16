//! Display-signal negotiation for one surface. HDR is the first choice:
//! an RGBA16F drawable in extended linear sRGB with `CAMetalLayer` EDR.
//! Every reason for not using it is recorded, and the outcome is only an
//! observation for this surface, screen and OS setting. Re-run it whenever
//! the window changes screens or the reported headroom changes.
//!
//! The selection rule itself (paper on reference white, shoulder to
//! `min(headroom, peak / paper)`, the 1.001 headroom threshold) is shared
//! with every backend in [`aion_present::hdr`].
use aion_color::output::{Signal as ColorSignal, View};
use aion_present::hdr::{self, Decline, Encoding, OutputReport};
use aion_present::verify::Reference;
use wgpu as gpu;

pub use aion_present::hdr::Preferences;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// RGBA16F, `kCGColorSpaceExtendedLinearSRGB`, EDR on. 1.0 is SDR
    /// (reference) white; the OS maps values above 1 into the live headroom.
    Edr,
    /// 8-bit sRGB-encoded drawable. Paint values pass through unchanged.
    Sdr,
}
impl Signal {
    pub fn name(self) -> &'static str {
        match self {
            Self::Edr => "edr-extended-linear-srgb",
            Self::Sdr => "sdr-srgb",
        }
    }
    /// The API-neutral encoding this signal writes.
    pub const fn encoding(self) -> Encoding {
        match self {
            Self::Edr => Encoding::ExtendedLinear,
            Self::Sdr => Encoding::Sdr,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Headroom {
    pub current: Option<f32>,
    pub potential: Option<f32>,
    pub reference: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct Output {
    pub signal: Signal,
    pub format: gpu::TextureFormat,
    pub color_space: gpu::SurfaceColorSpace,
    pub headroom: Headroom,
    /// Peak relative to reference white used for the highlight shoulder.
    /// Exactly 1 for SDR.
    pub peak_relative: f64,
    /// Same math as the offscreen PQ / scRGB outputs. The EDR signal is
    /// `view.encode(c) * 80 / paper` (scRGB rescaled to relative white).
    pub view: View,
    /// Why EDR was declined, or notes about the accepted configuration.
    pub reasons: Vec<String>,
    /// The drawable can be read back to check the transmitted signal.
    pub readable: bool,
    pub present_mode: gpu::PresentMode,
}

impl Output {
    /// CPU reference for one pixel of relative linear Rec.709 paint light.
    /// The result is exactly what the present pass must write to the drawable
    /// (before the drawable format's quantisation).
    pub fn reference(&self, rgb: [f64; 3]) -> [f64; 3] {
        self.target().encode(rgb)
    }

    /// The API-neutral transform the present pass must apply, for
    /// [`aion_present::verify`].
    ///
    /// SDR always uses [`Reference::SDR`]; EDR uses [`Reference::from_view`]
    /// on `view`, so the encoding follows the view (an scRGB view, as
    /// [`negotiate`] produces, gives extended linear output).
    pub fn target(&self) -> Reference {
        match self.signal {
            Signal::Sdr => Reference::SDR,
            Signal::Edr => Reference::from_view(self.view),
        }
    }

    /// The API-neutral output report. EDR reports a headroom ratio (the
    /// potential headroom), not luminances.
    pub fn report(&self) -> OutputReport {
        let hdr = self.signal == Signal::Edr;
        OutputReport {
            output: None,
            signal: self.signal.encoding(),
            reference_nits: None,
            target_peak_nits: None,
            headroom: self.headroom.potential.map(f64::from),
            paper_nits: if hdr { self.view.paper() } else { 1. },
            peak_relative: self.peak_relative,
            reasons: self.reasons.clone(),
        }
    }
}

fn headroom(info: &gpu::DisplayHdrInfo) -> Headroom {
    info.headroom
        .map(|h| Headroom {
            current: h.current,
            potential: h.potential,
            reference: h.reference,
        })
        .unwrap_or_default()
}

/// Choose the drawable configuration for `surface` on `adapter`.
pub fn negotiate(surface: &gpu::Surface<'_>, adapter: &gpu::Adapter, prefs: Preferences) -> Output {
    let caps = surface.get_capabilities(adapter);
    let hdr_info = surface.display_hdr_info(adapter);
    let room = headroom(&hdr_info);
    let mut reasons = Vec::new();
    let readable = caps.usages.contains(gpu::TextureUsages::COPY_SRC);
    let present_mode = if caps.present_modes.contains(&gpu::PresentMode::Fifo) {
        gpu::PresentMode::Fifo
    } else {
        caps.present_modes[0]
    };
    let float = caps.format_capabilities.iter().find(|f| {
        f.format == gpu::TextureFormat::Rgba16Float
            && f.color_spaces
                .contains(gpu::SurfaceColorSpaces::EXTENDED_SRGB_LINEAR)
    });
    let potential = room.potential.map(f64::from);
    if !prefs.hdr {
        reasons.push("HDR disabled by option".into());
    } else if float.is_none() {
        reasons.push("surface offers no RGBA16F extended linear sRGB drawable".into());
    } else {
        // EDR keeps paper at the requested level; the OS rescales relative
        // values onto the screen's reference white.
        match hdr::select(&prefs, potential, ColorSignal::ScRgb, prefs.paper_nits) {
            Err(Decline::Unknown) => reasons.push("display reports no EDR headroom".into()),
            Err(Decline::NoHeadroom(p)) => reasons.push(format!(
                "display headroom {p:.3}x: this screen cannot show values above reference white"
            )),
            Err(Decline::InvalidLevels) => reasons.push("invalid paper/peak configuration".into()),
            Ok(hdr::Selection {
                peak_relative,
                view,
                ..
            }) => {
                let p = potential.unwrap_or(f64::NAN);
                reasons.push(format!(
                    "EDR potential {p:.3}x, current {}, shoulder to {peak_relative:.3}x of {:.0} cd/m² white",
                    room.current
                        .map_or("unknown".into(), |c| format!("{c:.3}x")),
                    prefs.paper_nits
                ));
                return Output {
                    signal: Signal::Edr,
                    format: gpu::TextureFormat::Rgba16Float,
                    color_space: gpu::SurfaceColorSpace::ExtendedSrgbLinear,
                    headroom: room,
                    peak_relative,
                    view,
                    reasons,
                    readable,
                    present_mode,
                };
            }
        }
    }
    let format = [
        gpu::TextureFormat::Bgra8Unorm,
        gpu::TextureFormat::Rgba8Unorm,
    ]
    .into_iter()
    .find(|f| {
        caps.format_capabilities
            .iter()
            .any(|c| c.format == *f && c.color_spaces.contains(gpu::SurfaceColorSpaces::SRGB))
    })
    .unwrap_or(caps.formats[0]);
    Output {
        signal: Signal::Sdr,
        format,
        color_space: gpu::SurfaceColorSpace::Srgb,
        headroom: room,
        peak_relative: 1.,
        view: View::SDR,
        reasons,
        readable,
        present_mode,
    }
}

/// Surface configuration for a negotiated output. `COPY_SRC` is requested
/// when available so the transmitted drawable can be verified.
pub fn configuration(out: &Output, width: u32, height: u32) -> gpu::SurfaceConfiguration {
    let mut usage = gpu::TextureUsages::RENDER_ATTACHMENT;
    if out.readable {
        usage |= gpu::TextureUsages::COPY_SRC;
    }
    gpu::SurfaceConfiguration {
        usage,
        format: out.format,
        color_space: out.color_space,
        width: width.max(1),
        height: height.max(1),
        present_mode: out.present_mode,
        desired_maximum_frame_latency: 2,
        alpha_mode: gpu::CompositeAlphaMode::Opaque,
        view_formats: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edr_reference_is_relative_scrgb_with_a_capped_shoulder() {
        let view = View::hdr(ColorSignal::ScRgb, 203., 203. * 3.).unwrap();
        let out = Output {
            signal: Signal::Edr,
            format: gpu::TextureFormat::Rgba16Float,
            color_space: gpu::SurfaceColorSpace::ExtendedSrgbLinear,
            headroom: Headroom::default(),
            peak_relative: 3.,
            view,
            reasons: vec![],
            readable: true,
            present_mode: gpu::PresentMode::Fifo,
        };
        // Paint through reference white is untouched.
        for v in [0., 0.18, 0.5, 1.] {
            let r = out.reference([v, v * 0.5, v * 0.25]);
            assert!((r[0] - v).abs() < 1e-12 && (r[1] - v * 0.5).abs() < 1e-12);
        }
        // Highlights approach but never exceed the negotiated headroom and
        // share one gain, preserving hue.
        let mut last = 1.;
        for i in 1..200 {
            let v = 1. + i as f64 * 0.25;
            let r = out.reference([v, v * 0.42, 0.1]);
            assert!(r[0] > last && r[0] < 3.);
            assert!((r[1] / r[0] - 0.42).abs() < 1e-12);
            last = r[0];
        }
        assert_eq!(out.reference([f64::NAN, -1., 0.5])[0], 0.);
    }
}
