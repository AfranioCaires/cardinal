use cardinal_core::c4::{description, name, type_line};
use cardinal_core::shapes::{Glyph, C4};
use cardinal_core::{Element, Rect};

use super::*;
use crate::render::glyphs;

/// Height of one line of a C4 description.
const DESCRIPTION_LINE: f32 = 14.0;

/// Draws C4 element `e` of kind `k`: its outline (a head over the box for people, a drum for databases, a dashed
/// frame for boundaries, greyed for external systems), then its name, type line and description.
pub(super) fn c4(cx: &mut Ctx, element: &Element, c4: C4, style: &Style) {
    let fill = [style.fill, style.tokens.header_fill][(c4 == C4::External) as usize];
    let fill = (c4 != C4::Boundary).then_some(fill);
    cx.parts(
        glyphs::parts(Glyph::C4(c4), style.bounds),
        fill,
        style.ink,
        true,
    );
    let Some(rect) = glyphs::label_rect(Glyph::C4(c4), style.bounds) else {
        return;
    };
    let muted = super::table::muted(cx, element, style);
    if c4 == C4::Boundary {
        cx.label(
            element,
            Rect::new(rect.x, rect.y, rect.w, 16.0),
            name(element),
            style.tc,
            12.5,
            true,
            Align::Left,
        );
        cx.text(
            Rect::new(rect.x, rect.y + 16.0, rect.w, 14.0),
            type_line(element),
            10.5,
            muted,
            Align::Left,
            false,
            false,
        );
        return;
    }
    let lines = super::wrap(&description(element), rect.w - 8.0, 11.0);
    let total = 18.0
        + 15.0
        + lines.len() as f32 * DESCRIPTION_LINE
        + [0.0, 4.0][!lines.is_empty() as usize];
    let mut y = rect.center().y - total / 2.0;
    cx.label(
        element,
        Rect::new(rect.x, y, rect.w, 18.0),
        name(element),
        style.tc,
        13.0,
        true,
        Align::Center,
    );
    y += 18.0;
    cx.text(
        Rect::new(rect.x, y, rect.w, 15.0),
        type_line(element),
        10.5,
        muted,
        Align::Center,
        false,
        false,
    );
    y += 19.0;
    for line in lines {
        cx.text(
            Rect::new(rect.x, y, rect.w, DESCRIPTION_LINE),
            line,
            11.0,
            style.tc,
            Align::Center,
            false,
            false,
        );
        y += DESCRIPTION_LINE;
    }
}
