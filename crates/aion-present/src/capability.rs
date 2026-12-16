//! Capability report: for each optional feature, what was wanted, which
//! path the backend selected and why (engine principle 3, graceful
//! degradation).
//!
//! Features are identified by stable, platform-neutral string IDs: the game
//! asks for a capability (`upscale`, `frame_generation`), never for a
//! platform API. Platform-only features still fit without a shared enum: a
//! Vulkan backend reports `anti_lag` or `descriptor_heap`, every backend
//! reports `hdr_output`. Well-known IDs live in [`feature`]. The selected
//! path names the platform mechanism as a free-form stable label (for
//! example `metalfx_spatial` for `upscale`, or `descriptor_heap` versus
//! `descriptor_indexing`), or is `None` when the feature is not in use.
//!
//! A selected path either provides the feature ([`Capability::select`]) or
//! is a fallback that keeps the game running without it
//! ([`Capability::fallback`]). Only the first satisfies a
//! [`Want::Required`] request, whatever the path is called.
use serde::{Deserialize, Serialize};

/// Well-known feature IDs. Backends may report others; keep IDs
/// `snake_case` and never rename one that has shipped in a report.
pub mod feature {
    /// HDR output signal (paths such as `pq-bt2020`, `extended-linear-srgb`).
    pub const HDR_OUTPUT: &str = "hdr_output";
    /// Who declares the surface colour description (`own_description`,
    /// `reduced_description`, `wsi`).
    pub const COLOR_DESCRIPTION: &str = "color_description";
    /// Measured presentation time (`present_timing`, `wp_presentation`,
    /// `drawable_presented_time`).
    pub const PRESENT_TIMING: &str = "present_timing";
    /// Waiting for a previous present before sampling input.
    pub const PRESENT_WAIT: &str = "present_wait";
    /// Driver-side low-latency pacing (`VK_AMD_anti_lag`).
    pub const ANTI_LAG: &str = "anti_lag";
    /// GPU timestamps mapped to the host clock.
    pub const CALIBRATED_TIMESTAMPS: &str = "calibrated_timestamps";
    /// GPU pass timestamps.
    pub const GPU_TIMESTAMPS: &str = "gpu_timestamps";
    /// Descriptor model (`descriptor_heap`, `descriptor_indexing`).
    pub const DESCRIPTOR_HEAP: &str = "descriptor_heap";
    /// Upscaling the scene to the output. Paths name the mechanism
    /// (`metalfx_spatial`, `metalfx_temporal`, a Vulkan upscaler, ...).
    pub const UPSCALE: &str = "upscale";
    /// Generated intermediate frames.
    pub const FRAME_GENERATION: &str = "frame_generation";
    /// Fractional output scale.
    pub const FRACTIONAL_SCALE: &str = "fractional_scale";
    /// Tearing (immediate) presentation.
    pub const TEARING: &str = "tearing";
    /// Variable refresh rate.
    pub const VRR: &str = "vrr";

    /// Every well-known ID above, in declaration order.
    pub const ALL: &[&str] = &[
        HDR_OUTPUT,
        COLOR_DESCRIPTION,
        PRESENT_TIMING,
        PRESENT_WAIT,
        ANTI_LAG,
        CALIBRATED_TIMESTAMPS,
        GPU_TIMESTAMPS,
        DESCRIPTOR_HEAP,
        UPSCALE,
        FRAME_GENERATION,
        FRACTIONAL_SCALE,
        TEARING,
        VRR,
    ];
}

/// How much the game wants a feature.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Want {
    /// Not requested. Reported so the record says it was deliberately off.
    Off,
    /// Use it when available, fall back otherwise.
    #[default]
    Preferred,
    /// The user explicitly asked for it (`--hdr required`). Missing it is a
    /// clean failure with the recorded reasons, never a crash.
    Required,
}

/// One optional feature.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capability {
    /// Stable feature ID, see [`feature`].
    pub feature: String,
    /// How much the game wants the feature.
    pub wanted: Want,
    /// The path in use, or `None` when the feature is not in use. May be a
    /// fallback; see `satisfied`.
    pub selected: Option<String>,
    /// The selected path provides the feature itself, not a fallback.
    /// Set by [`Capability::select`], cleared by [`Capability::fallback`].
    /// A record without this field (older JSON) reads as `false`, so it can
    /// never satisfy a required feature by accident.
    #[serde(default)]
    pub satisfied: bool,
    /// Why this path was chosen and every fallback taken, in order.
    pub reasons: Vec<String>,
}

impl Capability {
    /// A record with no path selected (not in use, not satisfied) and no
    /// reasons yet.
    pub fn new(feature: impl Into<String>, wanted: Want) -> Self {
        Self {
            feature: feature.into(),
            wanted,
            selected: None,
            satisfied: false,
            reasons: Vec::new(),
        }
    }

    /// Record a path that provides the feature. Satisfies a required
    /// request. Replaces any earlier selection.
    pub fn select(mut self, path: impl Into<String>) -> Self {
        self.selected = Some(path.into());
        self.satisfied = true;
        self
    }

    /// Record a fallback path that keeps the game running without the
    /// feature (`descriptor_indexing` for `descriptor_heap`, `sdr-srgb`
    /// for `hdr_output`). A preferred feature runs on it; a required one
    /// stays unmet. Replaces any earlier selection.
    pub fn fallback(mut self, path: impl Into<String>) -> Self {
        self.selected = Some(path.into());
        self.satisfied = false;
        self
    }

    /// Append a reason.
    pub fn because(mut self, reason: impl Into<String>) -> Self {
        self.reasons.push(reason.into());
        self
    }

    /// Wanted as [`Want::Required`] and not provided: nothing selected, or
    /// only a fallback.
    pub fn unmet(&self) -> bool {
        self.wanted == Want::Required && !(self.satisfied && self.selected.is_some())
    }
}

/// Every optional feature a backend probed for one session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityReport {
    /// Backend label, for example `metal` or `vulkan`.
    pub backend: String,
    /// One record per feature ID, in the order first recorded.
    pub features: Vec<Capability>,
}

impl CapabilityReport {
    /// An empty report for `backend`.
    pub fn new(backend: impl Into<String>) -> Self {
        Self {
            backend: backend.into(),
            features: Vec::new(),
        }
    }

    /// Insert a record, replacing an earlier one with the same feature ID
    /// (a re-probe after an output change) while keeping its position.
    pub fn record(&mut self, capability: Capability) {
        match self
            .features
            .iter_mut()
            .find(|c| c.feature == capability.feature)
        {
            Some(c) => *c = capability,
            None => self.features.push(capability),
        }
    }

    /// The record for `feature` (exact, case-sensitive ID match), if one
    /// was recorded.
    pub fn get(&self, feature: &str) -> Option<&Capability> {
        self.features.iter().find(|c| c.feature == feature)
    }

    /// The selected path for `feature`, if it is in use (a fallback
    /// included; see [`Capability::satisfied`]).
    pub fn selected(&self, feature: &str) -> Option<&str> {
        self.get(feature)?.selected.as_deref()
    }

    /// Required features that are not provided ([`Capability::unmet`]).
    /// Empty means the session may start; otherwise the host exits cleanly
    /// with these records' reasons.
    pub fn unmet(&self) -> impl Iterator<Item = &Capability> {
        self.features.iter().filter(|c| c.unmet())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> CapabilityReport {
        let mut r = CapabilityReport::new("vulkan");
        r.record(
            Capability::new(feature::HDR_OUTPUT, Want::Required)
                .because("no HDR headroom (peak 200 = reference 200 cd/m²)"),
        );
        r.record(
            Capability::new(feature::DESCRIPTOR_HEAP, Want::Preferred)
                .fallback("descriptor_indexing")
                .because("VK_EXT_descriptor_heap not supported"),
        );
        r.record(Capability::new(feature::ANTI_LAG, Want::Off).because("off in --profile"));
        r.record(
            Capability::new(feature::PRESENT_TIMING, Want::Preferred)
                .fallback("wp_presentation")
                .because("VK_EXT_present_timing not supported")
                .because("timing marked compositor"),
        );
        r.record(Capability::new(feature::UPSCALE, Want::Preferred).because("no upscaler"));
        r
    }

    #[test]
    fn report_round_trips_through_json() {
        let r = sample();
        let json = serde_json::to_string_pretty(&r).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["backend"], "vulkan");
        assert_eq!(v["features"][0]["feature"], "hdr_output");
        assert_eq!(v["features"][0]["wanted"], "required");
        assert_eq!(v["features"][0]["selected"], serde_json::Value::Null);
        assert_eq!(v["features"][1]["selected"], "descriptor_indexing");
        assert_eq!(v["features"][1]["satisfied"], false);
        assert_eq!(v["features"][2]["wanted"], "off");
        assert_eq!(v["features"][3]["reasons"][1], "timing marked compositor");
        assert_eq!(serde_json::from_str::<CapabilityReport>(&json).unwrap(), r);
    }

    #[test]
    fn required_features_and_reprobes() {
        let mut r = sample();
        let unmet: Vec<_> = r.unmet().map(|c| c.feature.as_str()).collect();
        assert_eq!(unmet, ["hdr_output"]);
        assert_eq!(
            r.selected(feature::DESCRIPTOR_HEAP),
            Some("descriptor_indexing")
        );
        assert_eq!(r.selected(feature::ANTI_LAG), None);
        assert_eq!(r.selected("unknown"), None);
        r.record(Capability::new(feature::HDR_OUTPUT, Want::Required).select("pq-bt2020"));
        assert_eq!(r.unmet().count(), 0);
        assert_eq!(r.features[0].feature, feature::HDR_OUTPUT);
        assert_eq!(r.features.len(), 5);
    }

    #[test]
    fn a_fallback_never_satisfies_a_required_feature() {
        for (want, unmet) in [
            (Want::Off, false),
            (Want::Preferred, false),
            (Want::Required, true),
        ] {
            let c = Capability::new(feature::DESCRIPTOR_HEAP, want)
                .fallback("descriptor_indexing")
                .because("VK_EXT_descriptor_heap not supported");
            assert_eq!(c.unmet(), unmet, "{want:?}");
            assert!(!c.satisfied);
            let mut r = CapabilityReport::new("vulkan");
            r.record(c);
            // The game still runs on the fallback path.
            assert_eq!(
                r.selected(feature::DESCRIPTOR_HEAP),
                Some("descriptor_indexing")
            );
            assert_eq!(r.unmet().count(), usize::from(unmet), "{want:?}");
            // A successful re-probe satisfies it in place.
            r.record(Capability::new(feature::DESCRIPTOR_HEAP, want).select("descriptor_heap"));
            assert_eq!(r.unmet().count(), 0, "{want:?}");
            assert!(r.features[0].satisfied);
            // And a later re-probe can lose it again.
            r.record(
                Capability::new(feature::DESCRIPTOR_HEAP, want).fallback("descriptor_indexing"),
            );
            assert_eq!(r.unmet().count(), usize::from(unmet), "{want:?}");
        }
        // SDR recorded as the path for required HDR is a fallback.
        let sdr = Capability::new(feature::HDR_OUTPUT, Want::Required)
            .fallback("sdr-srgb")
            .because("no HDR headroom (peak 200 = reference 200 cd/m²)");
        assert!(sdr.unmet());
        // The last selection wins.
        let c = |w| Capability::new(feature::UPSCALE, w);
        assert!(!c(Want::Required).fallback("a").select("b").unmet());
        assert!(c(Want::Required).select("b").fallback("a").unmet());
        // Public fields cannot claim satisfaction without a path.
        let mut odd = c(Want::Required);
        odd.satisfied = true;
        assert!(odd.unmet());
    }

    #[test]
    fn records_without_the_satisfied_field_fail_closed() {
        let json =
            r#"{"feature":"hdr_output","wanted":"required","selected":"sdr-srgb","reasons":[]}"#;
        let c: Capability = serde_json::from_str(json).unwrap();
        assert!(!c.satisfied);
        assert!(c.unmet());
        let back = serde_json::to_value(&c).unwrap();
        assert_eq!(back["satisfied"], false);
    }

    #[test]
    fn well_known_ids_are_unique_neutral_snake_case() {
        let mut seen = std::collections::HashSet::new();
        for id in feature::ALL {
            assert!(seen.insert(id), "{id} twice");
            assert!(
                id.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                "{id}"
            );
            for brand in [
                "metal", "vk", "vulkan", "wayland", "appkit", "amd", "nvidia",
            ] {
                assert!(!id.contains(brand), "{id} names a platform API");
            }
        }
        assert_eq!(feature::UPSCALE, "upscale");
        assert_eq!(feature::ALL.len(), 13);
    }
}
