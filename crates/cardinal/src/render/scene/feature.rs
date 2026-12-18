use cardinal_core::extra::Status;
use cardinal_core::shapes::Glyph;
use cardinal_core::Element;

use super::*;
use crate::render::glyphs;

/// The dot color of feature status `status`: grey until started, the warning color while in progress, the success
/// color when done.
fn status_color(style: &Style, status: Status) -> Rgba {
    match status {
        Status::Planned => style.tokens.ink_muted,
        Status::Doing => style.tokens.warning,
        Status::Done => style.tokens.success,
    }
}

/// Draws a feature tree node for element `e`: the rounded box, the status dot and the name.
pub(super) fn feature(cx: &mut Ctx, element: &Element, style: &Style) {
    let Style {
        ink,
        tc,
        fill,
        bounds: b,
        ..
    } = *style;
    let status = Status::of(&element.extra);
    cx.out.push(Prim::Rect {
        r: b,
        fill: Some(fill),
        stroke: cx.outline(ink),
        radius: glyphs::rounded_radius(b),
    });
    cx.out.push(Prim::Ellipse {
        r: glyphs::status_dot(b),
        fill: Some(status_color(style, status)),
        stroke: None,
    });
    if let Some(rect) = glyphs::label_rect(Glyph::Feature, b) {
        super::shape::stacked(cx, element, rect, tc, false, Align::Left);
    }
}
