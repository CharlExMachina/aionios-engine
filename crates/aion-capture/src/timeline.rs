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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    numerator: u64,
    denominator: u64,
}

pub(crate) fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b > 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Rate {
    pub fn new(num: u64, den: u64) -> Result<Self> {
        ensure!(den > 0 && num > 0, "a rate needs positive terms");
        let divisor = gcd(num, den);
        let (numerator, denominator) = (num / divisor, den / divisor);
        ensure!(
            numerator <= 1_000_000 && denominator <= 1_000_000,
            "rate terms exceed one million after reduction"
        );
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn numerator(self) -> u64 {
        self.numerator
    }
    pub fn denominator(self) -> u64 {
        self.denominator
    }

    pub fn frame_rate(self) -> Result<Self> {
        ensure!(
            (self.denominator..=240 * self.denominator).contains(&self.numerator),
            "fps must be between 1 and 240. Use a number or a fraction such as 24000/1001"
        );
        Ok(self)
    }
}

impl std::fmt::Display for Rate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.denominator == 1 {
            self.numerator.fmt(f)
        } else {
            write!(f, "{}/{}", self.numerator, self.denominator)
        }
    }
}

impl std::str::FromStr for Rate {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        let (n, d) = s.split_once('/').unwrap_or((s, "1"));
        Self::new(n.parse()?, d.parse()?)
    }
}

impl Serialize for Rate {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        if self.denominator == 1 {
            s.serialize_u64(self.numerator)
        } else {
            s.collect_str(self)
        }
    }
}

impl<'de> Deserialize<'de> for Rate {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Value {
            Integer(u64),
            Fraction(String),
        }
        match Value::deserialize(d)? {
            Value::Integer(n) => Self::new(n, 1),
            Value::Fraction(s) => s.parse(),
        }
        .map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, Eq, PartialEq)]
#[serde(tag = "clock", rename_all = "lowercase")]
pub enum Clock {
    Fixed {
        fps: Rate,
        duration: [u64; 2],
    },
    Observed {
        #[serde(rename = "durationUs")]
        duration_us: u64,
    },
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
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

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct Range {
    pub first: Option<u64>,
    pub frames: Option<u64>,
    pub duration_ms: Option<u64>,
    pub end: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moment {
    pub tick: u64,
    pub fraction: u64,
    pub denominator: u64,
}

pub fn sample_boundary(ticks: u64, hz: u64) -> Result<u64> {
    ensure!(hz > 0, "invalid tick frequency");
    Ok(u64::try_from(
        ticks as u128 * SAMPLE_RATE as u128 / hz as u128,
    )?)
}

impl Schedule {
    pub fn new(src: &Source, fps: Rate, range: Range) -> Result<Self> {
        ensure!(
            src.schema == 1
                && (1..=1_000_000).contains(&src.hz)
                && src.first > 0
                && src.first < src.end,
            "invalid source schema, tick rate or range"
        );
        fps.frame_rate()?;
        let first = range.first.unwrap_or(src.first);
        let limit = range.end.unwrap_or(src.end);
        ensure!(
            first >= src.first && first < limit && limit <= src.end,
            "selection outside available ticks [{}, {})",
            src.first,
            src.end
        );
        let (num, den) = match (range.frames, range.duration_ms) {
            (Some(n), None) => (
                n.checked_mul(fps.denominator)
                    .ok_or_else(|| anyhow::anyhow!("frame range overflow"))?,
                fps.numerator,
            ),
            (None, Some(ms)) => (ms, 1000),
            (None, None) => (limit - first, src.hz),
            _ => anyhow::bail!("choose --frames or --duration"),
        };
        ensure!(
            num > 0 && num <= 3600 * den,
            "duration must fit within one hour"
        );
        let d = gcd(num, den);
        let (num, den) = (num / d, den / d);
        let tick_units = num * src.hz;
        let ticks = tick_units.div_ceil(den);
        ensure!(
            ticks <= limit - first,
            "selected time exceeds the available range. At most {} whole frames fit",
            u128::from(limit - first) * u128::from(fps.numerator)
                / (u128::from(src.hz) * u128::from(fps.denominator))
        );
        let frame_units = num * fps.numerator;
        let frame_scale = den * fps.denominator;
        let frames = frame_units.div_ceil(frame_scale);
        ensure!(
            (1..=MAX_FRAMES).contains(&frames),
            "frame count must be in 1..={MAX_FRAMES}"
        );
        let samples = if src.audio {
            let phase = (first - 1) % src.hz;
            let start = sample_boundary(phase, src.hz)?;
            let absolute = (u128::from(phase) * u128::from(den) + u128::from(tick_units))
                * u128::from(SAMPLE_RATE);
            u64::try_from(absolute / u128::from(den * src.hz))? - start
        } else {
            0
        };
        Ok(Self {
            hz: src.hz,
            first,
            end: first + ticks,
            frames,
            samples,
            clock: Clock::Fixed {
                fps,
                duration: [num, den],
            },
            rounded_up: !frame_units.is_multiple_of(frame_scale),
        })
    }

    pub fn observed(src: &Source) -> Result<Self> {
        let obs = src
            .observed
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("missing observed timeline"))?;
        ensure!(
            src.schema == 1
                && (1..=1_000_000).contains(&src.hz)
                && src.first > 0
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
                sample_boundary(obs.duration_us, 1_000_000)?
            } else {
                0
            },
            rounded_up: false,
        })
    }

    pub fn moment(&self, index: u64) -> Option<Moment> {
        let Clock::Fixed { fps, .. } = self.clock else {
            return None;
        };
        if index >= self.frames {
            return None;
        }
        let units = index.checked_mul(self.hz)?.checked_mul(fps.denominator)?;
        let tick = self.first.checked_add(units / fps.numerator)?;
        (tick < self.end).then_some(Moment {
            tick,
            fraction: units % fps.numerator,
            denominator: fps.numerator,
        })
    }

    pub fn tick(&self, index: u64) -> Option<u64> {
        self.moment(index).map(|m| m.tick)
    }

    pub fn validate_clock(&self) -> Result<()> {
        ensure!(
            (1..=MAX_FRAMES).contains(&self.frames)
                && self.first > 0
                && self.first < self.end
                && (1..=1_000_000).contains(&self.hz),
            "incorrect index length"
        );
        match self.clock {
            Clock::Fixed {
                fps,
                duration: [n, d],
            } => {
                fps.frame_rate()?;
                ensure!(
                    d > 0
                        && d <= 1_000_000
                        && n > 0
                        && n <= 3600 * d
                        && (n * fps.numerator).div_ceil(d * fps.denominator) == self.frames
                        && (n * self.hz).div_ceil(d) == self.end - self.first
                        && self.rounded_up
                            == !(n * fps.numerator).is_multiple_of(d * fps.denominator),
                    "invalid fixed-rate clock"
                );
            }
            Clock::Observed { duration_us } => ensure!(
                self.frames >= 2 && (1..=3_600_000_000).contains(&duration_us),
                "invalid observed clock"
            ),
        }
        Ok(())
    }

    pub fn check_source(&self, source: &Source, rate: Option<Rate>) -> Result<()> {
        self.validate_clock()?;
        ensure!(
            self.first >= source.first && self.end <= source.end && self.hz == source.hz,
            "schedule outside take"
        );
        match self.clock {
            Clock::Fixed {
                fps,
                duration: [n, d],
            } => {
                ensure!(Some(fps) == rate, "schedule differs from requested rate");
                let start = u128::from(self.first - 1) * u128::from(d);
                let end = start + u128::from(n) * u128::from(self.hz);
                let samples =
                    |v: u128| v * u128::from(SAMPLE_RATE) / (u128::from(d) * u128::from(self.hz));
                let total = if source.audio {
                    samples(end) - samples(start)
                } else {
                    0
                };
                ensure!(
                    u128::from(self.samples) == total,
                    "audio schedule differs from picture duration"
                );
            }
            Clock::Observed { .. } => ensure!(
                rate.is_none() && self == &Self::observed(source)?,
                "schedule differs from observation"
            ),
        }
        Ok(())
    }

    pub fn validate(&self, frames: &[Frame]) -> Result<()> {
        self.validate_clock()?;
        ensure!(frames.len() as u64 == self.frames, "incorrect index length");
        for (i, f) in frames.iter().enumerate() {
            ensure!(
                f.index == i as u64 && (self.first..self.end).contains(&f.tick),
                "invalid source index or tick at {i}"
            );
            match self.clock {
                Clock::Fixed { .. } => {
                    let moment = self
                        .moment(f.index)
                        .ok_or_else(|| anyhow::anyhow!("invalid frame index"))?;
                    ensure!(
                        f.pts == f.index
                            && f.tick == moment.tick
                            && !f.pending
                            && !(f.held && f.interpolated),
                        "incorrect fixed frame {i}"
                    );
                }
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
        if !matches!(self.clock, Clock::Fixed { .. })
            || self.samples == 0
            || !(self.first..self.end).contains(&tick)
        {
            return None;
        }
        Some(
            sample_boundary(tick - 1, self.hz).ok()?
                - sample_boundary(self.first - 1, self.hz).ok()?,
        )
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
    pub held: bool,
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
pub fn locate(frames: &[Frame], tick: u64) -> Match {
    let mut before = None;
    for frame in frames
        .iter()
        .filter(|f| !f.pending && !f.interpolated && !f.held)
    {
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

pub fn statistics(frames: &[Frame], hz: u64) -> Value {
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
                Rate::new(fps, 1).unwrap(),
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
        assert!(Rate::new(0, 1).is_err());
        assert!(Rate::new(1, 0).is_err());
        assert!(Rate::new(1000, 1).unwrap().frame_rate().is_err());
        let fps = Rate::new(60, 1).unwrap();
        let range = Range {
            duration_ms: Some(1001),
            ..Range::default()
        };
        let s = Schedule::new(&tape(), fps, range).unwrap();
        assert!(s.rounded_up);
        assert_eq!((s.frames, s.samples, s.end), (61, 48048, 122));
        for n in [0, 751, u64::MAX] {
            assert!(
                Schedule::new(
                    &tape(),
                    fps,
                    Range {
                        frames: Some(n),
                        ..Range::default()
                    }
                )
                .is_err()
            );
        }
        let mut source = tape();
        source.hz = 119;
        let s = Schedule::new(
            &source,
            "24000/1001".parse().unwrap(),
            Range {
                first: Some(3),
                frames: Some(72),
                ..Range::default()
            },
        )
        .unwrap();
        assert_eq!(s.samples, 144144);
        let m = s.moment(71).unwrap();
        assert_eq!((m.tick - 3) * m.denominator + m.fraction, 71 * 119 * 1001);
        let high = Schedule::new(&tape(), Rate::new(144, 1).unwrap(), Range::default()).unwrap();
        assert_eq!(high.frames, 1800);
        assert_eq!(high.moment(1).unwrap().fraction, 120);
        assert_eq!(high.tick(0), high.tick(1));
        let encoded = serde_json::to_vec(&s).unwrap();
        assert_eq!(serde_json::from_slice::<Schedule>(&encoded).unwrap(), s);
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
                held: false,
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
                held: false,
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
