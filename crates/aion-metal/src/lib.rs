//! Opt-in native macOS presentation for Aionios games.
//!
//! * [`device`] creates a Metal-only wgpu device and refuses any other backend.
//! * [`window`] hosts an AppKit window whose content view is backed by a
//!   `CAMetalLayer`. No browser, WebView or GL context is involved.
//! * [`display`] negotiates an extended-range (EDR) float surface and records
//!   why a session fell back to SDR.
//! * [`present`] is the final output transform from relative linear Rec.709
//!   scene light onto the negotiated drawable, with a CPU reference built on
//!   `aion_color::output::View` and a readback check of the real drawable.
//! * [`timing`] collects GPU pass timestamps without stalling the frame loop.
//!
//! Simulation crates never import this crate. Presentation consumes sealed,
//! immutable views of a tick and may be omitted, recreated or fail.
pub mod device;
pub mod display;
pub mod frames;
pub mod present;
pub mod timing;
#[cfg(target_os = "macos")]
pub mod window;

pub use wgpu;
