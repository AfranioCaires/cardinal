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
pub(super) fn dfd(cx: &mut Ctx, e: &Element, k: Dfd, s: &Style) {
    let b = s.b;
    let stroke = cx.stroke(s.ink);
    let muted = super::table::muted(cx, e, s);
    let gane = !yourdon(cx.d);
    let n = number(e).to_string();
    match k {
        Dfd::Entity => {
            if gane {
                let shadow = Rect::new(b.x + 5.0, b.y + 5.0, b.w, b.h);
                path(
                    cx,
                    glyphs::rect(shadow),
                    true,
                    Some(Rgba { a: 0.28, ..s.ink }),
                    None,
                );
            }
            path(cx, glyphs::rect(b), true, Some(s.fill), stroke);
            name(cx, e, s, b.inflate(-8.0));
        }
        Dfd::Process => {
            path(
                cx,
                glyphs::rounded(b, 10.0f32.min(b.h * 0.15)),
                true,
                Some(s.fill),
                stroke,
            );
            let band = BAND.min(b.h * 0.4);
            path(
                cx,
                vec![
                    Point::new(b.x, b.y + band),
                    Point::new(b.right(), b.y + band),
                ],
                false,
                None,
                stroke,
            );
            cx.text(
                Rect::new(b.x, b.y + 4.0, b.w, band - 6.0),
                n,
                11.5,
                muted,
                Align::Center,
                false,
                true,
            );
            name(
                cx,
                e,
                s,
                Rect::new(b.x + 8.0, b.y + band, b.w - 16.0, b.h - band),
            );
        }
        Dfd::Bubble => {
            path(cx, glyphs::ellipse(b), true, Some(s.fill), stroke);
            let inner = Rect::new(b.x + b.w * 0.15, b.y + b.h * 0.28, b.w * 0.7, b.h * 0.62);
            cx.text(
                Rect::new(b.x, b.y + b.h * 0.12, b.w, 16.0),
                n,
                11.5,
                muted,
                Align::Center,
                false,
                true,
            );
            name(cx, e, s, inner);
        }
        Dfd::Store if gane => {
            path(cx, glyphs::rect(b), true, Some(s.fill), None);
            let open = vec![
                Point::new(b.right(), b.y),
                Point::new(b.x, b.y),
                Point::new(b.x, b.bottom()),
                Point::new(b.right(), b.bottom()),
            ];
            path(cx, open, false, None, stroke);
            let id_w = STORE_ID.min(b.w * 0.35);
            path(
                cx,
                vec![
                    Point::new(b.x + id_w, b.y),
                    Point::new(b.x + id_w, b.bottom()),
                ],
                false,
                None,
                stroke,
            );
            cx.text(
                Rect::new(b.x, b.center().y - 8.0, id_w, 16.0),
                n,
                11.5,
                muted,
                Align::Center,
                false,
                true,
            );
            name(
                cx,
                e,
                s,
                Rect::new(b.x + id_w + 8.0, b.y, b.w - id_w - 12.0, b.h),
            );
        }
        Dfd::Store => {
            path(cx, glyphs::rect(b), true, Some(s.fill), None);
            path(
                cx,
                vec![Point::new(b.x, b.y), Point::new(b.right(), b.y)],
                false,
                None,
                stroke,
            );
            path(
                cx,
                vec![
                    Point::new(b.x, b.bottom()),
                    Point::new(b.right(), b.bottom()),
                ],
                false,
                None,
                stroke,
            );
            name(cx, e, s, b.inflate(-8.0));
        }
    }
}

/// Pushes the path through `pts`.
fn path(cx: &mut Ctx, pts: Vec<Point>, closed: bool, fill: Option<Rgba>, stroke: Option<Stroke>) {
    cx.out.push(Prim::Path {
        pts,
        closed,
        fill,
        stroke,
    });
}

/// The name of `e`, wrapped to `r` and centered in it.
fn name(cx: &mut Ctx, e: &Element, s: &Style, r: Rect) {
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
            s.tc,
            13.0,
            false,
            Align::Center,
        );
        y += LINE;
    }
}
