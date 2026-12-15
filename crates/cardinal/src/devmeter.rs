//! The frame meter of development builds: frames drawn in the last second, the mean and the worst time a frame took
//! to lay out and paint, and the process's memory, in a corner of the window.
//!
//! It exists in debug builds and in builds with the `perf` feature, never in a release. A frame is a render of the
//! workspace, so an idle window draws nothing; the corner is refreshed a few times a second only while what it shows
//! changes, and that refresh is not counted as a frame.

#[cfg(all(any(debug_assertions, feature = "perf"), not(target_family = "wasm")))]
mod on;
#[cfg(all(any(debug_assertions, feature = "perf"), not(target_family = "wasm")))]
pub use on::*;

#[cfg(not(all(any(debug_assertions, feature = "perf"), not(target_family = "wasm"))))]
mod off;
#[cfg(not(all(any(debug_assertions, feature = "perf"), not(target_family = "wasm"))))]
pub use off::*;
