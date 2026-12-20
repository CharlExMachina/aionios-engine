use crate::{
    Format,
    take::Take,
    timeline::{Moment, Rate, Schedule},
};
use aion_core::replay::{Envelope, hex};
use aion_core::world::{Catalog, Entry, Identity};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub target: String,
    pub default_scene: String,
    pub scenes: Vec<Playable>,
    pub renderer: String,
    pub qualities: Vec<String>,
    pub hdr: bool,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playable {
    pub identity: Identity,
    pub title: String,
    pub demo_ticks: Option<u64>,
}

impl Entry for Playable {
    fn identity(&self) -> &Identity {
        &self.identity
    }
}

impl Inventory {
    pub fn catalog(&self) -> Result<Catalog<Playable>> {
        let mut catalog = Catalog::new(&self.target, &self.default_scene)?;
        for entry in &self.scenes {
            catalog.add(entry.clone())?;
        }
        catalog.resolve(None)?;
        ensure!(
            !self.qualities.is_empty() && self.qualities.iter().all(|q| !q.is_empty()),
            "no rendering quality available"
        );
        Ok(catalog)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub requested: String,
    pub signal: String,
    pub encoder: String,
    pub reference_white_nits: Option<u32>,
    pub mastering_peak_nits: Option<u32>,
}

impl Output {
    pub fn requested(requested: &str) -> Result<Self> {
        ensure!(
            matches!(requested, "hdr" | "sdr"),
            "use --color hdr or --color sdr"
        );
        let hdr = requested == "hdr";
        Ok(Self {
            requested: requested.into(),
            signal: if hdr { "pq2020" } else { "srgb" }.into(),
            encoder: if hdr { String::new() } else { "libx264".into() },
            reference_white_nits: hdr.then_some(aion_color::video::REFERENCE_WHITE as u32),
            mastering_peak_nits: hdr.then_some(aion_color::video::MASTER_PEAK as u32),
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub renderer: String,
    pub scene: String,
    pub quality: String,
    pub profile: String,
    pub width: u32,
    pub height: u32,
    pub fit: String,
    pub crf: u32,
    pub fps: Option<Rate>,
    pub hud: bool,
    pub exact: bool,
    pub restyle: bool,
    pub output: Output,
}

pub const AUDIO_SIGNAL_FLOOR: f32 = 0.0001;

pub fn validate_size(width: u32, height: u32) -> Result<()> {
    ensure!(
        [width, height]
            .into_iter()
            .all(|n| (16..=8192).contains(&n) && n.is_multiple_of(2))
            && width * height <= 8192 * 4320,
        "use even dimensions from 16 to 8192 with at most 35,389,440 pixels. Try --size 1920x1080"
    );
    Ok(())
}

impl Settings {
    pub fn hdr(&self) -> bool {
        self.output.signal == "pq2020"
    }
    pub fn format(&self) -> Format {
        if self.hdr() {
            Format::P010
        } else {
            Format::Rgba
        }
    }
    pub fn frame_bytes(&self) -> Result<usize> {
        self.format().frame_bytes(self.width, self.height)
    }
    pub fn validate(&self) -> Result<()> {
        validate_size(self.width, self.height)?;
        ensure!(
            matches!(self.fit.as_str(), "pad" | "reframe"),
            "use --fit pad or reframe"
        );
        ensure!(
            self.output.signal == Output::requested(&self.output.requested)?.signal,
            "requested signal differs from selected signal"
        );
        if let Some(fps) = self.fps {
            fps.frame_rate()?;
        }
        self.frame_bytes()?;
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Render {
    pub directory: PathBuf,
    pub settings: Settings,
    pub take: Option<PathBuf>,
    pub input: Option<PathBuf>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    pub index: u64,
    pub tick: u64,
    pub bytes: usize,
    pub format: String,
    pub hash: String,
    pub pose: Option<String>,
    pub pts: u64,
    pub sample: Sampling,
    pub linear: Option<crate::source::Samples>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Sampling {
    Exact,
    Interpolated,
    Held,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub through: u64,
    pub digest: String,
    pub expected_sound: bool,
    pub presentation: Presentation,
    pub gameplay: Option<bool>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Presentation {
    pub segments: Vec<RenderedScene>,
    pub renderer: String,
    pub build: String,
    pub restyle: bool,
    pub observation: Option<Timing>,
    pub fit: String,
    pub hud: bool,
    pub quality: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RenderedScene {
    pub scene: String,
    pub tick: u64,
    pub digest: String,
    pub appearance: String,
    pub recorded_appearance: String,
    pub appearance_matched: bool,
    pub recorded_renderer: String,
    pub renderer_changed: bool,
    pub recorded_build: String,
    pub outcome: Option<bool>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub clock: String,
    pub unconfirmed: u64,
    pub discarded: u64,
}

impl Receipt {
    pub fn check(&self, take: &Take, settings: &Settings, schedule: &Schedule) -> Result<()> {
        let p = &self.presentation;
        ensure!(
            schedule.end.checked_sub(1) == Some(self.through),
            "player stopped before the selected end"
        );
        let end = take.position(Moment {
            tick: self.through,
            fraction: 0,
            denominator: 1,
        })?;
        ensure!(
            p.segments.len() == end.segment + 1
                && !p.build.is_empty()
                && p.renderer == settings.renderer
                && p.restyle == settings.restyle
                && p.fit == settings.fit
                && p.quality == settings.quality
                && p.hud == settings.hud,
            "presentation differs from request"
        );
        ensure!(
            settings.fps.is_none() == p.observation.is_some(),
            "incorrect presentation clock"
        );
        if let Some(timing) = &p.observation {
            let draws = take.observation()?;
            ensure!(
                timing.clock == "submitted"
                    && timing.discarded == draws.discarded
                    && timing.unconfirmed == draws.unconfirmed,
                "draw feedback differs from take"
            );
        }
        let mut gameplay = None;
        for (i, (result, part)) in p.segments.iter().zip(take.segments()).enumerate() {
            let last = if i == end.segment {
                end.local.tick
            } else {
                part.end() - 1
            };
            let expected = Envelope::open(part.recording())?
                .digest(last)
                .context("missing sealed gameplay digest")?;
            ensure!(
                result.scene == part.identity().scene.as_str()
                    && result.tick == last
                    && result.digest == hex(expected),
                "reported replay differs from {} at tick {last}",
                part.identity().scene
            );
            let art = part.appearance();
            ensure!(
                result.recorded_appearance == hex(art.digest)
                    && result.recorded_renderer == art.renderer
                    && result.recorded_build == art.build
                    && result.renderer_changed == (art.renderer != p.renderer)
                    && result.appearance_matched
                        == (result.appearance == result.recorded_appearance)
                    && (result.appearance_matched || settings.restyle)
                    && blake3::Hash::from_hex(&result.appearance).is_ok(),
                "appearance evidence differs for {}",
                result.scene
            );
            if let Some(outcome) = result.outcome {
                gameplay = Some(gameplay.unwrap_or(true) && outcome);
            }
        }
        ensure!(
            self.digest == p.segments[end.segment].digest && self.gameplay == gameplay,
            "inconsistent gameplay receipt"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_dimensions_include_native_eight_k_and_portrait() {
        for (w, h) in [(16, 16), (7680, 4320), (8192, 4320), (722, 406)] {
            for (width, height) in [(w, h), (h, w)] {
                validate_size(width, height).unwrap();
                assert_eq!(
                    Format::Rgba.frame_bytes(width, height).unwrap(),
                    (width * height * 4) as usize
                );
                assert_eq!(
                    Format::P010.frame_bytes(width, height).unwrap(),
                    (width * height * 3) as usize
                );
            }
        }
        for (w, h) in [
            (14, 16),
            (721, 405),
            (8194, 16),
            (8192, 4322),
            (u32::MAX, u32::MAX),
        ] {
            assert!(validate_size(w, h).is_err());
            assert!(validate_size(h, w).is_err());
        }
    }
}
