//! Drawing of links (lines) and cardinality labels.
//!
//! A link is a polyline along the route computed by `cardinal_core::layout::route`. Its ends carry arrowheads
//! in the notations that use them (not crow's-foot or UML, where the cardinality symbol decorates the end). The
//! cardinality label itself is a separate element that points to its line, so it is drawn last and
//! silently skipped if the line is gone. UML lines may instead carry a [`Marker`] and a label at each end,
//! and in UML diagrams their text is drawn beside the middle of the route.

use cardinal_core::layout::{self};
use cardinal_core::{Diagram, Element, ElementKind, LineEnd, Marker, Point, Rect, TextAlign};
use gpui::Rgba;

use super::*;
use crate::render::notation::{self, Notation};

/// Appends an arrowhead of 10 units length at `tip`, oriented along the direction from `from` to `tip`. Open arrowheads are an outline, closed ones are filled.
pub(super) fn arrow(cx: &mut Ctx, tip: Point, from: Point, open: bool, color: Rgba) {
    cx.out.push(Prim::Path {
        pts: head(tip, from),
        closed: !open,
        fill: (!open).then_some(color),
        stroke: cx.stroke(color),
    });
}

/// The corners of the arrowhead at `tip` of a line that comes from `from`: one wing, the tip and the other wing.
fn head(tip: Point, from: Point) -> Vec<Point> {
    let ((ux, uy), _) = axes(tip, from);
    let (length, w) = (10.0, 4.5);
    let base = Point::new(tip.x - ux * length, tip.y - uy * length);
    let left = Point::new(base.x - uy * w, base.y + ux * w);
    let right = Point::new(base.x + uy * w, base.y - ux * w);
    vec![left, tip, right]
}

/// The plain arrowheads of the line `element` along `route`, drawn again with `stroke` to outline them.
pub(crate) fn arrowheads(element: &Element, route: &[Point], stroke: Stroke) -> Vec<Prim> {
    let (Some(line), [first, second, ..], [.., before, last]) = (element.line(), route, route)
    else {
        return Vec::new();
    };
    let open = line.open_arrow;
    [(&line.a, *first, *second), (&line.line_end, *last, *before)]
        .into_iter()
        .filter(|(end, ..)| end.arrow && end.marker.is_none())
        .map(|(_, tip, from)| Prim::Path {
            pts: head(tip, from),
            closed: !open,
            fill: (!open).then_some(stroke.color),
            stroke: Some(stroke),
        })
        .collect()
}

/// Appends the polyline of a link and its arrowheads. Lines with fewer than two route points are skipped.
pub(super) fn line(cx: &mut Ctx, diagram: &Diagram, element: &Element) {
    let Some(line) = element.line() else { return };
    let mut pts = layout::drawn_route(diagram, element);
    if pts.len() < 2 {
        return;
    }
    if diagram.kind.spec().whiteboard {
        if line.a.element.is_some() {
            trim_start(&mut pts);
        }
        if line.line_end.element.is_some() {
            pts.reverse();
            trim_start(&mut pts);
            pts.reverse();
        }
    }
    let path = if line.jumps {
        layout::hops(&pts, &cx.drawn_lines)
    } else {
        pts.clone()
    };
    cx.drawn_lines.push(pts.clone());
    let (ink, _) = cx.state(element.id);
    let color = element
        .style
        .border
        .map(|c| cx.adapt(rgba(c)))
        .filter(|_| !cx.paint.highlight.contains(&element.id))
        .unwrap_or(if cx.paint.edge_links && ink == cx.paint.tokens.ink {
            cx.paint.tokens.edge
        } else {
            ink
        });
    let width = if diagram.kind.spec().whiteboard {
        line.width
    } else {
        (line.width * 1.2).clamp(1.0, 6.0)
    };
    cx.out.push(Prim::Path {
        pts: path,
        closed: false,
        fill: None,
        stroke: Some(Stroke {
            color,
            width,
            dash: super::line_dash(element, line.dashed),
        }),
    });
    let count = pts.len();
    if matches!(Notation::of(diagram), Notation::CrowsFoot | Notation::Uml) {
        return;
    }
    let (_, tc) = cx.state(element.id);
    let tc = cx.text_color(element, tc);
    let board = (diagram.kind.spec().whiteboard).then_some(width);
    let reach = [0.0, 30.0][(line.bends == cardinal_core::Bends::Curved) as usize];
    let ends = [
        (
            &line.a,
            pts[0],
            back_along(pts[0], pts.iter().skip(1), reach),
        ),
        (
            &line.line_end,
            pts[count - 1],
            back_along(pts[count - 1], pts.iter().rev().skip(1), reach),
        ),
    ];
    for (end, tip, from) in ends {
        decorate(cx, end, tip, from, line.open_arrow, color, board);
        end_label(cx, &end.label, tip, from, tc);
    }
    if !element.text.trim().is_empty() {
        middle_label(cx, element, &pts, tc);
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
        let (from, to) = (pts[0], pts[1]);
        let len = (to.x - from.x).hypot(to.y - from.y);
        if len > left {
            pts[0] = Point::new(
                from.x + (to.x - from.x) / len * left,
                from.y + (to.y - from.y) / len * left,
            );
            return;
        }
        left -= len;
        pts.remove(0);
    }
}

/// The point of the polyline `pts`, walked on from `tip`, at least `reach` away from `tip`, or its first point
/// when `reach` is zero; the last point when the line is shorter.
fn back_along<'a>(tip: Point, pts: impl Iterator<Item = &'a Point>, reach: f32) -> Point {
    let mut last = tip;
    for point in pts {
        last = *point;
        if (point.x - tip.x).hypot(point.y - tip.y) >= reach {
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
    let length = size.min(len * 0.5);
    let back = (-dx / len * length, -dy / len * length);
    let side = |deg: f32| {
        let (sin, cos) = deg.to_radians().sin_cos();
        Point::new(
            tip.x + back.0 * cos - back.1 * sin,
            tip.y + back.0 * sin + back.1 * cos,
        )
    };
    let (left, right) = (side(-angle), side(angle));
    let stroke = Some(Stroke {
        color,
        width,
        dash: None,
    });
    if open {
        for wing in [left, right] {
            cx.out.push(Prim::Path {
                pts: vec![wing, tip],
                closed: false,
                fill: None,
                stroke,
            });
        }
        return;
    }
    cx.out.push(Prim::Path {
        pts: vec![tip, left, right],
        closed: true,
        fill: Some(color),
        stroke,
    });
}

/// Unit vector from `from` to `tip` and its left-hand perpendicular.
fn axes(tip: Point, from: Point) -> ((f32, f32), (f32, f32)) {
    let (dx, dy) = (tip.x - from.x, tip.y - from.y);
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    let unit = (dx / len, dy / len);
    (unit, (-unit.1, unit.0))
}

/// The crow's-foot pieces of an ER marker: whether it has a fork, where its bars cross the line, and where its
/// circle sits, all measured back from the tip.
fn crow_parts(marker: Marker) -> Option<(bool, &'static [f32], Option<f32>)> {
    match marker {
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
    for &offset in bars {
        cx.out.push(open(vec![at(offset, -7.0), at(offset, 7.0)]));
    }
    if let Some(offset) = circle {
        let point = at(offset, 0.0);
        cx.out.push(Prim::Ellipse {
            r: Rect::new(point.x - 4.0, point.y - 4.0, 8.0, 8.0),
            fill: Some(cx.paint.tokens.sheet),
            stroke,
        });
    }
}

/// Appends an end marker with its point at `tip`: a 14-unit hollow triangle, an 18-unit diamond that is hollow or
/// filled, or a crow's-foot cardinality.
fn marker(cx: &mut Ctx, tip: Point, from: Point, marker: Marker, color: Rgba) {
    let (along, across) = axes(tip, from);
    let at = move |back: f32, side: f32| {
        Point::new(
            tip.x - along.0 * back + across.0 * side,
            tip.y - along.1 * back + across.1 * side,
        )
    };
    if let Some(parts) = crow_parts(marker) {
        crow_marker(cx, at, parts, color);
        return;
    }
    let (pts, fill) = match marker {
        Marker::None
        | Marker::One
        | Marker::MandatoryOne
        | Marker::Many
        | Marker::OneOrMany
        | Marker::ZeroOrMany
        | Marker::ZeroOrOne => return,
        Marker::Triangle => (
            vec![tip, at(14.0, 8.0), at(14.0, -8.0)],
            cx.paint.tokens.sheet,
        ),
        Marker::Diamond => (
            vec![tip, at(9.0, 6.0), at(18.0, 0.0), at(9.0, -6.0)],
            cx.paint.tokens.sheet,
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
    let (along, across) = axes(tip, from);
    let point = Point::new(
        tip.x - along.0 * 22.0 + across.0 * 11.0,
        tip.y - along.1 * 22.0 + across.1 * 11.0,
    );
    let rect = Rect::new(point.x - 50.0, point.y - 7.0, 100.0, 14.0);
    cx.text(rect, text.trim(), 11.0, color, Align::Center, false, false);
}

/// Draws the line's text where [`layout::line_text_slot`] puts it.
fn middle_label(cx: &mut Ctx, element: &Element, pts: &[Point], color: Rgba) {
    let Some((slot, align)) = layout::line_text_slot(pts) else {
        return;
    };
    let align = match align {
        TextAlign::Left => Align::Left,
        _ => Align::Center,
    };
    let text = element.text.replace('\n', " ");
    let size = layout::LINE_TEXT;
    cx.label(element, slot, &text, color, size, false, align);
}

/// Appends the cardinality label of `element`: the crow's-foot symbol when that notation is active, plus the text from [`notation::card_text`] if any.
pub(super) fn card(cx: &mut Ctx, diagram: &Diagram, element: &Element) {
    let ElementKind::Cardinality(card_label) = &element.kind else {
        return;
    };
    if card_label.line.and_then(|l| diagram.get(l)).is_none() {
        return;
    }
    let rect = layout::card_rect(diagram, element);
    let (_, tc) = cx.state(element.id);
    let tc = if cx.paint.highlight.is_empty() || cx.paint.highlight.contains(&element.id) {
        cx.text_color(element, tc)
    } else {
        tc
    };
    let notation = Notation::of(diagram);
    if notation == Notation::CrowsFoot {
        let (ink, _) = cx.state(element.id);
        crows_foot(cx, diagram, card_label, ink);
    }
    let Some(text) = notation::card_text(card_label, notation) else {
        return;
    };
    cx.text(rect, text, 11.5, tc, Align::Center, false, false);
}

/// Draws the crow's-foot symbol for cardinality `card_label` at its end of the line.
///
/// Measured along the line from the entity edge: a fork (many) or a single bar (one) for the maximum, then a bar (minimum one) or a small open circle (minimum zero).
pub(super) fn crows_foot(
    cx: &mut Ctx,
    diagram: &Diagram,
    card_label: &cardinal_core::CardLabel,
    color: Rgba,
) {
    let Some((pts, at_b)) = layout::card_end(diagram, card_label) else {
        return;
    };
    let mut path = pts;
    if at_b {
        path.reverse();
    }
    let at = |distance: f32, offset: f32| {
        let mut left = distance;
        let last = path.len() - 2;
        for (i, segment) in path.windows(2).enumerate() {
            let (dx, dy) = (segment[1].x - segment[0].x, segment[1].y - segment[0].y);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1e-3 {
                continue;
            }
            let (ux, uy) = (dx / len, dy / len);
            if left <= len || i == last {
                return Point::new(
                    segment[0].x + ux * left - uy * offset,
                    segment[0].y + uy * left + ux * offset,
                );
            }
            left -= len;
        }
        path[0]
    };
    let stroke = cx.stroke(color);
    let many = matches!(
        card_label.card,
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
    if card_label.card.min() == 1 {
        cx.out.push(Prim::Path {
            pts: vec![at(17.0, -7.0), at(17.0, 7.0)],
            closed: false,
            fill: None,
            stroke,
        });
        return;
    }
    let point = at(20.0, 0.0);
    cx.out.push(Prim::Ellipse {
        r: Rect::new(point.x - 4.0, point.y - 4.0, 8.0, 8.0),
        fill: Some(cx.paint.tokens.sheet),
        stroke,
    });
}
