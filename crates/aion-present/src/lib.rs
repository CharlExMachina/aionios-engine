//! API-neutral presentation records shared by every native backend.
//!
//! This crate has no GPU API and no windowing dependency. A backend (Metal
//! on macOS, Vulkan on Linux) talks to its own platform and fills these
//! records, so games, proof runs and profiling read one shape everywhere.
//!
//! * [`frames`] holds GPU frame/pass timing and the present-timing record.
//! * [`hdr`] holds the HDR output selection rule and the output report.
//! * [`capability`] records, per optional feature, what was wanted, which
//!   path was selected and why.
//! * [`event`] holds portable window and input events, physical key codes
//!   and the host clock contract.
//! * [`verify`] is the CPU reference and pixel comparison over raw readback
//!   bytes used to check what a present pass actually wrote.
//!
//! Simulation crates never import this crate. Nothing here feeds back into
//! simulation state.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod capability;
pub mod event;
pub mod frames;
pub mod hdr;
pub mod verify;

pub use capability::{Capability, CapabilityReport, Want};
pub use event::{Key, PointerPhase, TimeDomain, Timed, WindowEvent, WrappingMillis};
pub use frames::{FrameTime, PassTime, PresentFlags, PresentTime, SpanError, TimingSource};
pub use hdr::{Decline, Encoding, OutputReport, Preferences, Selection};
pub use verify::{Overlay, PixelFormat, Reference, SignalCheck};
