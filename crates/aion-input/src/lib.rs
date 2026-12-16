//! Optional input primitives. No device enumeration, clock, window or scheduler
//! is required for simulation. Host bindings supply per-source action snapshots.
//! The optional browser adapter ships with this crate. Its ES module path is
//! available under `package.metadata.aionios.web-input` in Cargo metadata.
#![cfg_attr(not(all(feature = "apple", target_os = "macos")), no_std)]
#![deny(unsafe_code)]

mod axis;
pub mod pad;
mod time;
pub use axis::{Axis, Edge, Hold};
pub use time::{Queue, Rejected, Sample, Timeline};

#[cfg(all(feature = "apple", target_os = "macos"))]
#[allow(unsafe_code)]
pub mod apple;
