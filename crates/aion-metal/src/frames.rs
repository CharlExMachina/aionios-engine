//! A GPU interval is anchored to the frame that submitted it. Never add
//! individual pass durations to estimate the frame. Work may overlap and
//! queue bubbles between passes are part of the frame's elapsed time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassTime {
    pub name: &'static str,
    pub nanoseconds: Option<u64>,
}

/// Why the timestamp query returned no usable frame interval. Individual
/// passes can still be valid. A missing query altogether has no FrameTime.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SpanError {
    Incomplete,
    InvalidPeriod,
    InvalidCounter,
    NonEnclosingStart,
    NonEnclosingEnd,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameTime {
    pub frame: u64,
    /// Earliest submission's start to the final pass's end. Covers the
    /// instrumented passes, excluding CPU staging and display scanout.
    pub span_ns: Option<u64>,
    /// Set exactly when `span_ns` is missing.
    pub span_error: Option<SpanError>,
    pub passes: Vec<PassTime>,
}

fn duration(start: u64, end: u64, period: f64) -> Option<u64> {
    // Subtract before converting so a long-running GPU counter cannot
    // lose low bits to the 53-bit mantissa.
    let ns = (end.checked_sub(start)? as f64 * period).round();
    (start != 0 && ns >= 1.0 && ns < u64::MAX as f64).then_some(ns as u64)
}

pub(crate) fn decode(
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
