//! Capability report: for each optional feature, what was wanted, which
//! path the backend selected and why (engine principle 3, graceful
//! degradation).
//!
//! Features are identified by stable string IDs so platform-only features
//! fit without a shared enum: a Metal backend reports `metalfx_upscale`,
//! a Vulkan backend reports `anti_lag` or `descriptor_heap`, and both report
//! `hdr_output`. Well-known IDs live in [`feature`]. The selected path is
//! also a free-form stable label (for example `descriptor_heap` versus
//! `descriptor_indexing`), or `None` when the feature is not in use.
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
    /// Upscaling the scene to the output (`metalfx_spatial`, ...).
    pub const METALFX_UPSCALE: &str = "metalfx_upscale";
    /// Generated intermediate frames.
    pub const FRAME_GENERATION: &str = "frame_generation";
    /// Fractional output scale.
    pub const FRACTIONAL_SCALE: &str = "fractional_scale";
    /// Tearing (immediate) presentation.
    pub const TEARING: &str = "tearing";
    /// Variable refresh rate.
    pub const VRR: &str = "vrr";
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
    pub wanted: Want,
    /// The path in use, or `None` when the feature is not in use.
    pub selected: Option<String>,
    /// Why this path was chosen and every fallback taken, in order.
    pub reasons: Vec<String>,
}

impl Capability {
    pub fn new(feature: impl Into<String>, wanted: Want) -> Self {
        Self {
            feature: feature.into(),
            wanted,
            selected: None,
            reasons: Vec::new(),
        }
    }

    /// Record the selected path.
    pub fn select(mut self, path: impl Into<String>) -> Self {
        self.selected = Some(path.into());
        self
    }

    /// Append a reason.
    pub fn because(mut self, reason: impl Into<String>) -> Self {
        self.reasons.push(reason.into());
        self
    }

    /// Wanted as [`Want::Required`] but not in use.
    pub fn unmet(&self) -> bool {
        self.wanted == Want::Required && self.selected.is_none()
    }
}

/// Every optional feature a backend probed for one session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityReport {
    /// Backend label, for example `metal` or `vulkan`.
    pub backend: String,
    pub features: Vec<Capability>,
}

impl CapabilityReport {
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

    pub fn get(&self, feature: &str) -> Option<&Capability> {
        self.features.iter().find(|c| c.feature == feature)
    }

    /// The selected path for `feature`, if it is in use.
    pub fn selected(&self, feature: &str) -> Option<&str> {
        self.get(feature)?.selected.as_deref()
    }

    /// Required features that are not in use. Empty means the session may
    /// start; otherwise the host exits cleanly with these records' reasons.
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
                .select("descriptor_indexing")
                .because("VK_EXT_descriptor_heap not supported"),
        );
        r.record(Capability::new(feature::ANTI_LAG, Want::Off).because("off in --profile"));
        r.record(
            Capability::new(feature::PRESENT_TIMING, Want::Preferred)
                .select("wp_presentation")
                .because("VK_EXT_present_timing not supported")
                .because("timing marked compositor"),
        );
        r.record(Capability::new(feature::METALFX_UPSCALE, Want::Preferred).because("not Metal"));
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
}
