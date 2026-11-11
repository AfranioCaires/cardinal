use cardinal_core::c4::{description, name, type_line};
use cardinal_core::shapes::{Glyph, C4};
use cardinal_core::{Element, Rect};

use super::*;
use crate::render::glyphs;

/// Height of one line of a C4 description.
const DESCRIPTION_LINE: f32 = 14.0;

/// Draws C4 element `e` of kind `k`: its outline (a head over the box for people, a drum for databases, a dashed
/// frame for boundaries, greyed for external systems), then its name, type line and description.
pub(super) fn c4(cx: &mut Ctx, e: &Element, k: C4, s: &Style) {
    let fill = [s.fill, s.t.header_fill][(k == C4::External) as usize];
    let stroke = cx.stroke(s.ink);
    for part in glyphs::parts(Glyph::C4(k), s.b) {
        cx.out.push(Prim::Path {
            pts: part.pts,
            closed: part.closed,
            fill: part.closed.then_some(fill).filter(|_| k != C4::Boundary),
            stroke: stroke.map(|st| Stroke {
                dash: part.dashed.then_some(DASH),
                ..st
            }),
        });
    }
    let Some(r) = glyphs::label_rect(Glyph::C4(k), s.b) else {
        return;
    };
    let muted = super::table::muted(cx, e, s);
    if k == C4::Boundary {
        cx.label(
            e,
            Rect::new(r.x, r.y, r.w, 16.0),
            name(e),
            s.tc,
            12.5,
            true,
            Align::Left,
        );
        cx.text(
            Rect::new(r.x, r.y + 16.0, r.w, 14.0),
            type_line(e),
            10.5,
            muted,
            Align::Left,
            false,
            false,
        );
        return;
    }
    let lines = super::wrap(&description(e), r.w - 8.0, 11.0);
    let total = 18.0
        + 15.0
        + lines.len() as f32 * DESCRIPTION_LINE
        + [0.0, 4.0][!lines.is_empty() as usize];
    let mut y = r.center().y - total / 2.0;
    cx.label(
        e,
        Rect::new(r.x, y, r.w, 18.0),
        name(e),
        s.tc,
        13.0,
        true,
        Align::Center,
    );
    y += 18.0;
    cx.text(
        Rect::new(r.x, y, r.w, 15.0),
        type_line(e),
        10.5,
        muted,
        Align::Center,
        false,
        false,
    );
    y += 19.0;
    for line in lines {
        cx.text(
            Rect::new(r.x, y, r.w, DESCRIPTION_LINE),
            line,
            11.0,
            s.tc,
            Align::Center,
            false,
            false,
        );
        y += DESCRIPTION_LINE;
    }
}
