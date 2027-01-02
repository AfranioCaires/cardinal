//! The editing state Cardinal's interfaces share, with no window or toolkit: the open document and its undo history,
//! the gesture in progress on the canvas, and the geometry and hit tests that drive it.

pub mod bends;
pub mod check;
pub mod clip;
pub mod comments;
pub mod doc;
pub mod drag;
pub mod fields;
pub mod find;
pub mod format;
pub mod geometry;
pub mod gesture;
pub mod hit;
pub mod kinds;
pub mod library;
pub mod links;
pub mod normalize;
pub mod offer;
pub mod optics;
pub mod pictures;
pub mod place;
pub mod props;
pub mod selection;
pub mod services;
pub mod slides;
pub mod sql;
/// Ready-made diagrams to start from.
pub mod templates;
pub mod text_form;
pub mod text_style;
pub mod tools;
pub mod touch;
pub mod view;
pub mod writing;
