//! Turns a [`cardinal_core::Diagram`] into pictures.
//!
//! Rendering is split into one backend-neutral step and several backends. [`scene::build`], in the
//! `cardinal-scene` crate, converts a diagram into a flat list of drawing primitives ([`scene::Prim`]: rectangles,
//! ellipses, polylines and text) in diagram units. [`paint`] draws those primitives with GPUI for the canvas;
//! [`export`] writes them as SVG and PNG, and [`pdf`] writes a one-page PDF by hand. Everything that depends on
//! diagram semantics (Heuser symbols, cardinality labels, table layout) lives in that crate, so the canvas and every
//! export always agree on how a diagram looks.

pub use cardinal_scene::{glyphs, notation, scene, services};

/// Windows bitmaps of exported images, for the clipboard.
#[cfg(any(windows, test))]
pub mod dib;
/// The diagram stored inside exported images, and reading it back.
pub mod embed;
pub mod export;
/// Picture regression tests: every template drawn in the light and the dark theme, compared with the reference
/// images in `tests/golden`. Only the bundled fonts are used, so the pictures don't depend on the machine. A missing
/// reference is written and passes; `CARDINAL_UPDATE_GOLDEN=1` writes them all again after an intended change, and
/// a picture that differs is saved next to its reference as `*.actual.png`.
#[cfg(test)]
mod golden;
/// Less detail for the canvas when zoomed out.
pub mod lod;
pub mod paint;
pub mod pdf;
/// Decoding the images embedded in diagrams, for the canvas and the exports.
pub mod picture;

/// Excalifont, the font of hand-drawn diagrams ([`scene::HAND_FONT`]), registered at startup and embedded in exports.
pub const HAND_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/Excalifont-Regular.ttf");
/// The family of [`cardinal_core::Font::SANS_FAMILY`].
pub const SANS_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
/// The family of [`cardinal_core::Font::CODE_FAMILY`].
pub const CODE_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/FiraMono-Medium.ttf");
/// The family of [`crate::theme::MONO_FONT`], which the interface and the papers' small print use.
pub const MONO_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/AncoliaMono-Regular.ttf");

/// A scene color as GPUI paints it.
pub trait ToGpui {
    fn to_gpui(self) -> gpui::Rgba;
}

impl ToGpui for cardinal_scene::Rgba {
    fn to_gpui(self) -> gpui::Rgba {
        let cardinal_scene::Rgba { r, g, b, a } = self;
        gpui::Rgba { r, g, b, a }
    }
}

/// A GPUI color as a scene draws it.
pub trait ToScene {
    fn to_scene(self) -> cardinal_scene::Rgba;
}

impl ToScene for gpui::Rgba {
    fn to_scene(self) -> cardinal_scene::Rgba {
        let gpui::Rgba { r, g, b, a } = self;
        cardinal_scene::Rgba { r, g, b, a }
    }
}

/// `color` as GPUI paints it, converted as the scene converts it.
pub fn rgba(color: cardinal_core::Color) -> gpui::Rgba {
    scene::rgba(color).to_gpui()
}

/// The color `amount` of the way from `from` to `to`, mixed as the scene mixes.
pub fn mix(from: gpui::Rgba, to: gpui::Rgba, amount: f32) -> gpui::Rgba {
    scene::mix(from.to_scene(), to.to_scene(), amount).to_gpui()
}
