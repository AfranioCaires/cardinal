//! Drawing of links (lines) and cardinality labels.
//!
//! A link is a polyline along the route computed by `cardinal_core::layout::route`. Its ends carry arrowheads
//! in the notations that use them (not crow's-foot or UML, where the cardinality symbol decorates the end). The
//! cardinality label itself is a separate element that points to its line, so it is drawn last and
//! silently skipped if the line is gone. UML lines may instead carry a [`Marker`] and a label at each end,
//! and in UML diagrams their text is drawn beside the middle of the route.

use cardinal_core::layout::{self};
use cardinal_core::{Diagram, DiagramKind, Element, ElementKind, LineEnd, Marker, Point, Rect};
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
    let mut pts = layout::drawn_route(d, e);
    if pts.len() < 2 {
        return;
    }
    if d.kind == DiagramKind::Excalidraw {
        if l.a.element.is_some() {
            trim_start(&mut pts);
        }
        if l.b.element.is_some() {
            pts.reverse();
            trim_start(&mut pts);
            pts.reverse();
        }
    }
    let path = if l.jumps {
        layout::hops(&pts, &cx.drawn_lines)
    } else {
        pts.clone()
    };
    cx.drawn_lines.push(pts.clone());
    let (ink, _) = cx.state(e.id);
    let color = e
        .style
        .border
        .map(|c| cx.adapt(rgba(c)))
        .filter(|_| !cx.p.highlight.contains(&e.id))
        .unwrap_or(ink);
    let width = if d.kind == DiagramKind::Excalidraw {
        l.width
    } else {
        (l.width * 1.2).clamp(1.0, 6.0)
    };
    cx.out.push(Prim::Path {
        pts: path,
        closed: false,
        fill: None,
        stroke: Some(Stroke {
            color,
            width,
            dash: super::line_dash(e, l.dashed),
        }),
    });
    let n = pts.len();
    if matches!(Notation::of(d), Notation::CrowsFoot | Notation::Uml) {
        return;
    }
    let (_, tc) = cx.state(e.id);
    let tc = cx.text_color(e, tc);
    let board = (d.kind == DiagramKind::Excalidraw).then_some(width);
    let reach = [0.0, 30.0][(l.bends == cardinal_core::Bends::Curved) as usize];
    let ends = [
        (&l.a, pts[0], back_along(pts.iter(), reach)),
        (&l.b, pts[n - 1], back_along(pts.iter().rev(), reach)),
    ];
    for (end, tip, from) in ends {
        decorate(cx, end, tip, from, l.open_arrow, color, board);
        end_label(cx, &end.label, tip, from, tc);
    }
    if !e.text.trim().is_empty() {
        middle_label(cx, e, &pts, tc);
    }
}

/// Excalidraw's binding gap between a bound arrow and its shape: FIXED_BINDING_DISTANCE is 5 at its stroke width 2,
/// our width 1.
const GAP: f32 = 5.0;

/// Cuts [`GAP`] off the start of polyline `pts`, along the line, unless it is too short to spare it.
fn trim_start(pts: &mut Vec<Point>) {
    let total: f32 = pts
        .windows(2)
        .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
        .sum();
    if total < GAP * 3.0 {
        return;
    }
    let mut left = GAP;
    while pts.len() > 1 {
        let (a, b) = (pts[0], pts[1]);
        let len = (b.x - a.x).hypot(b.y - a.y);
        if len > left {
            pts[0] = Point::new(
                a.x + (b.x - a.x) / len * left,
                a.y + (b.y - a.y) / len * left,
            );
            return;
        }
        left -= len;
        pts.remove(0);
    }
}

/// The point of the polyline `pts`, walked from its first point, at least `reach` away from that first point, or
/// its second point when `reach` is zero; the last point when the line is shorter.
fn back_along<'a>(mut pts: impl Iterator<Item = &'a Point>, reach: f32) -> Point {
    let tip = *pts.next().expect("a drawn line has two points");
    let mut last = tip;
    for p in pts {
        last = *p;
        if (p.x - tip.x).hypot(p.y - tip.y) >= reach {
            return last;
        }
    }
    last
}

/// Draws the marker of `end` at `tip`, or its arrowhead when it has no marker. `board` is the stroke width on
/// Excalidraw boards, whose arrowheads follow Excalidraw's proportions.
fn decorate(
    cx: &mut Ctx,
    end: &LineEnd,
    tip: Point,
    from: Point,
    open: bool,
    color: Rgba,
    board: Option<f32>,
) {
    if !end.marker.is_none() {
        marker(cx, tip, from, end.marker, color);
        return;
    }
    match (end.arrow, board) {
        (false, _) => {}
        (true, None) => arrow(cx, tip, from, open, color),
        (true, Some(width)) => board_arrow(cx, tip, from, open, color, width),
    }
}

/// Appends an arrowhead drawn the way Excalidraw draws it: two separate strokes for an open head, a filled
/// triangle otherwise.
fn board_arrow(cx: &mut Ctx, tip: Point, from: Point, open: bool, color: Rgba, width: f32) {
    // Excalidraw's getArrowheadPoints: "arrow" is 25 long at 20 degrees, "triangle" 15 at 25, and neither grows
    // past half of the last segment.
    let (size, angle) = [(15.0f32, 25.0f32), (25.0, 20.0)][open as usize];
    let (dx, dy) = (tip.x - from.x, tip.y - from.y);
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    let s = size.min(len * 0.5);
    let back = (-dx / len * s, -dy / len * s);
    let side = |deg: f32| {
        let (sin, cos) = deg.to_radians().sin_cos();
        Point::new(
            tip.x + back.0 * cos - back.1 * sin,
            tip.y + back.0 * sin + back.1 * cos,
        )
    };
    let (l, r) = (side(-angle), side(angle));
    let stroke = Some(Stroke {
        color,
        width,
        dash: None,
    });
    if open {
        for p in [l, r] {
            cx.out.push(Prim::Path {
                pts: vec![p, tip],
                closed: false,
                fill: None,
                stroke,
            });
        }
        return;
    }
    cx.out.push(Prim::Path {
        pts: vec![tip, l, r],
        closed: true,
        fill: Some(color),
        stroke,
    });
}

/// Unit vector from `from` to `tip` and its left-hand perpendicular.
fn axes(tip: Point, from: Point) -> ((f32, f32), (f32, f32)) {
    let (dx, dy) = (tip.x - from.x, tip.y - from.y);
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    let u = (dx / len, dy / len);
    (u, (-u.1, u.0))
}

/// The crow's-foot pieces of an ER marker: whether it has a fork, where its bars cross the line, and where its
/// circle sits, all measured back from the tip.
fn crow_parts(m: Marker) -> Option<(bool, &'static [f32], Option<f32>)> {
    match m {
        Marker::One => Some((false, &[10.0], None)),
        Marker::MandatoryOne => Some((false, &[6.0, 12.0], None)),
        Marker::Many => Some((true, &[], None)),
        Marker::OneOrMany => Some((true, &[17.0], None)),
        Marker::ZeroOrMany => Some((true, &[], Some(20.0))),
        Marker::ZeroOrOne => Some((false, &[6.0], Some(18.0))),
        Marker::None | Marker::Triangle | Marker::Diamond | Marker::FilledDiamond => None,
    }
}

/// Appends a crow's-foot end marker with its fork opening at `tip`.
fn crow_marker(
    cx: &mut Ctx,
    at: impl Fn(f32, f32) -> Point,
    parts: (bool, &[f32], Option<f32>),
    color: Rgba,
) {
    let (fork, bars, circle) = parts;
    let stroke = cx.stroke(color);
    let open = |pts: Vec<Point>| Prim::Path {
        pts,
        closed: false,
        fill: None,
        stroke,
    };
    if fork {
        cx.out
            .push(open(vec![at(0.0, -7.0), at(12.0, 0.0), at(0.0, 7.0)]));
    }
    for &d in bars {
        cx.out.push(open(vec![at(d, -7.0), at(d, 7.0)]));
    }
    if let Some(d) = circle {
        let o = at(d, 0.0);
        cx.out.push(Prim::Ellipse {
            r: Rect::new(o.x - 4.0, o.y - 4.0, 8.0, 8.0),
            fill: Some(cx.p.t.sheet),
            stroke,
        });
    }
}

/// Appends an end marker with its point at `tip`: a 14-unit hollow triangle, an 18-unit diamond that is hollow or
/// filled, or a crow's-foot cardinality.
fn marker(cx: &mut Ctx, tip: Point, from: Point, m: Marker, color: Rgba) {
    let (u, n) = axes(tip, from);
    let at = move |back: f32, side: f32| {
        Point::new(
            tip.x - u.0 * back + n.0 * side,
            tip.y - u.1 * back + n.1 * side,
        )
    };
    if let Some(parts) = crow_parts(m) {
        crow_marker(cx, at, parts, color);
        return;
    }
    let (pts, fill) = match m {
        Marker::None
        | Marker::One
        | Marker::MandatoryOne
        | Marker::Many
        | Marker::OneOrMany
        | Marker::ZeroOrMany
        | Marker::ZeroOrOne => return,
        Marker::Triangle => (vec![tip, at(14.0, 8.0), at(14.0, -8.0)], cx.p.t.sheet),
        Marker::Diamond => (
            vec![tip, at(9.0, 6.0), at(18.0, 0.0), at(9.0, -6.0)],
            cx.p.t.sheet,
        ),
        Marker::FilledDiamond => (vec![tip, at(9.0, 6.0), at(18.0, 0.0), at(9.0, -6.0)], color),
    };
    cx.out.push(Prim::Path {
        pts,
        closed: true,
        fill: Some(fill),
        stroke: cx.stroke(color),
    });
}

/// Draws an end label 22 units back from `tip` along the line and 11 units to its side.
fn end_label(cx: &mut Ctx, text: &str, tip: Point, from: Point, color: Rgba) {
    if text.trim().is_empty() {
        return;
    }
    let (u, n) = axes(tip, from);
    let c = Point::new(
        tip.x - u.0 * 22.0 + n.0 * 11.0,
        tip.y - u.1 * 22.0 + n.1 * 11.0,
    );
    let r = Rect::new(c.x - 50.0, c.y - 7.0, 100.0, 14.0);
    cx.text(r, text.trim(), 11.0, color, Align::Center, false, false);
}

/// Draws the line's text beside the point halfway along `pts`: above a mostly horizontal segment, to the right
/// of a mostly vertical one.
fn middle_label(cx: &mut Ctx, e: &Element, pts: &[Point], color: Rgba) {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total / 2.0;
    for w in pts.windows(2) {
        let len = w[0].distance(w[1]);
        if left > len {
            left -= len;
            continue;
        }
        let (u, _) = axes(w[1], w[0]);
        let mid = Point::new(w[0].x + u.0 * left, w[0].y + u.1 * left);
        let text = e.text.replace('\n', " ");
        if u.0.abs() < 0.5 {
            let r = Rect::new(mid.x + 8.0, mid.y - 7.0, 200.0, 14.0);
            cx.label(e, r, &text, color, 11.5, false, Align::Left);
            return;
        }
        let r = Rect::new(mid.x - 100.0, mid.y - 17.0, 200.0, 14.0);
        cx.label(e, r, &text, color, 11.5, false, Align::Center);
        return;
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
