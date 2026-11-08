//! Drawing of links (lines) and cardinality labels.
//!
//! A link is a polyline along the route computed by `cardinal_core::layout::route`. Its ends carry arrowheads
//! in the notations that use them (not crow's-foot or UML, where the cardinality symbol decorates the end). The
//! cardinality label itself is a separate element that points to its line, so it is drawn last and
//! silently skipped if the line is gone.

use cardinal_core::layout::{self};
use cardinal_core::{Diagram, Element, ElementKind, Point, Rect};
use gpui::Rgba;

use super::*;
use crate::render::notation::{self, Notation};

/// Appends an arrowhead of 10 units length at `tip`, oriented along the direction from `from` to `tip`. Open arrowheads are an outline, closed ones are filled.
pub(super) fn arrow(cx: &mut Ctx, tip: Point, from: Point, open: bool, color: Rgba) {
    let (dx, dy) = (tip.x - from.x, tip.y - from.y);
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (ux, uy) = (dx / len, dy / len);
    let (s, w) = (10.0, 4.5);
    let base = Point::new(tip.x - ux * s, tip.y - uy * s);
    let l = Point::new(base.x - uy * w, base.y + ux * w);
    let r = Point::new(base.x + uy * w, base.y - ux * w);
    if open {
        cx.out.push(Prim::Path {
            pts: vec![l, tip, r],
            closed: false,
            fill: None,
            stroke: cx.stroke(color),
        });
    } else {
        cx.out.push(Prim::Path {
            pts: vec![l, tip, r],
            closed: true,
            fill: Some(color),
            stroke: cx.stroke(color),
        });
    }
}

/// Appends the polyline of a link and its arrowheads. Lines with fewer than two route points are skipped.
pub(super) fn line(cx: &mut Ctx, d: &Diagram, e: &Element) {
    let Some(l) = e.line() else { return };
    let pts = layout::route(d, e);
    if pts.len() < 2 {
        return;
    }
    let (ink, _) = cx.state(e.id);
    let color = e
        .style
        .border
        .map(|c| cx.adapt(rgba(c)))
        .filter(|_| !cx.p.highlight.contains(&e.id))
        .unwrap_or(ink);
    let width = (l.width * 1.2).clamp(1.0, 6.0);
    cx.out.push(Prim::Path {
        pts: pts.clone(),
        closed: false,
        fill: None,
        stroke: Some(Stroke {
            color,
            width,
            dashed: l.dashed,
        }),
    });
    let n = pts.len();
    if matches!(Notation::of(d), Notation::CrowsFoot | Notation::Uml) {
        return;
    }
    if l.a.arrow {
        arrow(cx, pts[0], pts[1], l.open_arrow, color);
    }
    if l.b.arrow {
        arrow(cx, pts[n - 1], pts[n - 2], l.open_arrow, color);
    }
}

/// Appends the cardinality label of `e`: the crow's-foot symbol when that notation is active, plus the text from [`notation::card_text`] if any.
pub(super) fn card(cx: &mut Ctx, d: &Diagram, e: &Element) {
    let ElementKind::Cardinality(c) = &e.kind else {
        return;
    };
    if c.line.and_then(|l| d.get(l)).is_none() {
        return;
    }
    let r = layout::card_rect(d, e);
    let (_, tc) = cx.state(e.id);
    let tc = if cx.p.highlight.is_empty() || cx.p.highlight.contains(&e.id) {
        cx.text_color(e, tc)
    } else {
        tc
    };
    let n = Notation::of(d);
    if n == Notation::CrowsFoot {
        let (ink, _) = cx.state(e.id);
        crows_foot(cx, d, c, ink);
    }
    let Some(text) = notation::card_text(c, n) else {
        return;
    };
    cx.text(r, text, 11.5, tc, Align::Center, false, false);
}

/// Draws the crow's-foot symbol for cardinality `c` at its end of the line.
///
/// Measured along the line from the entity edge: a fork (many) or a single bar (one) for the maximum, then a bar (minimum one) or a small open circle (minimum zero).
pub(super) fn crows_foot(cx: &mut Ctx, d: &Diagram, c: &cardinal_core::CardLabel, color: Rgba) {
    let Some((pts, at_b)) = layout::card_end(d, c) else {
        return;
    };
    let mut path = pts;
    if at_b {
        path.reverse();
    }
    let at = |a: f32, s: f32| {
        let mut left = a;
        let last = path.len() - 2;
        for (i, w) in path.windows(2).enumerate() {
            let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1e-3 {
                continue;
            }
            let (ux, uy) = (dx / len, dy / len);
            if left <= len || i == last {
                return Point::new(w[0].x + ux * left - uy * s, w[0].y + uy * left + ux * s);
            }
            left -= len;
        }
        path[0]
    };
    let stroke = cx.stroke(color);
    let many = matches!(
        c.card,
        cardinal_core::Card::ZeroMany | cardinal_core::Card::OneMany
    );
    let max = if many {
        vec![at(0.0, -7.0), at(12.0, 0.0), at(0.0, 7.0)]
    } else {
        vec![at(6.0, -7.0), at(6.0, 7.0)]
    };
    cx.out.push(Prim::Path {
        pts: max,
        closed: false,
        fill: None,
        stroke,
    });
    if c.card.min() == 1 {
        cx.out.push(Prim::Path {
            pts: vec![at(17.0, -7.0), at(17.0, 7.0)],
            closed: false,
            fill: None,
            stroke,
        });
        return;
    }
    let o = at(20.0, 0.0);
    cx.out.push(Prim::Ellipse {
        r: Rect::new(o.x - 4.0, o.y - 4.0, 8.0, 8.0),
        fill: Some(cx.p.t.sheet),
        stroke,
    });
}
