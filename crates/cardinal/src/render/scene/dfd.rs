use cardinal_core::dfd::{number, yourdon};
use cardinal_core::shapes::Dfd;
use cardinal_core::{Element, Point, Rect};

use super::*;
use crate::render::glyphs;

/// Height of one line of a data flow element's name.
const LINE: f32 = 16.0;
/// Height of the number band at the top of a Gane and Sarson process.
const BAND: f32 = 26.0;
/// Width of the number box at the left of a Gane and Sarson data store.
const STORE_ID: f32 = 44.0;

/// Draws data flow element `e` of kind `k` in the notation of its diagram. Gane and Sarson: entities with a
/// shadow, processes as rounded boxes with the number in a band on top, stores open on the right with the number
/// in a box on the left. Yourdon: plain entities, processes as circles with the number above the name, stores
/// between two lines.
pub(super) fn dfd(cx: &mut Ctx, element: &Element, dfd: Dfd, style: &Style) {
    let bounds = style.bounds;
    let stroke = cx.outline(style.ink);
    let muted = super::table::muted(cx, element, style);
    let gane = !yourdon(cx.diagram);
    let text = number(element).to_string();
    match dfd {
        Dfd::Entity => {
            if gane {
                let shadow = Rect::new(bounds.x + 5.0, bounds.y + 5.0, bounds.w, bounds.h);
                path(
                    cx,
                    glyphs::rect(shadow),
                    true,
                    Some(Rgba {
                        a: 0.28,
                        ..cx.solid(style.ink)
                    }),
                    None,
                );
            }
            path(cx, glyphs::rect(bounds), true, Some(style.fill), stroke);
            name(cx, element, style, bounds.inflate(-8.0));
        }
        Dfd::Process => {
            path(
                cx,
                glyphs::rounded(bounds, 10.0f32.min(bounds.h * 0.15)),
                true,
                Some(style.fill),
                stroke,
            );
            let band = BAND.min(bounds.h * 0.4);
            path(
                cx,
                vec![
                    Point::new(bounds.x, bounds.y + band),
                    Point::new(bounds.right(), bounds.y + band),
                ],
                false,
                None,
                stroke,
            );
            cx.text(
                Rect::new(bounds.x, bounds.y + 4.0, bounds.w, band - 6.0),
                text,
                11.5,
                muted,
                Align::Center,
                false,
                true,
            );
            name(
                cx,
                element,
                style,
                Rect::new(
                    bounds.x + 8.0,
                    bounds.y + band,
                    bounds.w - 16.0,
                    bounds.h - band,
                ),
            );
        }
        Dfd::Bubble => {
            path(cx, glyphs::ellipse(bounds), true, Some(style.fill), stroke);
            let inner = Rect::new(
                bounds.x + bounds.w * 0.15,
                bounds.y + bounds.h * 0.28,
                bounds.w * 0.7,
                bounds.h * 0.62,
            );
            cx.text(
                Rect::new(bounds.x, bounds.y + bounds.h * 0.12, bounds.w, 16.0),
                text,
                11.5,
                muted,
                Align::Center,
                false,
                true,
            );
            name(cx, element, style, inner);
        }
        Dfd::Store if gane => {
            path(cx, glyphs::rect(bounds), true, Some(style.fill), None);
            let open = vec![
                Point::new(bounds.right(), bounds.y),
                Point::new(bounds.x, bounds.y),
                Point::new(bounds.x, bounds.bottom()),
                Point::new(bounds.right(), bounds.bottom()),
            ];
            path(cx, open, false, None, stroke);
            let id_w = STORE_ID.min(bounds.w * 0.35);
            path(
                cx,
                vec![
                    Point::new(bounds.x + id_w, bounds.y),
                    Point::new(bounds.x + id_w, bounds.bottom()),
                ],
                false,
                None,
                stroke,
            );
            cx.text(
                Rect::new(bounds.x, bounds.center().y - 8.0, id_w, 16.0),
                text,
                11.5,
                muted,
                Align::Center,
                false,
                true,
            );
            name(
                cx,
                element,
                style,
                Rect::new(
                    bounds.x + id_w + 8.0,
                    bounds.y,
                    bounds.w - id_w - 12.0,
                    bounds.h,
                ),
            );
        }
        Dfd::Store => {
            path(cx, glyphs::rect(bounds), true, Some(style.fill), None);
            path(
                cx,
                vec![
                    Point::new(bounds.x, bounds.y),
                    Point::new(bounds.right(), bounds.y),
                ],
                false,
                None,
                stroke,
            );
            path(
                cx,
                vec![
                    Point::new(bounds.x, bounds.bottom()),
                    Point::new(bounds.right(), bounds.bottom()),
                ],
                false,
                None,
                stroke,
            );
            name(cx, element, style, bounds.inflate(-8.0));
        }
    }
}

fn path(cx: &mut Ctx, pts: Vec<Point>, closed: bool, fill: Option<Rgba>, stroke: Option<Stroke>) {
    cx.out.push(Prim::Path {
        pts,
        closed,
        fill,
        stroke,
    });
}

/// The name of `e`, wrapped to `r` and centered in it.
fn name(cx: &mut Ctx, element: &Element, style: &Style, rect: Rect) {
    cx.centered_lines(element, rect, style.tc, 13.0, LINE);
}
