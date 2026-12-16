//! Game-owned alternatives and evidence. No game, device, renderer or clock
//! is needed to read a catalog. CLI support is an optional host feature.
#![forbid(unsafe_code)]

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Domain-separated BLAKE3 over compact JSON with recursively ordered keys.
/// Use fixed units or decimal strings for measurements shared across hosts.
pub fn digest(domain: &str, data: &impl Serialize) -> Result<String> {
    fn check(v: &Value) -> Result<()> {
        match v {
            Value::Number(n) => ensure!(
                !n.is_f64(),
                "encode fractions as scaled integers or decimal strings"
            ),
            Value::Array(a) => {
                for x in a {
                    check(x)?
                }
            }
            Value::Object(m) => {
                for x in m.values() {
                    check(x)?
                }
            }
            _ => {}
        }
        Ok(())
    }
    let mut v = serde_json::to_value(data)?;
    check(&v)?;
    v.sort_all_objects();
    let mut h = blake3::Hasher::new_derive_key("aionios.experiments.v1");
    h.update(domain.as_bytes())
        .update(&[0])
        .update(&serde_json::to_vec(&v)?);
    Ok(h.finalize().to_hex().to_string())
}

fn slug(s: &str) -> Result<()> {
    ensure!(
        (1..=64).contains(&s.len())
            && s.as_bytes()[0].is_ascii_alphanumeric()
            && s.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_')),
        "expected a short lowercase identifier, got {s:?}"
    );
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub id: String,
    pub settings: Value,
    pub evidence: Value,
}

/// A trusted game's response. Keep hardware timings outside this record.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub rules: String,
    pub fixture: Value,
    pub reference: String,
    pub variants: Vec<Variant>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub project: String,
    pub experiment: String,
    pub edition: String,
    pub catalog: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub schema: u32,
    pub identity: Identity,
    pub engine: String,
    pub report: Report,
    pub seal: String,
}

#[derive(Default, Debug, Serialize, PartialEq, Eq)]
pub struct Differences {
    pub rules: bool,
    pub fixture: bool,
    pub reference: bool,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub settings: Vec<String>,
    pub evidence: Vec<String>,
}
impl Differences {
    pub fn matches(&self) -> bool {
        self == &Self::default()
    }
}

impl Report {
    fn index(&self) -> Result<BTreeMap<&str, &Variant>> {
        ensure!(
            !self.rules.trim().is_empty() && !self.fixture.is_null(),
            "missing rules or fixture"
        );
        ensure!(
            (1..=4096).contains(&self.variants.len()),
            "expected 1 to 4096 variants"
        );
        let mut by_id = BTreeMap::new();
        for v in &self.variants {
            slug(&v.id)?;
            ensure!(
                v.id != "production" && v.id != "reference",
                "reserved variant ID {}",
                v.id
            );
            ensure!(
                v.settings.as_object().is_some_and(|o| !o.is_empty())
                    && v.evidence.as_object().is_some_and(|o| !o.is_empty()),
                "missing settings or evidence for {}",
                v.id
            );
            ensure!(
                by_id.insert(v.id.as_str(), v).is_none(),
                "duplicate variant {}",
                v.id
            );
        }
        ensure!(
            by_id.contains_key(self.reference.as_str()),
            "reference variant not found"
        );
        Ok(by_id)
    }
}

impl Catalog {
    pub fn freeze(
        project: &str,
        experiment: &str,
        edition: &str,
        engine: &str,
        mut report: Report,
    ) -> Result<Self> {
        slug(experiment)?;
        slug(edition)?;
        ensure!(
            !project.trim().is_empty() && !engine.is_empty(),
            "missing project or engine"
        );
        report.index()?;
        report.variants.sort_by(|a, b| a.id.cmp(&b.id));
        let identity = Identity {
            project: project.into(),
            experiment: experiment.into(),
            edition: edition.into(),
            catalog: digest("catalog", &report)?,
        };
        let seal = digest("lock", &(&identity, engine))?;
        Ok(Self {
            schema: 1,
            identity,
            engine: engine.into(),
            report,
            seal,
        })
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 16 * 1024 * 1024, "catalog exceeds 16 MiB");
        let c: Self = serde_json::from_slice(bytes)?;
        let i = &c.identity;
        let rebuilt = Self::freeze(
            &i.project,
            &i.experiment,
            &i.edition,
            &c.engine,
            c.report.clone(),
        )?;
        ensure!(
            c == rebuilt,
            "catalog integrity failed for {}@{}",
            i.experiment,
            i.edition
        );
        Ok(c)
    }
    pub fn identity(&self) -> &Identity {
        &self.identity
    }
    pub fn variant(&self, id: &str) -> Result<&Variant> {
        self.report
            .variants
            .iter()
            .find(|v| v.id == id)
            .with_context(|| format!("unknown variant {id:?}"))
    }
    pub fn fingerprint(&self, id: &str) -> Result<String> {
        digest(
            "variant",
            &(
                &self.report.rules,
                &self.report.fixture,
                &self.variant(id)?.settings,
            ),
        )
    }
    pub fn compare(&self, actual: &Report) -> Result<Differences> {
        let previous = self.report.index()?;
        let next = actual.index()?;
        let mut d = Differences {
            rules: self.report.rules != actual.rules,
            fixture: self.report.fixture != actual.fixture,
            reference: self.report.reference != actual.reference,
            ..Default::default()
        };
        for id in previous
            .keys()
            .chain(next.keys())
            .copied()
            .collect::<BTreeSet<_>>()
        {
            match (previous.get(id), next.get(id)) {
                (Some(a), Some(b)) => {
                    if a.settings != b.settings {
                        d.settings.push(id.into())
                    }
                    if a.evidence != b.evidence {
                        d.evidence.push(id.into())
                    }
                }
                (Some(_), None) => d.removed.push(id.into()),
                (None, Some(_)) => d.added.push(id.into()),
                _ => unreachable!(),
            }
        }
        Ok(d)
    }
}

mod notebook;
pub use notebook::{Binding, MAX_NOTEBOOK_BYTES, Notebook};

#[cfg(not(target_family = "wasm"))]
mod store;
#[cfg(not(target_family = "wasm"))]
pub use store::{Approval, Choice, Decision, Evaluation, Experiment};

#[cfg(all(feature = "cli", not(target_family = "wasm")))]
mod cli;
#[cfg(all(feature = "cli", not(target_family = "wasm")))]
pub use cli::run;
