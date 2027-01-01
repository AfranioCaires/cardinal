//! The drawing of a diagram, with no window behind it.
//!
//! [`scene::build`] turns a [`cardinal_core::Diagram`] into a flat list of primitives ([`scene::Prim`]:
//! rectangles, ellipses, polylines, text, icons and pictures) in diagram units. Everything that depends on diagram
//! semantics (Heuser symbols, cardinality labels, table layout) lives here, in [`notation`] and [`glyphs`], so every
//! painter (the desktop canvas, the SVG, PNG and PDF exports, the web) draws a diagram the same way.

/// The accent colours of the theme families.
pub mod accents;
mod color;
pub use color::{rgb, Palette, Rgba};

/// Pictures of network devices and zone frames.
pub mod devices;
pub mod glyphs;
/// Pictures on the tiles of system design shapes.
mod icons;
pub mod notation;
pub mod scene;
/// The bundled AWS, Azure, Google Cloud and brand icons.
pub mod services;
pub mod svg;
/// The theme families and their colours.
pub mod themes;
/// The pieces of wireframes, drawn with fixed margins so they keep their look at any size.
pub mod widgets;
