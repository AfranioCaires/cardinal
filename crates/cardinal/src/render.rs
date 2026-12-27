//! Turns a [`cardinal_core::Diagram`] into pictures.
//!
//! Rendering is split into one backend-neutral step and several backends. [`scene::build`] converts a diagram
//! into a flat list of drawing primitives ([`scene::Prim`]: rectangles, ellipses, polylines and text) in
//! diagram units. [`paint`] draws those primitives with GPUI for the canvas; [`export`] writes them as SVG
//! and PNG, and [`pdf`] writes a one-page PDF by hand. Everything that depends on diagram semantics
//! (Heuser symbols, cardinality labels, table layout) lives in `scene`, [`notation`] and [`glyphs`], so
//! the canvas and every export always agree on how a diagram looks.

/// Pictures of network devices and zone frames.
pub mod devices;
/// Windows bitmaps of exported images, for the clipboard.
#[cfg(any(windows, test))]
pub mod dib;
/// The diagram stored inside exported images, and reading it back.
pub mod embed;
pub mod export;
pub mod glyphs;
/// Picture regression tests: every template drawn in the light and the dark theme, compared with the reference
/// images in `tests/golden`. Only the bundled fonts are used, so the pictures don't depend on the machine. A missing
/// reference is written and passes; `CARDINAL_UPDATE_GOLDEN=1` writes them all again after an intended change, and
/// a picture that differs is saved next to its reference as `*.actual.png`.
#[cfg(test)]
mod golden;
/// Pictures on the tiles of system design shapes.
mod icons;
/// Less detail for the canvas when zoomed out.
pub mod lod;
pub mod notation;
pub mod paint;
pub mod pdf;
/// Decoding the images embedded in diagrams, for the canvas and the exports.
pub mod picture;
pub mod scene;
/// The bundled AWS, Azure, Google Cloud and brand icons.
pub mod services;
/// The pieces of wireframes, drawn with fixed margins so they keep their look at any size.
pub mod widgets;

/// Excalifont, the font of hand-drawn diagrams ([`scene::HAND_FONT`]), registered at startup and embedded in exports.
pub const HAND_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/Excalifont-Regular.ttf");
/// The family of [`cardinal_core::Font::SANS_FAMILY`].
pub const SANS_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
/// The family of [`cardinal_core::Font::CODE_FAMILY`].
pub const CODE_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/FiraMono-Medium.ttf");
/// The family of [`crate::theme::MONO_FONT`], which the interface and the papers' small print use.
pub const MONO_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/AncoliaMono-Regular.ttf");
