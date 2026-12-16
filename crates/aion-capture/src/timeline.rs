use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SAMPLE_RATE: u64 = 48_000;
pub const MAX_FRAMES: u64 = 216_000;

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub schema: u32,
    pub hz: u64,
    pub first: u64,
    pub end: u64,
    pub audio: bool,
    pub identity: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed: Option<Observation>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Observation {
    pub frames: u64,
    pub duration_us: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy)]
#[serde(tag = "clock", rename_all = "lowercase")]
pub enum Clock {
    Fixed {
        fps: u64,
        stride: u64,
    },
    Observed {
        #[serde(rename = "durationUs")]
        duration_us: u64,
    },
}

/// One offline picture depicts the committed state after the tick at its left edge.
/// All ticks in [first,end), including the ones after the last picture, run.
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub hz: u64,
    pub first: u64,
    pub end: u64,
    pub frames: u64,
    #[serde(flatten)]
    pub clock: Clock,
    pub samples: u64,
    pub rounded_up: bool,
}
#[derive(Debug, Default, Clone, Copy)]
pub struct Range {
    pub first: Option<u64>,
    pub frames: Option<u64>,
    pub duration_ms: Option<u64>,
    pub end: Option<u64>,
}
impl Schedule {
    pub fn new(src: &Source, fps: u64, range: Range) -> Result<Self> {
        ensure!(
            src.schema == 1 && src.hz > 0 && src.hz <= 48_000 && src.first < src.end,
            "invalid source schema, tick rate or range"
        );
        ensure!(
            fps > 0 && fps <= 240 && src.hz.is_multiple_of(fps),
            "fps must divide {} Hz exactly and be in 1..=240",
            src.hz
        );
        ensure!(
            !src.audio || SAMPLE_RATE.is_multiple_of(src.hz),
            "48 kHz audio requires an integral samples-per-tick ratio"
        );
        let stride = src.hz / fps;
        let first = range.first.unwrap_or(src.first);
        let limit = range.end.unwrap_or(src.end);
        ensure!(
            first >= src.first && first < limit && limit <= src.end,
            "selection outside available ticks [{}, {})",
            src.first,
            src.end
        );
        let (frames, rounded_up) = match (range.frames, range.duration_ms) {
            (Some(n), None) => (n, false),
            (None, Some(ms)) => {
                let units = ms
                    .checked_mul(fps)
                    .ok_or_else(|| anyhow::anyhow!("duration out of range"))?;
                (units.div_ceil(1000), !units.is_multiple_of(1000))
            }
            (None, None) => {
                let ticks = limit - first;
                ensure!(
                    ticks.is_multiple_of(stride),
                    "range spans {ticks} ticks at a {stride}-tick stride. Specify --frames {} or a shorter duration",
                    ticks / stride
                );
                (ticks / stride, false)
            }
            _ => anyhow::bail!("choose --frames or --duration"),
        };
        ensure!(
            (1..=MAX_FRAMES).contains(&frames),
            "frame count must be in 1..={MAX_FRAMES}"
        );
        let ticks = frames * stride;
        ensure!(
            ticks <= limit - first,
            "requested {frames} frames exceed the available range. At most {} fit",
            (limit - first) / stride
        );
        Ok(Self {
            hz: src.hz,
            first,
            end: first + ticks,
            frames,
            clock: Clock::Fixed { fps, stride },
            samples: if src.audio {
                ticks * (SAMPLE_RATE / src.hz)
            } else {
                0
            },
            rounded_up,
        })
    }
    pub fn observed(src: &Source) -> Result<Self> {
        let obs = src
            .observed
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("missing observed timeline"))?;
        ensure!(
            src.schema == 1
                && src.hz > 0
                && src.hz <= 48000
                && src.first < src.end
                && (2..=MAX_FRAMES).contains(&obs.frames)
                && (1..=3_600_000_000).contains(&obs.duration_us),
            "invalid live observation"
        );
        Ok(Self {
            hz: src.hz,
            first: src.first,
            end: src.end,
            frames: obs.frames,
            clock: Clock::Observed {
                duration_us: obs.duration_us,
            },
            samples: if src.audio {
                (obs.duration_us * SAMPLE_RATE + 500000) / 1000000
            } else {
                0
            },
            rounded_up: false,
        })
    }
    pub fn tick(&self, index: u64) -> Option<u64> {
        match self.clock {
            Clock::Fixed { stride, .. } => self.first.checked_add(index.checked_mul(stride)?),
            Clock::Observed { .. } => None,
        }
    }
    pub fn validate(&self, frames: &[Frame]) -> Result<()> {
        ensure!(
            frames.len() as u64 == self.frames
                && (1..=MAX_FRAMES).contains(&self.frames)
                && self.first < self.end
                && (1..=SAMPLE_RATE).contains(&self.hz),
            "incorrect index length"
        );
        match self.clock {
            Clock::Fixed { stride, fps } => ensure!(
                stride > 0
                    && fps > 0
                    && stride.checked_mul(fps) == Some(self.hz)
                    && self.tick(self.frames) == Some(self.end),
                "invalid fixed-rate clock"
            ),
            Clock::Observed { duration_us } => ensure!(
                self.frames >= 2 && (1..=3_600_000_000).contains(&duration_us),
                "invalid observed clock"
            ),
        }
        for (i, f) in frames.iter().enumerate() {
            ensure!(
                f.index == i as u64 && f.tick >= self.first && f.tick < self.end,
                "invalid source index or tick at {i}"
            );
            match self.clock {
                Clock::Fixed { .. } => ensure!(
                    f.pts == f.index
                        && Some(f.tick) == self.tick(f.index)
                        && !f.pending
                        && !f.interpolated,
                    "incorrect fixed frame {i}"
                ),
                Clock::Observed { duration_us } => ensure!(
                    f.pts < duration_us
                        && if i == 0 {
                            f.pts == 0
                        } else {
                            f.pts > frames[i - 1].pts && f.tick >= frames[i - 1].tick
                        },
                    "invalid live timestamp or tick at {i}"
                ),
            }
        }
        Ok(())
    }
    pub fn sample(&self, tick: u64) -> Option<u64> {
        (matches!(self.clock, Clock::Fixed { .. })
            && self.samples > 0
            && (self.first..self.end).contains(&tick))
        .then(|| (tick - self.first) * (SAMPLE_RATE / self.hz))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub index: u64,
    pub tick: u64,
    pub pts: u64,
    pub pending: bool,
    #[serde(default)]
    pub interpolated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rgba: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p010: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pose: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub tick: u64,
    pub name: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub data: Value,
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Point {
    pub index: u64,
    pub tick: u64,
    pub pts: u64,
}
impl From<&Frame> for Point {
    fn from(f: &Frame) -> Self {
        Self {
            index: f.index,
            tick: f.tick,
            pts: f.pts,
        }
    }
}
#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "match", rename_all = "lowercase")]
pub enum Match {
    Exact { frame: Point },
    Bracketed { before: Point, after: Point },
    Unavailable,
}
/// A presented preview at the right tick is not evidence for the sealed state.
pub fn locate(frames: &[Frame], tick: u64) -> Match {
    let mut before = None;
    for frame in frames.iter().filter(|f| !f.pending && !f.interpolated) {
        match frame.tick.cmp(&tick) {
            std::cmp::Ordering::Equal => {
                return Match::Exact {
                    frame: frame.into(),
                };
            }
            std::cmp::Ordering::Less => before = Some(frame.into()),
            std::cmp::Ordering::Greater => {
                return before.map_or(Match::Unavailable, |before| Match::Bracketed {
                    before,
                    after: frame.into(),
                });
            }
        }
    }
    Match::Unavailable
}

pub(crate) fn statistics(frames: &[Frame], hz: u64) -> Value {
    let last = frames.last().unwrap();
    let mut intervals = Vec::with_capacity(frames.len());
    let mut histogram = std::collections::BTreeMap::<u64, u64>::new();
    for p in frames.windows(2) {
        intervals.push(p[1].pts - p[0].pts);
        *histogram.entry(p[1].tick - p[0].tick).or_default() += 1;
    }
    intervals.sort_unstable();
    let n = intervals.len();
    let nominal = intervals[n / 2];
    serde_json::json!({"observedFps":(n as f64)*1e6/last.pts as f64,"medianUs":nominal,
        "p95Us":intervals[(n*95).div_ceil(100)-1],"maxUs":intervals[n-1],
        "longIntervals":intervals.iter().filter(|&&us|us>nominal*3/2).count(),
        "ticksPerFrame":histogram,"pendingFrames":frames.iter().filter(|f|f.pending).count(),
        "simulationMinusWallMs":(last.tick-frames[0].tick)as f64 *1000./hz as f64-last.pts as f64/1000.})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tape() -> Source {
        Source {
            schema: 1,
            hz: 120,
            first: 1,
            end: 1501,
            audio: true,
            identity: Value::Null,
            observed: None,
        }
    }
    #[test]
    fn same_landing_at_three_divisors() {
        for (fps, k) in [(24, 51), (30, 64), (60, 127)] {
            let s = Schedule::new(
                &tape(),
                fps,
                Range {
                    first: Some(688),
                    duration_ms: Some(3000),
                    ..Range::default()
                },
            )
            .unwrap();
            assert_eq!((s.end, s.samples, s.frames), (1048, 144000, 3 * fps));
            assert_eq!(s.sample(688), Some(0));
            assert_eq!(s.sample(942), Some(101600));
            assert_eq!(s.sample(1047), Some(143600));
            assert_eq!(s.sample(1048), None);
            assert!(s.tick(k - 1).unwrap() < 942 && s.tick(k).unwrap() >= 942);
        }
    }
    #[test]
    fn no_fabricated_time() {
        for f in [0, 50, 144, 1000] {
            assert!(Schedule::new(&tape(), f, Range::default()).is_err());
        }
        let range = Range {
            duration_ms: Some(1001),
            ..Range::default()
        };
        let s = Schedule::new(&tape(), 60, range).unwrap();
        assert!(s.rounded_up);
        assert_eq!(s.frames, 61);
        for n in [0, 751, u64::MAX] {
            assert!(
                Schedule::new(
                    &tape(),
                    60,
                    Range {
                        frames: Some(n),
                        ..Range::default()
                    }
                )
                .is_err()
            );
        }
        assert!(
            Schedule::new(
                &tape(),
                60,
                Range {
                    first: Some(2),
                    ..Range::default()
                }
            )
            .is_err()
        );
    }
    #[test]
    fn live_time_is_measured_and_never_inferred_from_the_tick() {
        let mut src = tape();
        src.observed = Some(Observation {
            frames: 4,
            duration_us: 90000,
        });
        let s = Schedule::observed(&src).unwrap();
        let mut frames: Vec<_> = [(0, 100), (16000, 100), (32000, 102), (74000, 107)]
            .into_iter()
            .enumerate()
            .map(|(i, (pts, tick))| Frame {
                pts,
                tick,
                index: i as u64,
                pending: i == 1,
                interpolated: false,
                rgba: None,
                p010: None,
                pose: None,
            })
            .collect();
        s.validate(&frames).unwrap();
        assert_eq!(s.tick(1), None);
        assert_eq!(s.sample(104), None);
        assert_eq!(s.samples, 4320);
        let stats = statistics(&frames, s.hz);
        assert_eq!(stats["ticksPerFrame"]["0"], 1);
        assert_eq!(stats["longIntervals"], 1);
        assert_eq!(stats["pendingFrames"], 1);
        frames[2].pts = 16000;
        assert!(s.validate(&frames).is_err());
        frames[2].pts = 32000;
        frames[3].tick = 99;
        assert!(s.validate(&frames).is_err());
    }
    #[test]
    fn previews_cannot_claim_exact_contact() {
        let mut frames: Vec<_> = (0..3)
            .map(|i| Frame {
                index: i,
                tick: 941 + i,
                pts: i * 16,
                pending: i == 1,
                interpolated: false,
                rgba: None,
                p010: None,
                pose: None,
            })
            .collect();
        assert!(matches!(
            locate(&frames, 942),
            Match::Bracketed {
                before: Point { tick: 941, .. },
                after: Point { tick: 943, .. }
            }
        ));
        assert_eq!(locate(&frames, 944), Match::Unavailable);
        frames[1].pending = false;
        assert!(matches!(
            locate(&frames, 942),
            Match::Exact {
                frame: Point { index: 1, .. }
            }
        ));
    }
}
