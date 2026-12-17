use crate::verify::Reference;
use aion_color::output::{Signal as ColorSignal, View};
use serde::{Deserialize, Serialize};
use std::fmt;

pub const HEADROOM_THRESHOLD: f64 = 1.001;

#[derive(Clone, Copy, Debug)]
pub struct Preferences {
    pub hdr: bool,
    pub paper_nits: f64,
    pub peak_nits: f64,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            hdr: true,
            paper_nits: 203.,
            peak_nits: 1000.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Encoding {
    #[serde(rename = "sdr-srgb")]
    Sdr,
    #[serde(rename = "extended-linear-srgb")]
    ExtendedLinear,
    #[serde(rename = "pq-bt2020")]
    Pq,
}
impl Encoding {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sdr => "sdr-srgb",
            Self::ExtendedLinear => "extended-linear-srgb",
            Self::Pq => "pq-bt2020",
        }
    }
    pub const fn color_signal(self) -> ColorSignal {
        match self {
            Self::Sdr => ColorSignal::Srgb,
            Self::ExtendedLinear => ColorSignal::ScRgb,
            Self::Pq => ColorSignal::Pq2020,
        }
    }
}

pub fn headroom(reference_nits: f64, target_peak_nits: f64) -> Option<f64> {
    (reference_nits.is_finite()
        && target_peak_nits.is_finite()
        && reference_nits > 0.
        && target_peak_nits > 0.)
        .then(|| target_peak_nits / reference_nits)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decline {
    Unknown,
    NoHeadroom(f64),
    InvalidLevels,
}
impl fmt::Display for Decline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => f.write_str("output reports no HDR headroom"),
            Self::NoHeadroom(h) => write!(
                f,
                "output headroom {h:.3}x: it cannot show values above reference white"
            ),
            Self::InvalidLevels => f.write_str("invalid paper/peak configuration"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Selection {
    pub headroom: f64,
    pub peak_relative: f64,
    pub paper_nits: f64,
    pub peak_nits: f64,
    pub view: View,
}

impl Selection {
    pub const fn reference(&self) -> Reference {
        Reference::from_view(self.view)
    }
}

fn valid_levels(prefs: &Preferences) -> bool {
    prefs.paper_nits.is_finite()
        && prefs.peak_nits.is_finite()
        && prefs.paper_nits > 0.
        && prefs.peak_nits >= prefs.paper_nits
}

pub fn select(
    prefs: &Preferences,
    headroom: Option<f64>,
    signal: ColorSignal,
    paper_nits: f64,
) -> Result<Selection, Decline> {
    let p = headroom.ok_or(Decline::Unknown)?;
    if p.is_nan() || p <= HEADROOM_THRESHOLD {
        return Err(Decline::NoHeadroom(p));
    }
    if !valid_levels(prefs) {
        return Err(Decline::InvalidLevels);
    }
    let peak_relative = p.min(prefs.peak_nits / prefs.paper_nits);
    let peak_nits = paper_nits * peak_relative;
    let view = View::hdr(signal, paper_nits, peak_nits).ok_or(Decline::InvalidLevels)?;
    Ok(Selection {
        headroom: p,
        peak_relative,
        paper_nits,
        peak_nits,
        view,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutputReport {
    pub output: Option<String>,
    pub signal: Encoding,
    pub reference_nits: Option<f64>,
    pub target_peak_nits: Option<f64>,
    pub headroom: Option<f64>,
    pub paper_nits: f64,
    pub peak_relative: f64,
    pub reasons: Vec<String>,
}

impl OutputReport {
    pub fn sdr() -> Self {
        Self {
            output: None,
            signal: Encoding::Sdr,
            reference_nits: None,
            target_peak_nits: None,
            headroom: None,
            paper_nits: 1.,
            peak_relative: 1.,
            reasons: Vec::new(),
        }
    }

    pub fn hdr(&self) -> bool {
        self.signal != Encoding::Sdr
    }

    pub fn peak_nits(&self) -> f64 {
        self.paper_nits * self.peak_relative
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATIO: f64 = 1000. / 203.;

    fn wayland(r: f64, t: f64) -> Result<Selection, Decline> {
        select(
            &Preferences::default(),
            headroom(r, t),
            ColorSignal::Pq2020,
            r,
        )
    }

    #[test]
    fn kwin_sdr_state_has_no_headroom() {
        assert_eq!(headroom(200., 200.), Some(1.));
        assert_eq!(wayland(200., 200.), Err(Decline::NoHeadroom(1.)));
        assert_eq!(
            Decline::NoHeadroom(1.).to_string(),
            "output headroom 1.000x: it cannot show values above reference white"
        );
    }

    #[test]
    fn headroom_below_the_content_ratio_is_used_as_is() {
        let s = wayland(200., 400.).unwrap();
        assert_eq!(s.paper_nits, 200.);
        assert_eq!(s.peak_relative, 2.);
        assert_eq!(s.peak_nits, 400.);
        assert_eq!(s.reference().encoding(), Encoding::Pq);
    }

    #[test]
    fn large_headroom_is_capped_at_the_content_ratio() {
        let s = wayland(200., 1015.).unwrap();
        assert_eq!(s.peak_relative, RATIO);
        assert!((s.peak_nits - 200. * RATIO).abs() < 1e-9);
        assert!((s.peak_nits - 985.2).abs() < 0.1);
    }

    #[test]
    fn dimmed_reference_keeps_the_ratio_not_the_nits() {
        let s = wayland(54., 1015.).unwrap();
        assert_eq!(s.paper_nits, 54.);
        assert_eq!(s.peak_relative, RATIO);
        assert!((s.peak_nits - 54. * RATIO).abs() < 1e-9);
        assert_eq!(s.view.paper(), 54.);
        assert_eq!(s.view.peak(), s.peak_nits);
    }

    #[test]
    fn threshold_and_degenerate_inputs() {
        let p = Preferences::default();
        let sel = |h| select(&p, h, ColorSignal::ScRgb, 203.);
        assert_eq!(sel(None), Err(Decline::Unknown));
        assert_eq!(
            sel(Some(HEADROOM_THRESHOLD)),
            Err(Decline::NoHeadroom(1.001))
        );
        assert!(matches!(sel(Some(f64::NAN)), Err(Decline::NoHeadroom(v)) if v.is_nan()));
        assert_eq!(sel(Some(1.0011)).unwrap().peak_relative, 1.0011);
        assert_eq!(sel(Some(f64::INFINITY)).unwrap().peak_relative, RATIO);
        let bad = Preferences {
            peak_nits: 20_000.,
            ..p
        };
        assert_eq!(
            select(&bad, Some(100.), ColorSignal::Pq2020, 203.),
            Err(Decline::InvalidLevels)
        );
        assert_eq!(headroom(0., 400.), None);
        assert_eq!(headroom(200., f64::NAN), None);
        assert_eq!(
            Decline::Unknown.to_string(),
            "output reports no HDR headroom"
        );
    }

    #[test]
    fn invalid_preferences_decline_before_the_ratio() {
        let p = Preferences::default();
        for (paper, peak) in [
            (0., 1000.),
            (-203., -1000.),
            (-203., 1000.),
            (203., 0.),
            (f64::NAN, 1000.),
            (203., f64::NAN),
            (203., f64::INFINITY),
            (f64::INFINITY, f64::INFINITY),
            (1000., 203.),
        ] {
            let prefs = Preferences {
                paper_nits: paper,
                peak_nits: peak,
                ..p
            };
            for (signal, at, room) in [
                (ColorSignal::ScRgb, 203., 2.),
                (ColorSignal::Pq2020, 54., 1015. / 54.),
                (ColorSignal::Pq2020, 200., 2.),
            ] {
                assert_eq!(
                    select(&prefs, Some(room), signal, at),
                    Err(Decline::InvalidLevels),
                    "{paper} {peak} {signal:?}"
                );
            }
        }
        let zero = Preferences {
            paper_nits: 0.,
            ..p
        };
        assert_eq!(
            select(&zero, None, ColorSignal::ScRgb, 203.),
            Err(Decline::Unknown)
        );
        let flat = Preferences {
            peak_nits: 203.,
            ..p
        };
        assert_eq!(
            select(&flat, Some(2.), ColorSignal::ScRgb, 203.),
            Err(Decline::InvalidLevels)
        );
        let s = select(&p, Some(2.), ColorSignal::ScRgb, 203.).unwrap();
        assert_eq!(
            (s.peak_relative, s.paper_nits, s.peak_nits),
            (2., 203., 406.)
        );
        assert_eq!(
            Decline::InvalidLevels.to_string(),
            "invalid paper/peak configuration"
        );
    }

    #[test]
    fn selection_gives_a_matching_reference() {
        let p = Preferences::default();
        let s = select(&p, Some(3.), ColorSignal::Pq2020, 54.).unwrap();
        assert_eq!(s.reference().encoding(), Encoding::Pq);
        assert_eq!(s.reference().view(), s.view);
        let s = select(&p, Some(3.), ColorSignal::ScRgb, 203.).unwrap();
        assert_eq!(s.reference().encoding(), Encoding::ExtendedLinear);
    }

    #[test]
    fn report_serialises_with_stable_signal_names() {
        let mut r = OutputReport::sdr();
        r.output = Some("DP-1".into());
        r.reasons.push("HDR disabled by option".into());
        assert!(!r.hdr());
        assert_eq!(r.peak_nits(), 1.);
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("\"signal\":\"sdr-srgb\""), "{json}");
        assert!(json.contains("\"output\":\"DP-1\""), "{json}");
        assert_eq!(serde_json::from_str::<OutputReport>(&json).unwrap(), r);
        for e in [Encoding::Sdr, Encoding::ExtendedLinear, Encoding::Pq] {
            let name = serde_json::to_string(&e).unwrap();
            assert_eq!(name, format!("\"{}\"", e.name()));
        }
        r.signal = Encoding::Pq;
        r.paper_nits = 54.;
        r.peak_relative = RATIO;
        assert!(r.hdr());
        assert!((r.peak_nits() - 54. * RATIO).abs() < 1e-9);
    }
}
