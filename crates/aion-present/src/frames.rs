//! GPU timing and present timing records.
//!
//! A GPU interval is anchored to the frame that submitted it. Never add
//! individual pass durations to estimate the frame. Work may overlap and
//! queue bubbles between passes are part of the frame's elapsed time.
//!
//! [`PresentTime`] records when a frame left the queue and reached the
//! display, in one host time domain, together with where the numbers came
//! from. Vulkan's `VK_EXT_present_timing`, Wayland `wp_presentation`
//! feedback and Metal drawable timing all fit this shape.
use crate::event::TimeDomain;
use serde::{Deserialize, Serialize};

/// One instrumented GPU pass of a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassTime {
    /// The pass label given when the timestamps were requested.
    pub name: &'static str,
    /// The pass's own begin-to-end interval, or `None` when its record is
    /// missing, unordered or below one nanosecond. Never zero.
    pub nanoseconds: Option<u64>,
}

/// Why the timestamp query returned no usable frame interval. Individual
/// passes can still be valid. A missing query altogether has no FrameTime.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SpanError {
    /// The frame ran out of queries or a pass record is missing.
    Incomplete,
    /// The counter period is not finite and positive.
    InvalidPeriod,
    /// A counter is zero or a pass ends before it begins.
    InvalidCounter,
    /// The first pass's begin is not the earliest counter.
    NonEnclosingStart,
    /// The last pass's end is not the latest counter.
    NonEnclosingEnd,
    /// The span is below one nanosecond or does not fit in `u64`.
    OutOfRange,
}

impl SpanError {
    /// Stable labels for host reports, independent of Rust Debug output.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Incomplete => "incomplete",
            Self::InvalidPeriod => "invalidPeriod",
            Self::InvalidCounter => "invalidCounter",
            Self::NonEnclosingStart => "nonEnclosingStart",
            Self::NonEnclosingEnd => "nonEnclosingEnd",
            Self::OutOfRange => "outOfRange",
        }
    }
}

/// One frame's GPU timing, from [`decode`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameTime {
    /// The frame (present) ID that submitted the work.
    pub frame: u64,
    /// Earliest submission's start to the final pass's end. Covers the
    /// instrumented passes, excluding CPU staging and display scanout.
    pub span_ns: Option<u64>,
    /// Set exactly when `span_ns` is missing.
    pub span_error: Option<SpanError>,
    /// Every requested pass, in request order, valid or not.
    pub passes: Vec<PassTime>,
}

fn duration(start: u64, end: u64, period: f64) -> Option<u64> {
    // Subtract before converting so a long-running GPU counter cannot
    // lose low bits to the 53-bit mantissa.
    let ns = (end.checked_sub(start)? as f64 * period).round();
    (start != 0 && ns >= 1.0 && ns < u64::MAX as f64).then_some(ns as u64)
}

/// Decode one frame's resolved timestamp pairs.
///
/// `bytes` holds one 16-byte record per name in `names`: begin and end
/// counters, little-endian `u64`. `period` is nanoseconds per counter tick.
/// `complete` is false when the frame ran out of queries. Each pass keeps
/// its own interval when valid; the frame span is reported only when every
/// record is present, ordered and enclosed by the first begin and the last
/// end, and [`FrameTime::span_error`] says why otherwise. Pure arithmetic:
/// the same bytes always give the same result on every backend.
pub fn decode(
    frame: u64,
    names: &[&'static str],
    bytes: &[u8],
    period: f64,
    complete: bool,
) -> FrameTime {
    let mut records = bytes.as_chunks::<16>().0.iter();
    let mut first = None;
    let mut last = None;
    let mut bounds = (u64::MAX, 0);
    let mut ordered = true;
    let passes = names
        .iter()
        .map(|&name| {
            let nanoseconds = records.next().and_then(|record| {
                let a = u64::from_le_bytes(record[..8].try_into().ok()?);
                let b = u64::from_le_bytes(record[8..].try_into().ok()?);
                first.get_or_insert(a);
                last = Some(b);
                bounds.0 = bounds.0.min(a);
                bounds.1 = bounds.1.max(b);
                // Equal stamps are below timer resolution. Their neighbors
                // can still bound a positive frame span.
                ordered &= a > 0 && b >= a;
                duration(a, b, period)
            });
            PassTime { name, nanoseconds }
        })
        .collect();
    let span = if !complete || names.is_empty() || bytes.len() != names.len() * 16 {
        Err(SpanError::Incomplete)
    } else if !period.is_finite() || period <= 0.0 {
        Err(SpanError::InvalidPeriod)
    } else if !ordered {
        Err(SpanError::InvalidCounter)
    } else if first != Some(bounds.0) {
        Err(SpanError::NonEnclosingStart)
    } else if last != Some(bounds.1) {
        Err(SpanError::NonEnclosingEnd)
    } else {
        duration(bounds.0, bounds.1, period).ok_or(SpanError::OutOfRange)
    };
    FrameTime {
        frame,
        span_ns: span.ok(),
        span_error: span.err(),
        passes,
    }
}

/// Where a present timestamp came from. Proof runs accept only
/// [`TimingSource::Hardware`] for latency and pacing claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimingSource {
    /// Taken from a hardware clock by the driver or display engine, for
    /// example `VK_EXT_present_timing` with the compositor's hardware-clock
    /// flags set and the stamp checked against the kernel vblank lattice.
    Hardware,
    /// Reported by the compositor or window server without hardware
    /// evidence, for example `wp_presentation` feedback alone or a Metal
    /// drawable's `presentedTime`.
    Compositor,
    /// Derived by the engine (a prediction, `now()` or a stamp that failed
    /// the lattice check). Never evidence of when pixels left the GPU.
    Estimated,
}

impl TimingSource {
    /// Stable label for reports.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Hardware => "hardware",
            Self::Compositor => "compositor",
            Self::Estimated => "estimated",
        }
    }
}

/// Presentation flags in the vocabulary of `wp_presentation` feedback.
/// A backend that cannot observe a flag leaves it `false`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PresentFlags {
    /// The update was synchronised to the display's refresh (no tearing).
    pub vsync: bool,
    /// The timestamp comes from the display hardware clock.
    pub hw_clock: bool,
    /// Completion was signalled by hardware, not estimated by software.
    pub hw_completion: bool,
    /// The buffer was scanned out directly, without a compositor copy.
    pub zero_copy: bool,
}

/// When one presented frame left the queue and reached the display.
///
/// Every timestamp is in nanoseconds in [`PresentTime::domain`]. A value the
/// backend could not observe is `None`, never zero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresentTime {
    /// The frame (present) ID, the same ID as the matching [`FrameTime`].
    pub frame: u64,
    /// Clock all timestamps in this record are expressed in, after
    /// normalisation (see [`TimeDomain::Monotonic`]). A stage observed in a
    /// clock that cannot be converted is left `None`, with the reason
    /// recorded by the backend.
    pub domain: TimeDomain,
    /// The presentation engine finished the queue operations for this
    /// present (Vulkan `QUEUE_OPERATIONS_END`).
    pub queue_ops_end_ns: Option<u64>,
    /// The first pixel of the image started scanning out (Vulkan
    /// `IMAGE_FIRST_PIXEL_OUT`, `wp_presentation` `presented`, Metal
    /// `presentedTime`).
    pub first_pixel_out_ns: Option<u64>,
    /// Refresh period of the output at the time of presentation.
    pub refresh_ns: Option<u64>,
    /// Presentation flags the backend observed.
    pub flags: PresentFlags,
    /// Where the timestamps came from.
    pub source: TimingSource,
    /// The image was never shown (replaced or discarded by the compositor).
    /// A discarded frame has no `first_pixel_out_ns`.
    pub discarded: bool,
}

impl PresentTime {
    /// An empty record: nothing observed yet.
    pub const fn new(frame: u64, domain: TimeDomain, source: TimingSource) -> Self {
        Self {
            frame,
            domain,
            queue_ops_end_ns: None,
            first_pixel_out_ns: None,
            refresh_ns: None,
            flags: PresentFlags {
                vsync: false,
                hw_clock: false,
                hw_completion: false,
                zero_copy: false,
            },
            source,
            discarded: false,
        }
    }

    /// The causal order `gpu_end <= queue_ops_end <= first_pixel_out` holds
    /// for every pair that is present. `gpu_end_ns` must be in the same
    /// domain (for example GPU timestamps mapped through calibration).
    /// Missing values are not violations; a discarded frame that claims a
    /// first pixel is. Because missing data passes, a proof must also check
    /// that the stages it relies on are present and that `source` is
    /// [`TimingSource::Hardware`].
    pub fn ordered(&self, gpu_end_ns: Option<u64>) -> bool {
        let chain = [gpu_end_ns, self.queue_ops_end_ns, self.first_pixel_out_ns];
        let mut last = None;
        for v in chain.into_iter().flatten() {
            if last.is_some_and(|l| v < l) {
                return false;
            }
            last = Some(v);
        }
        !(self.discarded && self.first_pixel_out_ns.is_some())
    }
}

#[cfg(test)]
mod present_tests {
    use super::*;

    #[test]
    fn present_order_and_serialisation() {
        let mut t = PresentTime::new(7, TimeDomain::Monotonic, TimingSource::Hardware);
        assert!(t.ordered(None));
        t.queue_ops_end_ns = Some(100);
        t.first_pixel_out_ns = Some(4_168_313);
        t.refresh_ns = Some(4_168_213);
        t.flags.vsync = true;
        t.flags.zero_copy = true;
        assert!(t.ordered(Some(90)));
        assert!(!t.ordered(Some(101)));
        t.queue_ops_end_ns = None;
        assert!(t.ordered(Some(101)));
        t.discarded = true;
        assert!(!t.ordered(None));
        t.discarded = false;
        let json = serde_json::to_string(&t).unwrap();
        assert!(json.contains("\"source\":\"hardware\""), "{json}");
        assert!(json.contains("\"domain\":\"monotonic\""), "{json}");
        assert_eq!(serde_json::from_str::<PresentTime>(&json).unwrap(), t);
        assert_eq!(TimingSource::Estimated.code(), "estimated");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn measure(values: &[u64], period: f64, complete: bool) -> FrameTime {
        let bytes: Vec<_> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        decode(33, &["draw", "present"], &bytes, period, complete)
    }

    #[test]
    fn frame_is_a_span_including_gaps_and_overlaps() {
        for (a, b) in [(140, 170), (170, 140)] {
            let t = measure(&[100, a, b, 200], 2., true);
            assert_eq!(t.frame, 33);
            assert_eq!(t.span_ns, Some(200));
            assert_eq!(t.passes[0].nanoseconds, Some((a - 100) * 2));
            assert_eq!(t.passes[1].nanoseconds, Some((200 - b) * 2));
            assert_ne!(t.span_ns, t.passes.iter().map(|p| p.nanoseconds).sum());
        }
    }

    #[test]
    fn missing_or_invalid_intervals_never_pass_as_zero() {
        for v in [
            &[1, 2, 3, 2][..],
            &[0, 2, 3, 4],
            &[1, 2],
            &[2, 3, 1, 5],
            &[1, 9, 4, 5],
            &[],
        ] {
            assert_eq!(measure(v, 1., true).span_ns, None);
        }
        for p in [f64::NAN, f64::INFINITY, 0., -1.] {
            assert_eq!(measure(&[1, 2, 3, 4], p, true).span_ns, None)
        }
        let p = measure(&[1, 2, 3, 4], 1., false);
        assert_eq!(p.span_ns, None);
        let t = measure(&[100, 100, 101, 102], 1., true);
        assert_eq!(t.passes[0].nanoseconds, None);
        assert_eq!(t.span_ns, Some(2));
    }

    #[test]
    fn explain_missing_spans_without_discarding_valid_passes() {
        for (counters, period, complete, reason) in [
            ([2, 3, 1, 5], 1.0, true, "nonEnclosingStart"),
            ([1, 9, 4, 5], 1.0, true, "nonEnclosingEnd"),
            ([1, 2, 4, 3], 1.0, true, "invalidCounter"),
            ([0, 2, 3, 4], 1.0, true, "invalidCounter"),
            ([1, 2, 3, 4], 1.0, false, "incomplete"),
            ([1, 2, 3, 4], f64::NAN, true, "invalidPeriod"),
            ([1, 1, 1, 1], 1.0, true, "outOfRange"),
        ] {
            let t = measure(&counters, period, complete);
            assert_eq!(t.span_ns, None);
            assert_eq!(t.span_error.map(SpanError::code), Some(reason));
            if reason.starts_with("nonEnclosing") {
                assert!(t.passes.iter().all(|p| p.nanoseconds.is_some()));
            }
        }
        assert_eq!(measure(&[1, 4, 2, 7], 1.0, true).span_error, None);
        assert_eq!(
            measure(&[1, 2], 1., true).span_error,
            Some(SpanError::Incomplete)
        );
    }

    #[test]
    fn subtract_before_conversion() {
        let t = u64::MAX - 100;
        let q = measure(&[t, t + 4, t + 5, t + 11], 0.25, true);
        assert_eq!(q.span_ns, Some(3));
        assert_eq!(q.passes[0].nanoseconds, Some(1));
    }
}
