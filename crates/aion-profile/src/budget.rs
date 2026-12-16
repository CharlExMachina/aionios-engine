//! The sampling unit is a single timed GPU interval. Timing nested render
//! passes, CPU submission, or waiting for a fence cannot supply that interval.
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Measurement {
    schema: u32,
    pub target: String,
    backend: String,
    device: String,
    device_kind: String,
    timer: String,
    scope: String,
    sections: Vec<Section>,
    details: Value,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Section {
    name: String,
    draws: u64,
    // One entry per attempted query. Null marks any disjoint, skipped,
    // dropped or unresolved query. No synthetic zeroes or interpolated gaps.
    gpu_ns: Vec<Option<u64>>,
    #[serde(default)]
    context: Value,
}

fn percentile(sorted: &[u64], q: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let i = (sorted.len() - 1) as f64 * q;
    let lo = sorted[i.floor() as usize] as f64;
    let hi = sorted[i.ceil() as usize] as f64;
    Some((lo + (hi - lo) * i.fract()) / 1_000_000.0)
}

impl Measurement {
    pub fn analyze(&self, fps: u32) -> Result<Value> {
        ensure!((1..=1000).contains(&fps), "fps must be between 1 and 1000");
        ensure!(
            self.schema == 1
                && !self.target.is_empty()
                && !self.backend.is_empty()
                && !self.device.is_empty()
                && !self.sections.is_empty(),
            "invalid GPU measurement header"
        );
        ensure!(
            matches!(
                self.device_kind.as_str(),
                "hardware" | "software" | "unknown"
            ),
            "invalid device kind"
        );
        ensure!(
            matches!(
                self.timer.as_str(),
                "elapsed" | "timestamp" | "command-buffer" | "none"
            ),
            "invalid GPU timer"
        );
        ensure!(
            matches!(self.scope.as_str(), "frame" | "partial" | "none"),
            "invalid GPU scope"
        );
        let mut seen = BTreeSet::new();
        let mut rows = Vec::new();
        let mut valid = true;
        let mut over = false;
        let budget_ms = 1000.0 / f64::from(fps);
        for s in &self.sections {
            ensure!(
                !s.name.trim().is_empty() && seen.insert(&s.name),
                "invalid or duplicate section"
            );
            ensure!(
                s.gpu_ns.len() as u64 <= s.draws,
                "more GPU attempts than draws in {}",
                s.name
            );
            let mut samples: Vec<_> = s.gpu_ns.iter().flatten().copied().collect();
            ensure!(
                samples.is_empty()
                    || (self.timer != "none" && self.scope != "none" && !samples.contains(&0)),
                "invalid GPU samples in {}",
                s.name
            );
            samples.sort_unstable();
            let n = samples.len();
            let attempts = s.gpu_ns.len();
            let sufficient = n >= 30 && n * 100 >= attempts * 95;
            let p95 = percentile(&samples, 0.95);
            valid &= sufficient;
            over |= p95.is_some_and(|ms| ms > budget_ms);
            let misses = samples
                .iter()
                .filter(|&&ns| u128::from(ns) * u128::from(fps) > 1_000_000_000)
                .count();
            rows.push(json!({
                "name":s.name, "draws":s.draws, "attempted":attempts, "valid":n,
                "sufficient":sufficient, "gpuMs":{"p50":percentile(&samples,0.5),
                "p95":p95,"p99":percentile(&samples,0.99)}, "samplesOverBudget":misses,
                "context":s.context,
            }));
        }
        let measured = valid && self.device_kind == "hardware";
        let verdict = if self.timer == "none" || self.scope == "none" {
            "unavailable"
        } else if self.device_kind == "software" {
            "software"
        } else if self.device_kind != "hardware" {
            "unidentified-device"
        } else if !valid {
            "insufficient"
        } else if self.scope != "frame" {
            "partial"
        } else if over {
            "over-budget"
        } else {
            "within-budget"
        };
        Ok(
            json!({"target":self.target, "backend":self.backend,"device":self.device,
            "deviceKind":self.device_kind,"timer":self.timer,"scope":self.scope,
            "fps":fps,"budgetMs":budget_ms,"hardwareMeasured":measured,
            "verdict":verdict,"sections":rows,"details":self.details}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Measurement {
        serde_json::from_value(
            json!({"schema":1,"target":"test","backend":"fixture","device":"fixture",
            "deviceKind":"hardware","timer":"elapsed","scope":"frame","details":{},
            "sections":[{"name":"scene","draws":200,"gpuNs":vec![16_666_666;100]}]}),
        )
        .unwrap()
    }
    #[test]
    fn no_rounding_to_meet_budget() {
        let mut m = sample();
        assert_eq!(m.analyze(60).unwrap()["verdict"], "within-budget");
        m.sections[0].gpu_ns[94..].fill(Some(16_666_667));
        let r = m.analyze(60).unwrap();
        assert_eq!(r["verdict"], "over-budget");
        assert_eq!(r["sections"][0]["samplesOverBudget"], 6);
        assert_eq!(m.analyze(30).unwrap()["verdict"], "within-budget");
    }
    #[test]
    fn never_substitute_unknown_or_partial_measurements() {
        let mut m = sample();
        m.sections[0].gpu_ns[..5].fill(None);
        assert_eq!(m.analyze(60).unwrap()["verdict"], "within-budget");
        m.sections[0].gpu_ns[5] = None;
        assert_eq!(m.analyze(60).unwrap()["verdict"], "insufficient");
        m.sections[0].gpu_ns.clear();
        m.timer = "none".into();
        let r = m.analyze(60).unwrap();
        assert!(r["sections"][0]["gpuMs"]["p95"].is_null());
        assert_eq!(r["verdict"], "unavailable");
        let mut m = sample();
        m.scope = "partial".into();
        assert_eq!(m.analyze(60).unwrap()["verdict"], "partial");
        m.device_kind = "software".into();
        assert_eq!(m.analyze(60).unwrap()["hardwareMeasured"], false);
        m.sections[0].gpu_ns[0] = Some(0);
        assert!(m.analyze(60).is_err());
    }
    #[test]
    fn reject_duplicate_or_missing_scenes_and_too_few_samples() {
        let mut m = sample();
        m.sections[0].gpu_ns.truncate(29);
        assert_eq!(m.analyze(60).unwrap()["verdict"], "insufficient");
        m.sections.push(sample().sections.remove(0));
        assert!(m.analyze(60).is_err());
        m.sections.clear();
        assert!(m.analyze(60).is_err());
    }
}
