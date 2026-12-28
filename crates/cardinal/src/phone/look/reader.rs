//! The measures and colours of the approved boards for reading a document and showing its slides that the other
//! screens have no use for. What floats over a page is drawn as over the canvas: [`super::floating`].

use gpui::{rgb, rgba, BoxShadow, Rgba};

use crate::theme::Tokens;

/// The title of the reader's top bar and the rows of its menu.
pub(in crate::phone) const TEXT: f32 = 16.0;
/// The line height of [`TEXT`].
pub(in crate::phone) const TEXT_LINE: f32 = 20.0;
/// Page and slide numbers.
pub(in crate::phone) const COUNT_TEXT: f32 = 13.0;
/// The height of the pill with the page number.
pub(in crate::phone) const PILL: f32 = 32.0;

/// The desk the pages of a document lie on.
pub(in crate::phone) fn desk(tokens: &Tokens) -> Rgba {
    super::either(tokens, tokens.recessed, rgb(0x050505))
}

/// The shadow and the hairline of a page on the desk.
pub(in crate::phone) fn page_shadow() -> Vec<BoxShadow> {
    vec![
        super::layer(1.0, 2.0, 0.0, rgba(0x00000014).into()),
        super::layer(0.0, 0.0, 1.0, rgba(0x0000000D).into()),
    ]
}

/// The dark glass of the controls over a slide, the same in both themes.
pub(in crate::phone) fn glass() -> Rgba {
    rgba(0x262626EB)
}

/// The edge of [`glass`].
pub(in crate::phone) fn glass_edge() -> Rgba {
    rgba(0xFFFFFF1F)
}

/// Icons and text on [`glass`].
pub(in crate::phone) fn glass_ink() -> Rgba {
    rgb(0xF5F5F5)
}
