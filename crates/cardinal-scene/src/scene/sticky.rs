use cardinal_core::shapes::Sticky;
use cardinal_core::{Element, Rect};

use super::*;
use crate::glyphs;

/// Height of one line of a sticky note's text.
const LINE: f32 = 16.0;
/// Ink of the writing on sticky notes, dark on the paper in both themes.
const PEN: Rgba = Rgba {
    r: 0.13,
    g: 0.14,
    b: 0.16,
    a: 1.0,
};

/// Draws Event Storming sticky note `element` of kind `sticky`: paper in the method's color (or the fill picked for it)
/// with a soft shadow, its kind written small in the corner and its text centered, with a mark on hotspots.
pub(super) fn sticky(cx: &mut Ctx, element: &Element, sticky: Sticky, style: &Style) {
    let bounds = style.bounds;
    let paper = element
        .style
        .fill
        .map_or_else(|| rgba(cardinal_core::storm::color(sticky)), rgba);
    let shadow = Rect::new(bounds.x + 2.0, bounds.y + 3.0, bounds.w, bounds.h);
    let soft = Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.16,
    };
    // Paper of the lighter colors is under 3:1 against a white sheet, so the card keeps an edge of its own; on a dark
    // sheet every paper already stands out.
    let edge = (!cx.paint.palette.dark).then_some(Stroke {
        color: Rgba { a: 0.55, ..PEN },
        width: 1.0,
        dash: None,
    });
    for (rect, fill, stroke) in [(shadow, soft, None), (bounds, paper, edge)] {
        cx.out.push(Prim::Path {
            pts: glyphs::rect(rect),
            closed: true,
            fill: Some(fill),
            stroke,
        });
    }
    let kind = cardinal_core::shapes::def(cardinal_core::storm::shape_id(sticky))
        .map_or("", |d| d.label());
    let caption = Rgba { a: 0.92, ..PEN };
    cx.text(
        Rect::new(bounds.x + 7.0, bounds.y + 5.0, bounds.w - 14.0, 12.0),
        kind,
        9.5,
        caption,
        Align::Left,
        false,
        false,
    );
    if sticky == Sticky::Hotspot {
        cx.text(
            Rect::new(bounds.right() - 20.0, bounds.y + 3.0, 14.0, 16.0),
            "!",
            14.0,
            PEN,
            Align::Center,
            false,
            true,
        );
    }
    let rect = Rect::new(
        bounds.x + 8.0,
        bounds.y + 18.0,
        bounds.w - 16.0,
        bounds.h - 24.0,
    );
    cx.centered_lines(element, rect, PEN, 13.0, LINE);
}
