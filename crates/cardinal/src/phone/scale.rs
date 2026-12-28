//! The sizes, colours and shadows of the phone's boards that the desktop's tokens have no step for: phone text and
//! icons are larger, and what floats over a page sits higher.

use gpui::{point, prelude::*, px, rgb, rgba, svg, BoxShadow, Rgba};
use gpui_kit_assets::IconName;

use crate::theme::Tokens;

/// The title of a screen's top bar and the rows of a menu.
pub(super) const TEXT: f32 = 16.0;
/// The line height of [`TEXT`].
pub(super) const TEXT_LINE: f32 = 20.0;
/// Page and slide numbers.
pub(super) const COUNT_TEXT: f32 = 13.0;

/// The chevrons that go back or turn a slide.
pub(super) const CHEVRON: f32 = 24.0;
/// The other glyphs that stand alone in a button.
pub(super) const GLYPH: f32 = 22.0;
/// A glyph before the words of a menu row.
pub(super) const ROW_GLYPH: f32 = 20.0;

/// The height of the pill with the page number.
pub(super) const PILL: f32 = 32.0;
/// The width of a menu.
pub(super) const MENU_WIDTH: f32 = 232.0;

/// The icon `name` as it is drawn, `side` pixels wide. The boards draw a bare glyph on its 24 grid, without the
/// optical correction [`crate::ui::icon_sized`] gives the small icons beside text.
pub(super) fn icon(name: IconName, side: f32, color: Rgba) -> impl IntoElement {
    svg()
        .path(crate::assets::raw_path(&name.path()))
        .size(px(side))
        .flex_none()
        .text_color(color)
}

/// The desk the pages of a document lie on.
pub(super) fn desk(tokens: &Tokens) -> Rgba {
    if tokens.dark {
        rgb(0x050505)
    } else {
        tokens.recessed
    }
}

/// The fill of a menu or a pill that floats over a page.
pub(super) fn floating(tokens: &Tokens) -> Rgba {
    if tokens.dark {
        tokens.recessed
    } else {
        tokens.raised
    }
}

fn layer(y: f32, blur: f32, spread: f32, color: u32) -> BoxShadow {
    BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.0), px(y)),
        // CSS's blur is twice the gaussian's deviation, which is what GPUI takes.
        blur_radius: px(blur / 2.0),
        spread_radius: px(spread),
        inset: false,
    }
}

/// The shadow of what floats over a page.
pub(super) fn floating_shadow(tokens: &Tokens) -> Vec<BoxShadow> {
    if tokens.dark {
        vec![
            layer(8.0, 24.0, 0.0, 0x00000099),
            layer(0.0, 0.0, 1.0, 0xFFFFFF0A),
        ]
    } else {
        vec![
            layer(8.0, 24.0, 0.0, 0x0000001A),
            layer(1.0, 2.0, 0.0, 0x0000000F),
        ]
    }
}

/// The shadow and the hairline of a page on the desk.
pub(super) fn page_shadow() -> Vec<BoxShadow> {
    vec![
        layer(1.0, 2.0, 0.0, 0x00000014),
        layer(0.0, 0.0, 1.0, 0x0000000D),
    ]
}

/// The dark glass of the controls over a slide, the same in both themes.
pub(super) fn glass() -> Rgba {
    rgba(0x262626EB)
}

/// The edge of [`glass`].
pub(super) fn glass_edge() -> Rgba {
    rgba(0xFFFFFF1F)
}

/// Icons and text on [`glass`].
pub(super) fn glass_ink() -> Rgba {
    rgb(0xF5F5F5)
}
