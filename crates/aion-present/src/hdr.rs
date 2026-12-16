//! HDR output selection shared by every backend, over plain numbers.
//!
//! The engine's look is a ratio, not absolute nits: paper (diffuse) white
//! lands on the system's reference white, and highlights may reach
//!
//! ```text
//! peak_relative = min(headroom, prefs.peak_nits / prefs.paper_nits)
//! ```
//!
//! times that white, where `headroom` is how far above reference white the
//! output can go (macOS: EDR potential headroom; Wayland: preferred target
//! peak `T` over reference luminance `R`). A headroom at or below
//! [`HEADROOM_THRESHOLD`] means the output cannot show anything above
//! reference white, and the backend falls back to SDR with a reason.
//!
//! Every decision is recorded in an [`OutputReport`] with the chain of
//! reasons, so a proof run or `--hdr required` can explain the outcome.
use crate::verify::Reference;
use aion_color::output::{Signal as ColorSignal, View};
use serde::{Deserialize, Serialize};
use std::fmt;

/// HDR is used only when the headroom is strictly above this ratio. The
/// margin absorbs rounding in reported luminances (an SDR output reporting
/// `T = R` must never count as HDR).
pub const HEADROOM_THRESHOLD: f64 = 1.001;

/// What a game asks of the output.
#[derive(Clone, Copy, Debug)]
pub struct Preferences {
    /// Opt out with `false` for a deliberate SDR session.
    pub hdr: bool,
    /// Reference (diffuse paper) white in cd/m², BT.2408 style.
    pub paper_nits: f64,
    /// Content peak in cd/m². The shoulder never exceeds the display headroom.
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

/// The signal written to the presented image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Encoding {
    /// 8-bit sRGB-encoded codes. Paint values through reference white pass
    /// unchanged.
    #[serde(rename = "sdr-srgb")]
    Sdr,
    /// Float, extended linear sRGB primaries, 1.0 = reference white. The
    /// OS maps values above 1 into the live headroom (macOS EDR).
    #[serde(rename = "extended-linear-srgb")]
    ExtendedLinear,
    /// BT.2020 primaries, SMPTE ST 2084 (PQ), absolute cd/m² with paper white
    /// placed at the output's reference white.
    #[serde(rename = "pq-bt2020")]
    Pq,
}
impl Encoding {
    /// Stable label for reports. Equals the serialised form.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sdr => "sdr-srgb",
            Self::ExtendedLinear => "extended-linear-srgb",
            Self::Pq => "pq-bt2020",
        }
    }
    /// The `aion_color` signal whose transform this encoding uses.
    pub const fn color_signal(self) -> ColorSignal {
        match self {
            Self::Sdr => ColorSignal::Srgb,
            Self::ExtendedLinear => ColorSignal::ScRgb,
            Self::Pq => ColorSignal::Pq2020,
        }
    }
}

/// Headroom from luminances: target peak `T` over reference white `R`.
/// `None` unless both are finite and positive.
pub fn headroom(reference_nits: f64, target_peak_nits: f64) -> Option<f64> {
    (reference_nits.is_finite()
        && target_peak_nits.is_finite()
        && reference_nits > 0.
        && target_peak_nits > 0.)
        .then(|| target_peak_nits / reference_nits)
}

/// The headroom to use when a window spans several outputs: the smallest.
/// Unknown (or NaN) on any output makes the result unknown, so the caller
/// reports it instead of guessing. Empty input is unknown.
pub fn smallest_headroom(outputs: impl IntoIterator<Item = Option<f64>>) -> Option<f64> {
    let mut min: Option<f64> = None;
    for h in outputs {
        let h = h.filter(|v| !v.is_nan())?;
        min = Some(min.map_or(h, |m| m.min(h)));
    }
    min
}

/// Why the HDR rule declined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decline {
    /// The output reported no headroom at all.
    Unknown,
    /// The output cannot show values above reference white. Carries the
    /// reported headroom (may be NaN).
    NoHeadroom(f64),
    /// The requested levels are not finite and positive with peak at or
    /// above paper, or paper and peak do not form a valid `aion_color` view
    /// (for example a peak above 10,000 cd/m² or a paper white below
    /// 1 cd/m²).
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

/// The result of the HDR rule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Selection {
    /// Peak relative to reference white used for the highlight shoulder.
    pub peak_relative: f64,
    /// cd/m² that paper white is encoded at.
    pub paper_nits: f64,
    /// `paper_nits * peak_relative`.
    pub peak_nits: f64,
    /// The `aion_color` view for the chosen signal at these levels.
    pub view: View,
}

impl Selection {
    /// The drawable reference for this selection: the encoding follows the
    /// view's signal (see [`Reference::from_view`]).
    pub const fn reference(&self) -> Reference {
        Reference::from_view(self.view)
    }
}

/// Requested content levels are usable: both finite and positive, and the
/// peak not below paper white.
fn valid_levels(prefs: &Preferences) -> bool {
    prefs.paper_nits.is_finite()
        && prefs.peak_nits.is_finite()
        && prefs.paper_nits > 0.
        && prefs.peak_nits >= prefs.paper_nits
}

/// Apply the relative rule.
///
/// * `headroom`: the output's headroom ratio (see the module docs).
/// * `signal`: the `aion_color` transform the backend will encode with.
/// * `paper_nits`: where paper white is encoded. macOS EDR passes
///   `prefs.paper_nits` (the OS rescales relative values); a PQ surface on
///   Wayland passes the compositor's reference white `R`.
///
/// Does not look at `prefs.hdr`; the caller checks the opt-out (and any
/// surface format requirement) first so its reasons keep their order.
///
/// Checks, in order: headroom known ([`Decline::Unknown`]), headroom above
/// [`HEADROOM_THRESHOLD`] ([`Decline::NoHeadroom`]), requested levels
/// finite and positive with `peak_nits >= paper_nits`
/// ([`Decline::InvalidLevels`], checked before the ratio so an invalid
/// preference can never select the full headroom), and finally that the
/// resulting levels form a valid `aion_color` view
/// ([`Decline::InvalidLevels`]).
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
        peak_relative,
        paper_nits,
        peak_nits,
        view,
    })
}

/// The reason for a known headroom at or below [`HEADROOM_THRESHOLD`].
/// The comparison word is derived from the printed (rounded) luminances;
/// when the rounded peak is still above the rounded reference, the ratio
/// and the margin are printed instead.
fn no_headroom(h: f64, reference_nits: f64, target_peak_nits: f64) -> String {
    let (t, r) = (target_peak_nits.round(), reference_nits.round());
    if t > r {
        format!(
            "no HDR headroom (peak {t:.0} cd/m² is only {h:.4}x reference {r:.0} cd/m², not above {HEADROOM_THRESHOLD}x)"
        )
    } else {
        let cmp = if t < r { "<" } else { "=" };
        format!("no HDR headroom (peak {t:.0} {cmp} reference {r:.0} cd/m²)")
    }
}

/// What a backend chose for one output, with every reason. Serialisable so
/// proof and profile runs can save it next to their measurements.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutputReport {
    /// Platform name of the output (`DP-1`, a screen name), when known.
    pub output: Option<String>,
    /// The signal written to the presented image.
    pub signal: Encoding,
    /// The system's reference (SDR/paper) white in cd/m², when the platform
    /// reports luminances. `None` on macOS EDR, which reports only ratios.
    pub reference_nits: Option<f64>,
    /// The output's preferred target peak in cd/m², when reported.
    pub target_peak_nits: Option<f64>,
    /// Headroom ratio the rule used (EDR potential, or `T / R`).
    pub headroom: Option<f64>,
    /// cd/m² paper white is encoded at (1 for SDR, where nits are unknown).
    pub paper_nits: f64,
    /// Highlight peak relative to paper white. Exactly 1 for SDR.
    pub peak_relative: f64,
    /// Why HDR was declined, or notes about the accepted configuration, in
    /// the order they were found.
    pub reasons: Vec<String>,
}

impl OutputReport {
    /// An SDR report with no reasons yet.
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

    /// Run the whole rule for a backend that reports luminances (Wayland
    /// colour management). Paper white is encoded at `R`. `hdr_signal` is
    /// what the surface supports for HDR, or `Err(reason)` when it has
    /// none.
    ///
    /// The opt-out (`prefs.hdr == false`) decides alone and is the only
    /// reason. Otherwise every failed check is recorded, in this order:
    /// the surface format, the headroom `T / R` (unknown, or not above
    /// [`HEADROOM_THRESHOLD`]), then the requested levels. HDR is selected
    /// only when none failed. Checks outside the rule (a compositor's "HDR
    /// enabled" flag) are applied afterwards with
    /// [`OutputReport::downgrade_to_sdr`].
    pub fn from_luminances(
        prefs: &Preferences,
        reference_nits: Option<f64>,
        target_peak_nits: Option<f64>,
        hdr_signal: Result<Encoding, String>,
    ) -> Self {
        let mut r = Self::sdr();
        r.reference_nits = reference_nits;
        r.target_peak_nits = target_peak_nits;
        r.headroom = reference_nits
            .zip(target_peak_nits)
            .and_then(|(a, b)| headroom(a, b));
        if !prefs.hdr {
            r.reasons.push("HDR disabled by option".into());
            return r;
        }
        let signal = match hdr_signal {
            Ok(Encoding::Sdr) => {
                r.reasons.push("surface offers no HDR signal".into());
                None
            }
            Ok(s) => Some(s),
            Err(reason) => {
                r.reasons.push(reason);
                None
            }
        };
        match (r.headroom, reference_nits, target_peak_nits) {
            (Some(h), Some(rn), Some(tn)) if h <= HEADROOM_THRESHOLD => {
                r.reasons.push(no_headroom(h, rn, tn));
            }
            (Some(_), ..) => {}
            (None, ..) => r.reasons.push(Decline::Unknown.to_string()),
        }
        if !valid_levels(prefs) {
            r.reasons.push(Decline::InvalidLevels.to_string());
        }
        let Some(signal) = signal.filter(|_| r.reasons.is_empty()) else {
            return r;
        };
        let paper = reference_nits.unwrap_or(prefs.paper_nits);
        match select(prefs, r.headroom, signal.color_signal(), paper) {
            Ok(s) => {
                r.signal = signal;
                r.paper_nits = s.paper_nits;
                r.peak_relative = s.peak_relative;
                r.reasons.push(format!(
                    "headroom {:.3}x, shoulder to {:.3}x of {:.0} cd/m² white ({:.0} cd/m²)",
                    r.headroom.unwrap_or(f64::NAN),
                    s.peak_relative,
                    s.paper_nits,
                    s.peak_nits
                ));
            }
            Err(e) => r.reasons.push(e.to_string()),
        }
        r
    }

    /// Fall back to SDR because of a check outside the rule, for example
    /// KDE's output registry reporting `high_dynamic_range = false` while
    /// `T > R` (software-dimmed SDR).
    ///
    /// Resets `signal`, `paper_nits` and `peak_relative` to the SDR values
    /// ([`Encoding::Sdr`], 1, 1) and keeps the measured luminances and
    /// headroom. When the report had selected HDR, its first reason is the
    /// acceptance line the rule wrote and is replaced by `reason`; later
    /// notes stay. An SDR report keeps its reasons and gains `reason` at
    /// the end.
    pub fn downgrade_to_sdr(&mut self, reason: impl Into<String>) {
        let reason = reason.into();
        let was_hdr = self.hdr();
        match self.reasons.first_mut() {
            Some(first) if was_hdr => *first = reason,
            _ => self.reasons.push(reason),
        }
        self.signal = Encoding::Sdr;
        self.paper_nits = 1.;
        self.peak_relative = 1.;
    }

    /// HDR was selected.
    pub fn hdr(&self) -> bool {
        self.signal != Encoding::Sdr
    }

    /// Peak highlight in cd/m², `paper_nits * peak_relative`.
    pub fn peak_nits(&self) -> f64 {
        self.paper_nits * self.peak_relative
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATIO: f64 = 1000. / 203.;

    fn wayland(r: f64, t: f64) -> OutputReport {
        OutputReport::from_luminances(&Preferences::default(), Some(r), Some(t), Ok(Encoding::Pq))
    }

    #[test]
    fn kwin_sdr_state_is_sdr_with_a_reason() {
        // Today's KWin with HDR off: R = T = 200 cd/m².
        let r = wayland(200., 200.);
        assert_eq!(r.signal, Encoding::Sdr);
        assert!(!r.hdr());
        assert_eq!(r.headroom, Some(1.));
        assert_eq!(r.peak_relative, 1.);
        assert_eq!(
            r.reasons,
            ["no HDR headroom (peak 200 = reference 200 cd/m²)"]
        );
        assert_eq!(
            select(&Preferences::default(), Some(1.), ColorSignal::Pq2020, 200.),
            Err(Decline::NoHeadroom(1.))
        );
    }

    #[test]
    fn headroom_below_the_content_ratio_is_used_as_is() {
        let r = wayland(200., 400.);
        assert_eq!(r.signal, Encoding::Pq);
        assert_eq!(r.paper_nits, 200.);
        assert_eq!(r.peak_relative, 2.);
        assert_eq!(r.peak_nits(), 400.);
    }

    #[test]
    fn large_headroom_is_capped_at_the_content_ratio() {
        let r = wayland(200., 1015.);
        assert_eq!(r.signal, Encoding::Pq);
        assert_eq!(r.headroom, Some(1015. / 200.));
        assert_eq!(r.peak_relative, RATIO);
        assert!((r.peak_nits() - 200. * RATIO).abs() < 1e-9);
        assert!((r.peak_nits() - 985.2).abs() < 0.1);
    }

    #[test]
    fn dimmed_reference_keeps_the_ratio_not_the_nits() {
        // HDMI-A-1 at 25% brightness: R ≈ 54 cd/m².
        let r = wayland(54., 1015.);
        assert_eq!(r.signal, Encoding::Pq);
        assert_eq!(r.paper_nits, 54.);
        assert_eq!(r.peak_relative, RATIO);
        assert!((r.peak_nits() - 54. * RATIO).abs() < 1e-9);
        let s = select(
            &Preferences::default(),
            r.headroom,
            ColorSignal::Pq2020,
            54.,
        )
        .unwrap();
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
        assert_eq!(smallest_headroom([Some(5.), Some(2.)]), Some(2.));
        assert_eq!(smallest_headroom([Some(5.), None]), None);
        assert_eq!(smallest_headroom([Some(5.), Some(f64::NAN)]), None);
        assert_eq!(smallest_headroom([]), None);
    }

    #[test]
    fn report_reasons_keep_their_order() {
        let off = Preferences {
            hdr: false,
            ..Preferences::default()
        };
        let r = OutputReport::from_luminances(&off, Some(200.), Some(1015.), Err("x".into()));
        assert_eq!(r.reasons, ["HDR disabled by option"]);
        let r = OutputReport::from_luminances(
            &Preferences::default(),
            Some(200.),
            Some(1015.),
            Err("surface offers no 10-bit PQ format".into()),
        );
        assert_eq!(r.reasons, ["surface offers no 10-bit PQ format"]);
        let r =
            OutputReport::from_luminances(&Preferences::default(), None, None, Ok(Encoding::Pq));
        assert_eq!(r.reasons, ["output reports no HDR headroom"]);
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
            // Valid compositor input: EDR at the requested paper, PQ at R.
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
            let r = OutputReport::from_luminances(&prefs, Some(54.), Some(1015.), Ok(Encoding::Pq));
            assert_eq!(r.signal, Encoding::Sdr, "{paper} {peak}");
            assert_eq!((r.paper_nits, r.peak_relative), (1., 1.));
            assert_eq!(r.reasons, ["invalid paper/peak configuration"]);
        }
        // Headroom failures still come first from select.
        let zero = Preferences {
            paper_nits: 0.,
            ..p
        };
        assert_eq!(
            select(&zero, None, ColorSignal::ScRgb, 203.),
            Err(Decline::Unknown)
        );
        // Valid preferences are unchanged, including peak = paper (a flat
        // shoulder the view then rejects) and the default 203/1000.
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
    }

    #[test]
    fn every_sdr_reason_is_collected_in_order() {
        let p = Preferences::default();
        let r = OutputReport::from_luminances(&p, Some(200.), Some(200.), Err("no PQ".into()));
        assert_eq!(r.headroom, Some(1.));
        assert_eq!(
            r.reasons,
            ["no PQ", "no HDR headroom (peak 200 = reference 200 cd/m²)"]
        );
        let bad = Preferences {
            paper_nits: 0.,
            ..p
        };
        let r = OutputReport::from_luminances(&bad, None, None, Ok(Encoding::Sdr));
        assert_eq!(
            r.reasons,
            [
                "surface offers no HDR signal",
                "output reports no HDR headroom",
                "invalid paper/peak configuration"
            ]
        );
        let r = OutputReport::from_luminances(&bad, Some(200.), Some(150.), Err("no PQ".into()));
        assert_eq!(
            r.reasons,
            [
                "no PQ",
                "no HDR headroom (peak 150 < reference 200 cd/m²)",
                "invalid paper/peak configuration"
            ]
        );
        assert_eq!(
            (r.signal, r.paper_nits, r.peak_relative),
            (Encoding::Sdr, 1., 1.)
        );
        // The opt-out is a decision, not a failed check: it stays alone.
        let off = Preferences { hdr: false, ..bad };
        let r = OutputReport::from_luminances(&off, Some(200.), Some(200.), Err("no PQ".into()));
        assert_eq!(r.reasons, ["HDR disabled by option"]);
    }

    #[test]
    fn headroom_wording_matches_the_printed_values() {
        for (r, t, text) in [
            (
                200.,
                200.,
                "no HDR headroom (peak 200 = reference 200 cd/m²)",
            ),
            (
                200.,
                199.9,
                "no HDR headroom (peak 200 = reference 200 cd/m²)",
            ),
            (
                200.,
                150.,
                "no HDR headroom (peak 150 < reference 200 cd/m²)",
            ),
            (
                1000.,
                1000.9,
                "no HDR headroom (peak 1001 cd/m² is only 1.0009x reference 1000 cd/m², not above 1.001x)",
            ),
            (
                500.49,
                500.99,
                "no HDR headroom (peak 501 cd/m² is only 1.0010x reference 500 cd/m², not above 1.001x)",
            ),
        ] {
            assert_eq!(wayland(r, t).reasons, [text], "{r} {t}");
        }
    }

    #[test]
    fn external_checks_downgrade_a_selected_report() {
        // KWin with HDR off but software-dimmed SDR: T > R, so the rule
        // alone would select PQ. The KDE output registry says otherwise.
        let mut r = wayland(54., 200.);
        assert!(r.hdr());
        r.downgrade_to_sdr("KWin HDR is off");
        assert_eq!(r.signal, Encoding::Sdr);
        assert_eq!((r.paper_nits, r.peak_relative), (1., 1.));
        assert_eq!(r.reasons, ["KWin HDR is off"]);
        // Measurements stay as reported.
        assert_eq!(r.headroom, Some(200. / 54.));
        assert_eq!(
            (r.reference_nits, r.target_peak_nits),
            (Some(54.), Some(200.))
        );
        // An SDR report keeps its reasons and gains the new one.
        let mut r = wayland(200., 200.);
        r.downgrade_to_sdr("KWin HDR is off");
        assert_eq!(
            r.reasons,
            [
                "no HDR headroom (peak 200 = reference 200 cd/m²)",
                "KWin HDR is off"
            ]
        );
        // Backend notes after the acceptance line are kept.
        let mut r = wayland(54., 1015.);
        r.reasons.push("own image description".into());
        r.downgrade_to_sdr("KWin HDR is off");
        assert_eq!(r.reasons, ["KWin HDR is off", "own image description"]);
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
        let mut r = wayland(200., 200.);
        r.output = Some("DP-1".into());
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("\"signal\":\"sdr-srgb\""), "{json}");
        assert!(json.contains("\"output\":\"DP-1\""), "{json}");
        assert_eq!(serde_json::from_str::<OutputReport>(&json).unwrap(), r);
        let pq = serde_json::to_string(&wayland(54., 1015.).signal).unwrap();
        assert_eq!(pq, format!("\"{}\"", Encoding::Pq.name()));
    }
}
