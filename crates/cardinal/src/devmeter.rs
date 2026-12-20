//! The frame meter, in a corner of the window: the frames per second while something moves, the mean and the worst
//! time a frame of the last second took to build, lay out and paint, and the process's memory. Ctrl+Shift+F12 or the
//! setting shows it; it is off by default.
//!
//! A frame is a render of the workspace, so an idle window draws nothing and the rate shows `-`; the rate counts only
//! frames that follow each other closely, so a short animation reads at the rate it was drawn, up to the display's
//! refresh. The corner is refreshed a few times a second only while what it shows changes, and that refresh is not
//! counted as a frame. The cost is this thread's work on a frame, not the time the display took to show it. The web
//! build has no meter.

#[cfg(not(target_family = "wasm"))]
mod on;
#[cfg(not(target_family = "wasm"))]
pub use on::*;

#[cfg(target_family = "wasm")]
mod off;
#[cfg(target_family = "wasm")]
pub use off::*;
