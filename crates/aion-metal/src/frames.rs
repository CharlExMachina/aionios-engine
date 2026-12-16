//! GPU frame and pass timing records. The types live in
//! [`aion_present::frames`] so every backend fills the same records; they are
//! re-exported here so existing `aion_metal::frames` paths keep working.
//!
//! A GPU interval is anchored to the frame that submitted it. Never add
//! individual pass durations to estimate the frame. Work may overlap and
//! queue bubbles between passes are part of the frame's elapsed time.
pub(crate) use aion_present::frames::decode;
pub use aion_present::frames::{FrameTime, PassTime, SpanError};
