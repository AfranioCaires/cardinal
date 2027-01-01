//! The editing state Cardinal's interfaces share, with no window or toolkit: the open document and its undo history,
//! the gesture in progress on the canvas, and the geometry and hit tests that drive it.

pub mod bends;
pub mod doc;
pub mod drag;
pub mod format;
pub mod geometry;
pub mod gesture;
pub mod hit;
pub mod library;
pub mod place;
pub mod props;
pub mod text_style;
pub mod tools;
pub mod touch;
pub mod view;
