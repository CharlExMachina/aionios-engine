use aion_color::output::{Signal as ColorSignal, View};
use aion_present::hdr::{self, Decline, Encoding, OutputReport, Preferences};
use aion_present::verify::Reference;
use wgpu as gpu;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Edr,
    Sdr,
}
impl Signal {
    pub fn name(self) -> &'static str {
        match self {
            Self::Edr => "edr-extended-linear-srgb",
            Self::Sdr => "sdr-srgb",
        }
    }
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
    pub peak_relative: f64,
    pub view: View,
    pub reasons: Vec<String>,
    pub readable: bool,
    pub present_mode: gpu::PresentMode,
}

impl Output {
    pub fn target(&self) -> Reference {
        match self.signal {
            Signal::Sdr => Reference::SDR,
            Signal::Edr => Reference::from_view(self.view),
        }
    }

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

pub fn negotiate(surface: &gpu::Surface<'_>, adapter: &gpu::Adapter, prefs: Preferences) -> Output {
    let readable = surface
        .get_capabilities(adapter)
        .usages
        .contains(gpu::TextureUsages::COPY_SRC);
    select(&surface.display_hdr_info(adapter), readable, prefs)
}

fn select(info: &gpu::DisplayHdrInfo, readable: bool, prefs: Preferences) -> Output {
    let room = headroom(info);
    let potential = room.potential.map(f64::from);
    let reason = if !prefs.hdr {
        "HDR disabled by option".into()
    } else {
        match hdr::select(&prefs, potential, ColorSignal::ScRgb, prefs.paper_nits) {
            Err(Decline::Unknown) => "display reports no EDR headroom".into(),
            Err(Decline::NoHeadroom(p)) => format!(
                "display headroom {p:.3}x: this screen cannot show values above reference white"
            ),
            Err(Decline::InvalidLevels) => "invalid paper/peak configuration".into(),
            Ok(hdr::Selection {
                peak_relative,
                view,
                ..
            }) => {
                let p = potential.unwrap_or(f64::NAN);
                let reason = format!(
                    "EDR potential {p:.3}x, current {}, shoulder to {peak_relative:.3}x of {:.0} cd/m² white",
                    room.current
                        .map_or("unknown".into(), |c| format!("{c:.3}x")),
                    prefs.paper_nits
                );
                return Output {
                    signal: Signal::Edr,
                    format: gpu::TextureFormat::Rgba16Float,
                    color_space: gpu::SurfaceColorSpace::ExtendedSrgbLinear,
                    headroom: room,
                    peak_relative,
                    view,
                    reasons: vec![reason],
                    readable,
                    present_mode: gpu::PresentMode::Fifo,
                };
            }
        }
    };
    Output {
        signal: Signal::Sdr,
        format: gpu::TextureFormat::Bgra8Unorm,
        color_space: gpu::SurfaceColorSpace::Srgb,
        headroom: room,
        peak_relative: 1.,
        view: View::SDR,
        reasons: vec![reason],
        readable,
        present_mode: gpu::PresentMode::Fifo,
    }
}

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

    fn screen(current: f32, potential: f32) -> gpu::DisplayHdrInfo {
        gpu::DisplayHdrInfo {
            headroom: Some(gpu::DisplayHeadroom {
                current: Some(current),
                potential: Some(potential),
                reference: Some(1.),
            }),
            ..Default::default()
        }
    }

    fn sdr(out: &Output, reason: &str) {
        assert_eq!(out.signal, Signal::Sdr);
        assert_eq!(out.format, gpu::TextureFormat::Bgra8Unorm);
        assert_eq!(out.color_space, gpu::SurfaceColorSpace::Srgb);
        assert_eq!(out.peak_relative, 1.);
        assert_eq!(out.reasons, [reason]);
        assert_eq!(out.report().signal, Encoding::Sdr);
        assert_eq!(out.report().paper_nits, 1.);
    }

    #[test]
    fn edr_headroom_selects_an_extended_linear_float_drawable() {
        let out = select(&screen(2., 4.), true, Preferences::default());
        assert_eq!(out.signal, Signal::Edr);
        assert_eq!(out.format, gpu::TextureFormat::Rgba16Float);
        assert_eq!(out.color_space, gpu::SurfaceColorSpace::ExtendedSrgbLinear);
        assert_eq!(out.present_mode, gpu::PresentMode::Fifo);
        assert_eq!(out.peak_relative, 4.);
        assert_eq!(
            out.reasons,
            ["EDR potential 4.000x, current 2.000x, shoulder to 4.000x of 203 cd/m² white"]
        );
        let report = out.report();
        assert_eq!(report.signal, Encoding::ExtendedLinear);
        assert_eq!(report.headroom, Some(4.));
        let capped = select(&screen(8., 8.), true, Preferences::default());
        assert_eq!(capped.peak_relative, 1000. / 203.);
    }

    #[test]
    fn hdr_disabled_by_option_selects_sdr() {
        let prefs = Preferences {
            hdr: false,
            ..Default::default()
        };
        sdr(
            &select(&screen(4., 4.), true, prefs),
            "HDR disabled by option",
        );
    }

    #[test]
    fn unknown_headroom_selects_sdr() {
        let out = select(
            &gpu::DisplayHdrInfo::default(),
            true,
            Preferences::default(),
        );
        sdr(&out, "display reports no EDR headroom");
        assert_eq!(out.headroom, Headroom::default());
    }

    #[test]
    fn headroom_at_reference_white_selects_sdr() {
        sdr(
            &select(&screen(1., 1.), true, Preferences::default()),
            "display headroom 1.000x: this screen cannot show values above reference white",
        );
    }

    #[test]
    fn invalid_levels_select_sdr() {
        let prefs = Preferences {
            paper_nits: 0.,
            ..Default::default()
        };
        sdr(
            &select(&screen(4., 4.), true, prefs),
            "invalid paper/peak configuration",
        );
    }

    #[test]
    fn readback_usage_follows_the_surface() {
        let readable = select(&screen(4., 4.), true, Preferences::default());
        let config = configuration(&readable, 0, 9);
        assert_eq!(
            config.usage,
            gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_SRC
        );
        assert_eq!((config.width, config.height), (1, 9));
        let sealed = select(&screen(4., 4.), false, Preferences::default());
        assert!(!sealed.readable);
        assert_eq!(
            configuration(&sealed, 4, 4).usage,
            gpu::TextureUsages::RENDER_ATTACHMENT
        );
    }

    #[test]
    fn edr_target_encodes_relative_scrgb_with_a_capped_shoulder() {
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
        let target = out.target();
        for v in [0., 0.18, 0.5, 1.] {
            let r = target.encode([v, v * 0.5, v * 0.25]);
            assert!((r[0] - v).abs() < 1e-12 && (r[1] - v * 0.5).abs() < 1e-12);
        }
        let mut last = 1.;
        for i in 1..200 {
            let v = 1. + i as f64 * 0.25;
            let r = target.encode([v, v * 0.42, 0.1]);
            assert!(r[0] > last && r[0] < 3.);
            assert!((r[1] / r[0] - 0.42).abs() < 1e-12);
            last = r[0];
        }
        assert_eq!(target.encode([f64::NAN, -1., 0.5])[0], 0.);
    }
}
