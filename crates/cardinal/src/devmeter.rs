//! The frame meter: frames drawn in the last second, the mean and the worst time a frame took to lay out and paint,
//! and the process's memory, in a corner of the window. Ctrl+Shift+F12 or the setting shows it; it is off by default.
//!
//! A frame is a render of the workspace, so an idle window draws nothing; the corner is refreshed a few times a second
//! only while what it shows changes, and that refresh is not counted as a frame. The web build has no meter.

#[cfg(not(target_family = "wasm"))]
mod on;
#[cfg(not(target_family = "wasm"))]
pub use on::*;

#[cfg(target_family = "wasm")]
mod off;
#[cfg(target_family = "wasm")]
pub use off::*;
