use cardinal_core::shapes::Sticky;
use cardinal_core::{Element, Rect};

use super::*;
use crate::render::glyphs;

/// Height of one line of a sticky note's text.
const LINE: f32 = 16.0;
/// Ink of the writing on sticky notes, dark on the paper in both themes.
const PEN: Rgba = Rgba {
    r: 0.13,
    g: 0.14,
    b: 0.16,
    a: 1.0,
};

/// Draws Event Storming sticky note `e` of kind `k`: paper in the method's color (or the fill picked for it) with
/// a soft shadow, its kind written small in the corner and its text centered, with a mark on hotspots.
pub(super) fn sticky(cx: &mut Ctx, e: &Element, k: Sticky, s: &Style) {
    let b = s.b;
    let paper = e
        .style
        .fill
        .map_or_else(|| rgba(cardinal_core::storm::color(k)), rgba);
    let shadow = Rect::new(b.x + 2.0, b.y + 3.0, b.w, b.h);
    let soft = Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.16,
    };
    for (r, fill) in [(shadow, soft), (b, paper)] {
        cx.out.push(Prim::Path {
            pts: glyphs::rect(r),
            closed: true,
            fill: Some(fill),
            stroke: None,
        });
    }
    let kind =
        cardinal_core::shapes::def(cardinal_core::storm::shape_id(k)).map_or("", |d| d.label());
    let caption = Rgba { a: 0.6, ..PEN };
    cx.text(
        Rect::new(b.x + 7.0, b.y + 5.0, b.w - 14.0, 12.0),
        kind,
        9.5,
        caption,
        Align::Left,
        false,
        false,
    );
    if k == Sticky::Hotspot {
        cx.text(
            Rect::new(b.right() - 20.0, b.y + 3.0, 14.0, 16.0),
            "!",
            14.0,
            PEN,
            Align::Center,
            false,
            true,
        );
    }
    let r = Rect::new(b.x + 8.0, b.y + 18.0, b.w - 16.0, b.h - 24.0);
    let lines: Vec<String> = e
        .text
        .lines()
        .flat_map(|l| super::wrap(l.trim(), r.w, 13.0))
        .collect();
    let mut y = r.center().y - lines.len() as f32 * LINE / 2.0;
    for line in lines {
        cx.label(
            e,
            Rect::new(r.x, y, r.w, LINE),
            &line,
            PEN,
            13.0,
            false,
            Align::Center,
        );
        y += LINE;
    }
}
