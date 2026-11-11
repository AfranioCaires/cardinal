use cardinal_core::extra::STATUS;
use cardinal_core::shapes::{Glyph, STATUSES};
use cardinal_core::Element;

use super::*;
use crate::render::glyphs;

/// The dot color of feature status `status`: grey until started, amber while in progress, green when done.
fn status_color(s: &Style, status: &str) -> Rgba {
    match status {
        "doing" => gpui::rgb(0xe8890c),
        "done" => gpui::rgb(0x2f9e44),
        _ => s.t.ink_muted,
    }
}

/// Draws a feature tree node for element `e`: the rounded box, the status dot and the name.
pub(super) fn feature(cx: &mut Ctx, e: &Element, s: &Style) {
    let Style {
        ink, tc, fill, b, ..
    } = *s;
    let status = e.extra.get(STATUS).map_or(STATUSES[0], String::as_str);
    cx.out.push(Prim::Rect {
        r: b,
        fill: Some(fill),
        stroke: cx.stroke(ink),
        radius: glyphs::rounded_radius(b),
    });
    cx.out.push(Prim::Ellipse {
        r: glyphs::status_dot(b),
        fill: Some(status_color(s, status)),
        stroke: None,
    });
    if let Some(r) = glyphs::label_rect(Glyph::Feature, b) {
        super::shape::stacked(cx, e, r, tc, false, Align::Left);
    }
}
