//! The editing state Cardinal's interfaces share, with no window or toolkit: the open document and its undo history,
//! the gesture in progress on the canvas, and the geometry and hit tests that drive it.

pub mod bends;
pub mod doc;
pub mod drag;
pub mod geometry;
pub mod gesture;
pub mod hit;
