//! The frame meter of development builds: frames per second, the last and the worst frame time and the process's
//! memory, in a corner of the window.
//!
//! It exists in debug builds and in builds with the `perf` feature, never in a release. A frame is a render of the
//! workspace, so the meter adds no redraw of its own: when nothing changes, nothing is drawn and nothing is read
//! except once a second, which repaints only if what the corner shows has changed.

#[cfg(all(any(debug_assertions, feature = "perf"), not(target_family = "wasm")))]
mod on;
#[cfg(all(any(debug_assertions, feature = "perf"), not(target_family = "wasm")))]
pub use on::*;

#[cfg(not(all(any(debug_assertions, feature = "perf"), not(target_family = "wasm"))))]
mod off;
#[cfg(not(all(any(debug_assertions, feature = "perf"), not(target_family = "wasm"))))]
pub use off::*;
