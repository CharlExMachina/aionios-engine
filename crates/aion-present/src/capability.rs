use serde::{Deserialize, Serialize};

pub mod feature {
    pub const HDR_OUTPUT: &str = "hdr_output";
    pub const COLOR_DESCRIPTION: &str = "color_description";
    pub const PRESENT_TIMING: &str = "present_timing";
    pub const PRESENT_WAIT: &str = "present_wait";
    pub const ANTI_LAG: &str = "anti_lag";
    pub const CALIBRATED_TIMESTAMPS: &str = "calibrated_timestamps";
    pub const GPU_TIMESTAMPS: &str = "gpu_timestamps";
    pub const DESCRIPTOR_HEAP: &str = "descriptor_heap";
    pub const UPSCALE: &str = "upscale";
    pub const FRAME_GENERATION: &str = "frame_generation";
    pub const FRACTIONAL_SCALE: &str = "fractional_scale";
    pub const TEARING: &str = "tearing";
    pub const VRR: &str = "vrr";
    pub const VSYNC: &str = "vsync";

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
        VSYNC,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Want {
    Off,
    #[default]
    Preferred,
    Required,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capability {
    pub feature: String,
    pub wanted: Want,
    pub selected: Option<String>,
    pub satisfied: bool,
    pub reasons: Vec<String>,
}

impl Capability {
    pub fn new(feature: impl Into<String>, wanted: Want) -> Self {
        Self {
            feature: feature.into(),
            wanted,
            selected: None,
            satisfied: false,
            reasons: Vec::new(),
        }
    }

    pub fn select(mut self, path: impl Into<String>) -> Self {
        self.selected = Some(path.into());
        self.satisfied = true;
        self
    }

    pub fn fallback(mut self, path: impl Into<String>) -> Self {
        self.selected = Some(path.into());
        self.satisfied = false;
        self
    }

    pub fn unmet(&self) -> bool {
        self.wanted == Want::Required && !(self.satisfied && self.selected.is_some())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityReport {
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

    pub fn selected(&self, feature: &str) -> Option<&str> {
        self.get(feature)?.selected.as_deref()
    }

    pub fn unmet(&self) -> impl Iterator<Item = &Capability> {
        self.features.iter().filter(|c| c.unmet())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    trait Because {
        fn because(self, reason: &str) -> Self;
    }

    impl Because for Capability {
        fn because(mut self, reason: &str) -> Self {
            self.reasons.push(reason.into());
            self
        }
    }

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
            assert_eq!(
                r.selected(feature::DESCRIPTOR_HEAP),
                Some("descriptor_indexing")
            );
            assert_eq!(r.unmet().count(), usize::from(unmet), "{want:?}");
            r.record(Capability::new(feature::DESCRIPTOR_HEAP, want).select("descriptor_heap"));
            assert_eq!(r.unmet().count(), 0, "{want:?}");
            assert!(r.features[0].satisfied);
            r.record(
                Capability::new(feature::DESCRIPTOR_HEAP, want).fallback("descriptor_indexing"),
            );
            assert_eq!(r.unmet().count(), usize::from(unmet), "{want:?}");
        }
        let sdr = Capability::new(feature::HDR_OUTPUT, Want::Required)
            .fallback("sdr-srgb")
            .because("no HDR headroom (peak 200 = reference 200 cd/m²)");
        assert!(sdr.unmet());
        let c = |w| Capability::new(feature::UPSCALE, w);
        assert!(!c(Want::Required).fallback("a").select("b").unmet());
        assert!(c(Want::Required).select("b").fallback("a").unmet());
        let mut odd = c(Want::Required);
        odd.satisfied = true;
        assert!(odd.unmet());
    }

    #[test]
    fn records_without_the_satisfied_field_do_not_decode() {
        let json =
            r#"{"feature":"hdr_output","wanted":"required","selected":"sdr-srgb","reasons":[]}"#;
        let err = serde_json::from_str::<Capability>(json).unwrap_err();
        assert!(
            err.to_string().contains("missing field `satisfied`"),
            "{err}"
        );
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
        assert_eq!(feature::ALL.len(), 14);
    }
}
