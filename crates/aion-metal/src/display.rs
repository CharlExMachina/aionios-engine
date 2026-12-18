use aion_color::output::{Signal as ColorSignal, View};
use aion_present::hdr::{self, Decline, Encoding, OutputReport, Preferences};
use aion_present::verify::Reference;

use crate::format::Format;
use aion_build::Dev;
use anyhow::{Result, ensure};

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
pub struct ScreenEdr {
    pub current: f64,
    pub potential: f64,
    pub reference: f64,
    pub offscreen: Option<Dev>,
}

pub fn offscreen(dev: Dev) -> ScreenEdr {
    ScreenEdr {
        current: 16.,
        potential: 16.,
        reference: 0.,
        offscreen: Some(dev),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpace {
    Srgb,
    ExtendedLinearSrgb,
}
impl ColorSpace {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Srgb => "kCGColorSpaceSRGB",
            Self::ExtendedLinearSrgb => "kCGColorSpaceExtendedLinearSRGB",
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
    pub format: Format,
    pub color_space: ColorSpace,
    pub headroom: Headroom,
    pub peak_relative: f64,
    pub view: View,
    pub reasons: Vec<String>,
    pub offscreen: Option<Dev>,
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
            output: self.offscreen.map(|_| "offscreen".to_string()),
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

fn finite(v: f64) -> Option<f32> {
    v.is_finite().then_some(v as f32)
}

fn headroom(screen: Option<ScreenEdr>) -> Headroom {
    screen
        .map(|s| Headroom {
            current: finite(s.current),
            potential: finite(s.potential),
            reference: finite(s.reference).filter(|&r| r > 0.),
        })
        .unwrap_or_default()
}

pub fn negotiate(screen: Option<ScreenEdr>, prefs: Preferences) -> Output {
    let offscreen = screen.and_then(|s| s.offscreen);
    let room = headroom(screen);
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
                headroom,
                peak_relative,
                view,
                ..
            }) => {
                let reason = format!(
                    "EDR potential {headroom:.3}x, current {}, shoulder to {peak_relative:.3}x of {:.0} cd/m² white",
                    room.current
                        .map_or("unknown".into(), |c| format!("{c:.3}x")),
                    prefs.paper_nits
                );
                return Output {
                    signal: Signal::Edr,
                    format: Format::Rgba16Float,
                    color_space: ColorSpace::ExtendedLinearSrgb,
                    headroom: room,
                    peak_relative,
                    view,
                    reasons: vec![reason],
                    offscreen,
                };
            }
        }
    };
    Output {
        signal: Signal::Sdr,
        format: Format::Bgra8Unorm,
        color_space: ColorSpace::Srgb,
        headroom: room,
        peak_relative: 1.,
        view: View::SDR,
        reasons: vec![reason],
        offscreen,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Configuration {
    format: Format,
    color_space: ColorSpace,
    edr: bool,
    width: u32,
    height: u32,
}

impl Configuration {
    pub fn format(&self) -> Format {
        self.format
    }
    pub fn color_space(&self) -> ColorSpace {
        self.color_space
    }
    pub fn edr(&self) -> bool {
        self.edr
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
}

pub fn configuration(out: &Output, width: u32, height: u32) -> Result<Configuration> {
    let negotiated = matches!(
        (out.signal, out.format, out.color_space),
        (
            Signal::Edr,
            Format::Rgba16Float,
            ColorSpace::ExtendedLinearSrgb
        ) | (Signal::Sdr, Format::Bgra8Unorm, ColorSpace::Srgb)
    );
    ensure!(
        negotiated,
        "{:?} drawables in {:?} are not a negotiated {:?} output",
        out.format,
        out.color_space,
        out.signal
    );
    ensure!(
        (1..=16384).contains(&width) && (1..=16384).contains(&height),
        "drawable size {width}x{height} outside 1..=16384"
    );
    Ok(Configuration {
        format: out.format,
        color_space: out.color_space,
        edr: out.signal == Signal::Edr,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(current: f64, potential: f64) -> Option<ScreenEdr> {
        Some(ScreenEdr {
            current,
            potential,
            reference: 1.,
            offscreen: None,
        })
    }

    fn sdr(out: &Output, reason: &str) {
        assert_eq!(out.signal, Signal::Sdr);
        assert_eq!(out.format, Format::Bgra8Unorm);
        assert_eq!(out.color_space, ColorSpace::Srgb);
        assert_eq!(out.peak_relative, 1.);
        assert_eq!(out.reasons, [reason]);
        assert_eq!(out.report().signal, Encoding::Sdr);
        assert_eq!(out.report().paper_nits, 1.);
    }

    #[test]
    fn edr_headroom_selects_an_extended_linear_float_drawable() {
        let out = negotiate(screen(2., 4.), Preferences::default());
        assert_eq!(out.signal, Signal::Edr);
        assert_eq!(out.format, Format::Rgba16Float);
        assert_eq!(out.color_space, ColorSpace::ExtendedLinearSrgb);
        assert_eq!(out.headroom.reference, Some(1.));
        assert_eq!(out.peak_relative, 4.);
        assert_eq!(
            out.reasons,
            ["EDR potential 4.000x, current 2.000x, shoulder to 4.000x of 203 cd/m² white"]
        );
        let report = out.report();
        assert_eq!(report.signal, Encoding::ExtendedLinear);
        assert_eq!(report.headroom, Some(4.));
        let capped = negotiate(screen(8., 8.), Preferences::default());
        assert_eq!(capped.peak_relative, 1000. / 203.);
    }

    #[test]
    fn the_offscreen_screen_selects_edr_and_names_the_output_offscreen() {
        let dev = aion_build::dev().expect("aion-metal tests build aion-build with dev");
        let out = negotiate(Some(offscreen(dev)), Preferences::default());
        assert_eq!(out.signal, Signal::Edr);
        assert_eq!(out.peak_relative, 1000. / 203.);
        assert_eq!(
            out.headroom,
            Headroom {
                current: Some(16.),
                potential: Some(16.),
                reference: None,
            }
        );
        assert_eq!(out.report().output.as_deref(), Some("offscreen"));
        let prefs = Preferences {
            hdr: false,
            ..Default::default()
        };
        let off = negotiate(Some(offscreen(dev)), prefs);
        sdr(&off, "HDR disabled by option");
        assert_eq!(off.report().output.as_deref(), Some("offscreen"));
        for screen in [screen(16., 16.), None] {
            assert_eq!(
                negotiate(screen, Preferences::default()).report().output,
                None
            );
        }
    }

    #[test]
    fn hdr_disabled_by_option_selects_sdr() {
        let prefs = Preferences {
            hdr: false,
            ..Default::default()
        };
        sdr(&negotiate(screen(4., 4.), prefs), "HDR disabled by option");
    }

    #[test]
    fn unknown_headroom_selects_sdr() {
        let out = negotiate(None, Preferences::default());
        sdr(&out, "display reports no EDR headroom");
        assert_eq!(out.headroom, Headroom::default());
        let blank = ScreenEdr {
            current: f64::NAN,
            potential: f64::INFINITY,
            reference: 0.,
            offscreen: None,
        };
        let out = negotiate(Some(blank), Preferences::default());
        sdr(&out, "display reports no EDR headroom");
        assert_eq!(out.headroom, Headroom::default());
    }

    #[test]
    fn headroom_at_reference_white_selects_sdr() {
        sdr(
            &negotiate(screen(1., 1.), Preferences::default()),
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
            &negotiate(screen(4., 4.), prefs),
            "invalid paper/peak configuration",
        );
    }

    #[test]
    fn configuration_holds_a_negotiated_output_at_a_drawable_size() {
        let hdr = negotiate(screen(4., 4.), Preferences::default());
        let edr = configuration(&hdr, 1, 9).unwrap();
        assert_eq!(
            edr,
            Configuration {
                format: Format::Rgba16Float,
                color_space: ColorSpace::ExtendedLinearSrgb,
                edr: true,
                width: 1,
                height: 9,
            }
        );
        let sdr = configuration(&negotiate(None, Preferences::default()), 5, 16384).unwrap();
        assert_eq!(
            (
                sdr.format(),
                sdr.color_space().name(),
                sdr.edr(),
                sdr.width(),
                sdr.height()
            ),
            (Format::Bgra8Unorm, "kCGColorSpaceSRGB", false, 5, 16384)
        );
        for (w, h) in [(0, 9), (5, 0), (16385, 1), (1, 16385)] {
            assert!(configuration(&hdr, w, h).is_err(), "{w}x{h}");
        }
        for (format, color_space) in [
            (Format::Rgba8Unorm, ColorSpace::ExtendedLinearSrgb),
            (Format::Bgra8Unorm, ColorSpace::ExtendedLinearSrgb),
            (Format::Rgba16Float, ColorSpace::Srgb),
        ] {
            let out = Output {
                format,
                color_space,
                ..hdr.clone()
            };
            assert!(configuration(&out, 8, 8).is_err(), "{format:?}");
        }
        assert_eq!(
            ColorSpace::ExtendedLinearSrgb.name(),
            "kCGColorSpaceExtendedLinearSRGB"
        );
    }

    #[test]
    fn edr_target_encodes_relative_scrgb_with_a_capped_shoulder() {
        let view = View::hdr(ColorSignal::ScRgb, 203., 203. * 3.).unwrap();
        let out = Output {
            signal: Signal::Edr,
            format: Format::Rgba16Float,
            color_space: ColorSpace::ExtendedLinearSrgb,
            headroom: Headroom::default(),
            peak_relative: 3.,
            view,
            reasons: vec![],
            offscreen: None,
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
