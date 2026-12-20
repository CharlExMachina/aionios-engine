mod journal;
use crate::timeline::{Event, Moment, Rate, Source, gcd};
use aion_core::{
    replay::{Digest, Envelope, Recording, hex},
    world::Identity,
};
pub use aion_present::PresentTime;
use aion_present::TimeDomain;
use anyhow::{Context, Result, ensure};
pub use journal::Journal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAGIC: &[u8] = b"AIONTAK\x01";
const MAX_HISTORY: usize = 16 * 1024 * 1024;
pub const MAX_SEGMENTS: usize = 1024;
pub const MAX_BYTES: usize = 512 * 1024 * 1024;
pub const MAX_PAYLOAD: usize = MAX_BYTES - MAGIC.len() - blake3::OUT_LEN;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Appearance {
    pub digest: Digest,
    pub renderer: String,
    pub build: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Pause { paused: bool },
    Speed { rate: Rate },
    Camera { center: [f32; 2], zoom: f32 },
    Hud { visible: bool },
    Audio { cue: Value },
}

impl Action {
    pub fn validate(&self) -> Result<()> {
        if let Self::Camera { center, zoom } = self {
            ensure!(
                (1.0..=32.0).contains(zoom) && center.iter().all(|x| x.abs() <= 1.0 - 1.0 / zoom),
                "camera crop must fit the image at a zoom from 1 to 32"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Marker {
    pub tick: u64,
    #[serde(flatten)]
    pub action: Action,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draw {
    pub frame: u64,
    pub tick: u64,
    pub submitted_us: u64,
    pub delivery: Delivery,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Delivery {
    Unconfirmed,
    Discarded,
    Presented {
        domain: TimeDomain,
        time_ns: Option<u64>,
    },
}

impl Draw {
    pub fn submitted(frame: u64, tick: u64, submitted_us: u64) -> Self {
        Self {
            frame,
            tick,
            submitted_us,
            delivery: Delivery::Unconfirmed,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct History {
    pub events: Vec<Event>,
    pub markers: Vec<Marker>,
    pub draws: Vec<Draw>,
    pub through_us: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    appearance: Appearance,
    history: History,
    first: u64,
    end: u64,
}

#[derive(Clone, Debug)]
pub struct Segment {
    recording: std::sync::Arc<[u8]>,
    identity: Identity,
    edit: std::sync::Arc<Edit>,
    anchor: u64,
    last: u64,
}

impl Segment {
    pub fn seal<S: Serialize + Clone, C: Serialize>(
        recording: &Recording<S, C>,
        appearance: Appearance,
        history: History,
    ) -> Result<Self> {
        let edit = Edit {
            appearance,
            history,
            first: recording
                .start()
                .checked_add(1)
                .context("anchor overflow")?,
            end: recording.end().checked_add(1).context("end overflow")?,
        };
        Self::open(recording.encode()?, edit)
    }

    fn open(recording: Vec<u8>, edit: Edit) -> Result<Self> {
        let envelope = Envelope::open(&recording)?;
        let anchor = envelope.start();
        let last = envelope.end();
        ensure!(
            anchor < edit.first && edit.first < edit.end && edit.end - 1 <= last,
            "incomplete recording or invalid cut. Begin a fresh recording"
        );
        ensure!(
            !edit.appearance.renderer.is_empty() && !edit.appearance.build.is_empty(),
            "missing presentation provenance"
        );
        let history = &edit.history;
        for marker in &history.markers {
            marker.action.validate()?;
        }
        let ordered = |ticks: &mut dyn Iterator<Item = u64>| {
            let mut previous = anchor;
            for t in ticks {
                if !(previous..=last).contains(&t) {
                    return false;
                }
                previous = t;
            }
            true
        };
        ensure!(
            ordered(&mut history.events.iter().map(|e| e.tick))
                && history
                    .events
                    .iter()
                    .all(|e| e.tick > anchor && !e.name.is_empty())
                && ordered(&mut history.markers.iter().map(|m| m.tick))
                && ordered(&mut history.draws.iter().map(|d| d.tick)),
            "unordered or missing presentation history"
        );
        ensure!(
            history
                .draws
                .windows(2)
                .all(|p| p[0].frame < p[1].frame && p[0].submitted_us < p[1].submitted_us),
            "invalid draw feedback"
        );
        if let Some(end) = history.through_us {
            ensure!(
                history
                    .draws
                    .last()
                    .is_some_and(|draw| draw.submitted_us < end),
                "observation ends before final submission"
            );
        }
        let identity = envelope.identity().clone();
        Ok(Self {
            identity,
            recording: recording.into(),
            edit: std::sync::Arc::new(edit),
            anchor,
            last,
        })
    }

    pub fn cut(mut self, first: u64, end: u64) -> Result<Self> {
        ensure!(
            self.edit.first <= first && first < end && end <= self.edit.end,
            "cut outside retained gameplay"
        );
        let edit = std::sync::Arc::make_mut(&mut self.edit);
        edit.first = first;
        edit.end = end;
        Ok(self)
    }

    pub fn encoded_size(&self) -> Result<usize> {
        let n = serde_json::to_vec(self.edit.as_ref())?.len();
        ensure!(n <= MAX_HISTORY, "segment presentation history is full");
        Ok(8 + n + self.recording.len())
    }

    pub fn identity(&self) -> &Identity {
        &self.identity
    }
    pub fn appearance(&self) -> &Appearance {
        &self.edit.appearance
    }
    pub fn history(&self) -> &History {
        &self.edit.history
    }
    pub fn recording(&self) -> &[u8] {
        &self.recording
    }
    pub fn anchor(&self) -> u64 {
        self.anchor
    }
    pub fn last(&self) -> u64 {
        self.last
    }
    pub fn first(&self) -> u64 {
        self.edit.first
    }
    pub fn end(&self) -> u64 {
        self.edit.end
    }
}

#[derive(Clone, Debug)]
pub struct Take {
    segments: Vec<Segment>,
    spans: Vec<Span>,
    hz: u64,
    end: u64,
}

#[derive(Clone, Copy, Debug)]
struct Span {
    segment: usize,
    start: u64,
    end: u64,
    local: u64,
    units: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    pub segment: usize,
    pub local: Moment,
}

impl Take {
    pub fn new(segments: Vec<Segment>) -> Result<Self> {
        ensure!(
            (1..=MAX_SEGMENTS).contains(&segments.len()),
            "take needs 1 to {MAX_SEGMENTS} segments"
        );
        let target = &segments[0].identity().target;
        let mut hz = 1;
        let mut parts = Vec::new();
        for (index, s) in segments.iter().enumerate() {
            ensure!(
                &s.identity().target == target,
                "a take must use one player target"
            );
            let mut rate = Rate::new(1, 1)?;
            let mut local = s.first();
            let mut push = |from: u64, through: u64, speed: Rate| -> Result<()> {
                let n = u64::from(s.identity.hz) * speed.numerator();
                let d = speed.denominator();
                let div = gcd(n, d);
                let scale = n / div;
                hz = (hz / gcd(hz, scale))
                    .checked_mul(scale)
                    .filter(|v| *v <= 1_000_000)
                    .context("combined take clock exceeds 1 MHz")?;
                parts.push((index, from, through, scale, d / div));
                Ok(())
            };
            for m in &s.history().markers {
                if let Action::Speed { rate: next } = m.action
                    && m.tick < s.end()
                {
                    if m.tick > local {
                        push(local, m.tick, rate)?;
                        local = m.tick;
                    }
                    rate = next;
                }
            }
            push(local, s.end(), rate)?;
        }
        let mut start = 1u64;
        let mut spans = Vec::with_capacity(parts.len());
        for (segment, local, through, scale, denominator) in parts {
            let units = (hz / scale) * denominator;
            let end = (through - local)
                .checked_mul(units)
                .and_then(|n| n.checked_add(start))
                .context("take duration overflow")?;
            spans.push(Span {
                segment,
                start,
                end,
                local,
                units,
            });
            start = end;
        }
        Ok(Self {
            segments,
            spans,
            hz,
            end: start,
        })
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }
    pub fn end(&self) -> u64 {
        self.end
    }
    pub fn hz(&self) -> u64 {
        self.hz
    }

    pub fn source(&self, audio: bool) -> Source {
        let scenes=self.segments.iter().map(|s|json!({
            "scene":s.identity().scene, "gameplay":hex(s.identity.gameplay), "appearance":hex(s.appearance().digest),
            "renderer":s.appearance().renderer, "build":s.appearance().build, "first":s.first(), "end":s.end(), "hz":s.identity.hz
        })).collect::<Vec<_>>();
        Source {
            schema: 1,
            hz: self.hz,
            first: 1,
            end: self.end,
            audio,
            identity: json!({"target":self.segments[0].identity.target,"segments":scenes}),
            observed: None,
        }
    }

    pub fn observation(&self) -> Result<DrawLog> {
        let mut log = DrawLog::default();
        for (index, segment) in self.segments.iter().enumerate() {
            let history = segment.history();
            let through=history.through_us.context("missing measured draw timing. Record with a live window or --preview-fps, or select fixed timing")?;
            let end = history
                .draws
                .iter()
                .find(|d| d.tick >= segment.end())
                .map_or(through, |d| d.submitted_us);
            let mut start = None;
            for draw in &history.draws {
                let Some(tick) = self.absolute(index, draw.tick) else {
                    continue;
                };
                if draw.delivery == Delivery::Discarded {
                    log.discarded += 1;
                    continue;
                }
                let origin = *start.get_or_insert(draw.submitted_us);
                let pts = log
                    .duration_us
                    .checked_add(draw.submitted_us - origin)
                    .context("draw timing overflow")?;
                if draw.delivery == Delivery::Unconfirmed {
                    log.unconfirmed += 1;
                }
                log.points.push((tick, pts));
            }
            let first =
                start.context("no submitted draws in a selected scene. Use fixed timing")?;
            log.duration_us = log
                .duration_us
                .checked_add(end - first)
                .context("observation too long")?;
        }
        Ok(log)
    }

    pub fn position(&self, moment: Moment) -> Result<Position> {
        ensure!(
            moment.tick > 0 && moment.tick < self.end && moment.fraction < moment.denominator,
            "sample outside take"
        );
        let span = &self.spans[self.spans.partition_point(|s| s.end <= moment.tick)];
        let elapsed = moment.tick - span.start;
        let denominator = span
            .units
            .checked_mul(moment.denominator)
            .context("sample precision overflow")?;
        let fraction = (elapsed % span.units) * moment.denominator + moment.fraction;
        Ok(Position {
            segment: span.segment,
            local: Moment {
                tick: span.local + elapsed / span.units,
                fraction,
                denominator,
            },
        })
    }

    pub fn absolute(&self, segment: usize, tick: u64) -> Option<u64> {
        let index = self
            .spans
            .partition_point(|s| (s.segment, s.local) <= (segment, tick));
        let span = self.spans.get(index.checked_sub(1)?)?;
        if span.segment != segment {
            return None;
        }
        span.start
            .checked_add((tick - span.local).checked_mul(span.units)?)
            .filter(|t| *t < span.end)
    }

    pub fn events(&self) -> Vec<Event> {
        let mut events = Vec::new();
        for (index, scene) in self.segments.iter().enumerate() {
            for event in &scene.history().events {
                if let Some(tick) = self.absolute(index, event.tick) {
                    events.push(Event {
                        tick,
                        ..event.clone()
                    });
                }
            }
        }
        events
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut bytes = MAGIC.to_vec();
        for segment in &self.segments {
            let metadata = serde_json::to_vec(segment.edit.as_ref())?;
            ensure!(
                metadata.len() <= MAX_HISTORY,
                "segment presentation history is full"
            );
            for data in [metadata.as_slice(), segment.recording()] {
                ensure!(
                    bytes.len() + 4 + data.len() + blake3::OUT_LEN <= MAX_BYTES,
                    "take exceeds byte limit"
                );
                bytes.extend_from_slice(&u32::try_from(data.len())?.to_le_bytes());
                bytes.extend_from_slice(data);
            }
        }
        bytes.extend_from_slice(blake3::hash(&bytes).as_bytes());
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_BYTES
                && bytes.len() >= MAGIC.len() + blake3::OUT_LEN
                && bytes.starts_with(MAGIC),
            "unsupported take schema or size"
        );
        let (body, checksum) = bytes.split_at(bytes.len() - blake3::OUT_LEN);
        ensure!(
            blake3::hash(body).as_bytes() == checksum,
            "take checksum mismatch"
        );
        let mut data = &body[MAGIC.len()..];
        let mut segments = Vec::new();
        while !data.is_empty() {
            ensure!(segments.len() < MAX_SEGMENTS, "too many segments");
            let metadata = block(&mut data, MAX_HISTORY)?;
            let edit = serde_json::from_slice(metadata)?;
            let recording = block(&mut data, aion_core::replay::MAX_FILE_BYTES)?;
            segments.push(Segment::open(recording.to_vec(), edit)?);
        }
        Self::new(segments)
    }
}

fn block<'a>(data: &mut &'a [u8], limit: usize) -> Result<&'a [u8]> {
    let (length, rest) = data.split_first_chunk::<4>().context("incomplete take")?;
    let len = u32::from_le_bytes(*length) as usize;
    ensure!(
        len <= limit && len <= rest.len(),
        "invalid take block length"
    );
    let (block, remaining) = rest.split_at(len);
    *data = remaining;
    Ok(block)
}

#[derive(Debug, Default)]
pub struct DrawLog {
    pub points: Vec<(u64, u64)>,
    pub discarded: u64,
    pub unconfirmed: u64,
    pub duration_us: u64,
}
