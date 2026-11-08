//! Free-form shapes of flowcharts, activity diagrams and the like.
//!
//! A shape definition in `cardinal_core::shapes` names a [`Glyph`](cardinal_core::shapes::Glyph); [`glyph_shape`] draws it
//! through [`crate::render::glyphs`]. Shapes whose id is not in the registry (typically from imported files) fall back to
//! [`outline_shape`], which uses the generic outline geometry from `cardinal_core::layout`.

use cardinal_core::layout::{self};
use cardinal_core::{Element, Point};

use super::*;

/// Draws a registered shape from its glyph parts, with the label placed by [`crate::render::glyphs::label_rect`].
pub(super) fn glyph_shape(cx: &mut Ctx, e: &Element, shape: &str, s: &Style) {
    let Style {
        ink, tc, fill, b, ..
    } = *s;
    let g = cardinal_core::shapes::glyph(shape);
    for part in crate::render::glyphs::parts(g, b) {
        let solid = part.solid;
        let bare = g == cardinal_core::shapes::Glyph::Bare;
        cx.out.push(Prim::Path {
            pts: part.pts,
            closed: part.closed,
            fill: if solid {
                Some(ink)
            } else {
                (part.closed && !bare).then_some(fill)
            },
            stroke: if bare { None } else { cx.stroke(ink) },
        });
    }
    if let Some(r) = crate::render::glyphs::label_rect(g, b) {
        let lane = g == cardinal_core::shapes::Glyph::Lane;
        let align = if lane { Align::Left } else { Align::Center };
        cx.label(e, r, &e.text, tc, 12.0, lane, align);
    }
}

/// Draws an unregistered shape as an ellipse, diamond or rectangle, with only the first line of its text as the label.
pub(super) fn outline_shape(cx: &mut Ctx, e: &Element, s: &Style) {
    let Style {
        ink, tc, fill, b, ..
    } = *s;
    match layout::outline(e) {
        layout::Outline::Ellipse(r) => cx.out.push(Prim::Ellipse {
            r,
            fill: Some(fill),
            stroke: cx.stroke(ink),
        }),
        layout::Outline::Diamond(r) => {
            let c = r.center();
            cx.out.push(Prim::Path {
                pts: vec![
                    Point::new(c.x, r.y),
                    Point::new(r.right(), c.y),
                    Point::new(c.x, r.bottom()),
                    Point::new(r.x, c.y),
                ],
                closed: true,
                fill: Some(fill),
                stroke: cx.stroke(ink),
            });
        }
        _ => cx.out.push(Prim::Rect {
            r: b,
            fill: Some(fill),
            stroke: cx.stroke(ink),
            radius: 0.0,
        }),
    }
    let first = e.text.lines().next().unwrap_or("");
    cx.label(e, b.inflate(-4.0), first, tc, 12.0, false, Align::Center);
}
