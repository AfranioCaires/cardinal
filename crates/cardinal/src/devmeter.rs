//! The frame meter, in a corner of the window: the frames drawn in the last second, the mean and the worst
//! time a frame of the last second took to build, lay out and paint, and the process's memory. Ctrl+Shift+F12 or the
//! setting shows it; it is off by default.
//!
//! A frame is a render of the workspace. The rate is how many were drawn in the last second, so it reads what the
//! window is doing now: the display's refresh while something moves, falling to zero while the window rests, since
//! GPUI draws only when something changes. The corner is refreshed a few times a second only while what it shows
//! changes, and that refresh counts as a frame only in the middle of a motion. The cost is this thread's work on a
//! frame, not the time the display took to show it. The web build has no meter.

#[cfg(not(target_family = "wasm"))]
mod on;
#[cfg(not(target_family = "wasm"))]
pub use on::*;

#[cfg(target_family = "wasm")]
mod off;
#[cfg(target_family = "wasm")]
pub use off::*;
