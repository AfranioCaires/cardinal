//! Line routes and cardinality-label placement.
//!
//! [`route`] is the single source of truth for where a line is drawn. Logical diagrams
//! use the cached router in [`crate::route`]; other diagrams get a straight or
//! user-bent polyline clipped to the endpoint outlines, with special cases for
//! attribute trees (square branches), specialization apexes and parallel lines.

use super::*;
use crate::geom::{Point, Rect};
use crate::kinds::TreeAxis;
use crate::model::*;

fn pair(a: ElementId, b: ElementId) -> (ElementId, ElementId) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

/// The pair of elements a line joins when it can be fanned out beside others joining the same two.
fn fanned(element: &Element) -> Option<(ElementId, ElementId)> {
    let line = element.line().filter(|line| line.points.len() <= 2)?;
    Some(pair(line.a.element?, line.line_end.element?))
}

fn parallel_offset(diagram: &Diagram, le: &Element, line: &Line) -> f32 {
    let (Some(source), Some(target)) = (line.a.element, line.line_end.element) else {
        return 0.0;
    };
    let key = pair(source, target);
    // Scanning every element for each line is quadratic: with 5,000 elements it took 28 ms to route them all.
    let twins = crate::route::twins(diagram, || {
        let mut twins = crate::route::Twins::new();
        for element in &diagram.elements {
            if let Some(key) = fanned(element) {
                twins.entry(key).or_default().push(element.id);
            }
        }
        twins
    });
    let scanned: Vec<ElementId>;
    let peers: &[ElementId] = if let Some(twins) = &twins {
        twins.get(&key).map_or(&[], Vec::as_slice)
    } else {
        scanned = diagram
            .elements
            .iter()
            .filter(|e| fanned(e) == Some(key))
            .map(|e| e.id)
            .collect();
        &scanned
    };
    if peers.len() < 2 {
        return 0.0;
    }
    let i = peers.iter().position(|&x| x == le.id).unwrap_or(0) as f32;
    let sign = if source <= target { 1.0 } else { -1.0 };
    (i - (peers.len() as f32 - 1.0) / 2.0) * 16.0 * sign
}

fn end_point(
    diagram: &Diagram,
    end_el: &Element,
    other: Option<ElementId>,
    from: Point,
    toward: Point,
) -> Point {
    if let ElementKind::Specialization(specialization) | ElementKind::Union(specialization) =
        &end_el.kind
    {
        if other.is_some() && diagram.triangle_general(end_el.id) == other {
            return triangle(end_el.bounds, specialization.direction)[0];
        }
    }
    clip_on(end_el, from, toward)
}

fn square_attribute(
    ea: Option<&Element>,
    eb: Option<&Element>,
    ca: Point,
    cb: Point,
) -> (Point, Point) {
    let is_attr =
        |e: Option<&Element>| matches!(e.map(|e| &e.kind), Some(ElementKind::Attribute(_)));
    let (attr_a, attr_b) = (is_attr(ea), is_attr(eb));
    if let (true, false, Some(owner)) = (attr_a, attr_b, eb) {
        return (ca, facing(owner, ca, cb));
    }
    if let (false, true, Some(owner)) = (attr_a, attr_b, ea) {
        return (facing(owner, cb, ca), cb);
    }
    (ca, cb)
}

fn composite_branch(ea: Option<&Element>, eb: Option<&Element>) -> Option<Vec<Point>> {
    let (source, target) = (ea?, eb?);
    let both = matches!(
        (&source.kind, &target.kind),
        (ElementKind::Attribute(_), ElementKind::Attribute(_))
    );
    if !both {
        return None;
    }
    let (ra, rb) = (attribute_circle(source), attribute_circle(target));
    let a_on_top = ra.center().y < rb.center().y;
    let (top, low) = if a_on_top { (ra, rb) } else { (rb, ra) };
    let (tc, lc) = (top.center(), low.center());
    let dx = lc.x - tc.x;
    if dx.abs() < 2.0 || lc.y - tc.y < top.h {
        return None;
    }
    let pts = if dx.abs() <= 40.0 {
        let side = dx.signum() * low.w / 2.0;
        vec![
            Point::new(tc.x, top.bottom()),
            Point::new(tc.x, lc.y),
            Point::new(lc.x - side, lc.y),
        ]
    } else {
        let bus = top.bottom() + ((low.y - top.bottom()) / 2.0).max(4.0);
        vec![
            Point::new(tc.x, top.bottom()),
            Point::new(tc.x, bus),
            Point::new(lc.x, bus),
            Point::new(lc.x, low.y),
        ]
    };
    if a_on_top {
        return Some(pts);
    }
    Some(pts.into_iter().rev().collect())
}

fn facing(owner: &Element, from: Point, centre: Point) -> Point {
    let bounds = drawn_bounds(owner);
    const INSET: f32 = 4.0;
    if from.y > bounds.y + INSET && from.y < bounds.bottom() - INSET {
        return Point::new(centre.x, from.y);
    }
    if from.x > bounds.x + INSET && from.x < bounds.right() - INSET {
        return Point::new(from.x, centre.y);
    }
    centre
}

/// The axis the lines of `diagram` leave their nodes along: for a tree laid out automatically horizontal (`true`)
/// unless the tree grows top to bottom, and for a diagram laid out from text the axis its flow runs along.
fn flow_axis(diagram: &Diagram) -> Option<bool> {
    let down = || crate::extra::tree_down(&diagram.extra);
    match diagram.kind.spec().tree_axis {
        TreeAxis::None => crate::extra::flow_direction(&diagram.extra).map(|d| !d.is_vertical()),
        TreeAxis::Sideways => Some(true),
        TreeAxis::ByDirection => Some(!down()),
    }
}

/// Drawn polyline of the line element `le`, or empty when `le` is not a line.
///
/// Free ends keep their stored points. Attached ends are clipped to the outline of
/// the element so the line stops at its border. Several smart lines between the same
/// two elements are fanned out 16 units apart; a specialization attached through
/// its apex keeps the apex as the end point.
/// Messages in sequence diagrams follow [`crate::uml::message_route`] instead, and UML
/// self-links [`crate::uml::self_loop_route`].
pub fn route(diagram: &Diagram, le: &Element) -> Vec<Point> {
    crate::route::memo(diagram, le, || route_now(diagram, le))
}

fn route_now(diagram: &Diagram, le: &Element) -> Vec<Point> {
    let Some(line) = le.line() else {
        return Vec::new();
    };
    let ea = line.a.element.and_then(|id| diagram.get(id));
    let eb = line.line_end.element.and_then(|id| diagram.get(id));
    if let Some(special) =
        crate::uml::message_route(diagram, le).or_else(|| crate::uml::self_loop_route(diagram, le))
    {
        return special;
    }
    if let Some(routed) = crate::route::lookup(diagram, le) {
        return routed;
    }
    if line.path == LinePath::Orthogonal {
        return orthogonal_route_along(line, ea, eb, flow_axis(diagram));
    }
    let mut pts = line.points.clone();
    if pts.len() < 2 {
        let start = ea.map(anchor).unwrap_or_default();
        let end = eb.map(anchor).unwrap_or_default();
        pts = vec![start, end];
    }
    let count = pts.len();
    if count == 2 {
        let ca = ea.map(anchor).unwrap_or(pts[0]);
        let cb = eb.map(anchor).unwrap_or(pts[1]);
        if let Some(branch) = composite_branch(ea, eb) {
            return branch;
        }
        let (ca, cb) = square_attribute(ea, eb, ca, cb);
        let off = parallel_offset(diagram, le, line);
        let (dx, dy) = (cb.x - ca.x, cb.y - ca.y);
        let len = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (nx, ny) = (-dy / len * off, dx / len * off);
        let (ca, cb) = (ca.offset(nx, ny), cb.offset(nx, ny));
        pts[0] = ea
            .map(|e| end_point(diagram, e, line.line_end.element, ca, cb))
            .unwrap_or(pts[0]);
        pts[1] = eb
            .map(|e| end_point(diagram, e, line.a.element, cb, ca))
            .unwrap_or(pts[1]);
        return pts;
    }
    for (end, near, el, other) in [
        (0usize, 1usize, ea, line.line_end.element),
        (count - 1, count - 2, eb, line.a.element),
    ] {
        let Some(element) = el else { continue };
        let bounds = drawn_bounds(element);
        if let ElementKind::Specialization(specialization) | ElementKind::Union(specialization) =
            &element.kind
        {
            if diagram.triangle_general(element.id) == other {
                pts[end] = triangle(element.bounds, specialization.direction)[0];
                continue;
            }
        }
        let here = to_local(element, pts[end]);
        if dist_rect(&bounds.inflate(-1.0), here) > 10.0 || bounds.inflate(-3.0).contains(here) {
            pts[end] = clip_on(element, anchor(element), pts[near]);
        }
    }
    pts
}

/// The size of a line's text when it has no font of its own.
pub const LINE_TEXT: f32 = 11.5;

/// Where the text of a line running along `route` goes, wider than most texts, and the side it starts from: beside
/// the point halfway along a steep stretch, centered over it otherwise.
pub fn line_text_slot(route: &[Point]) -> Option<(Rect, TextAlign)> {
    let total: f32 = route.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total / 2.0;
    for w in route.windows(2) {
        let len = w[0].distance(w[1]);
        if left > len {
            left -= len;
            continue;
        }
        let len = len.max(1e-3);
        let along = ((w[1].x - w[0].x) / len, (w[1].y - w[0].y) / len);
        let mid = Point::new(w[0].x + along.0 * left, w[0].y + along.1 * left);
        return Some(if along.0.abs() < 0.5 {
            (
                Rect::new(mid.x + 8.0, mid.y - 7.0, 200.0, 14.0),
                TextAlign::Left,
            )
        } else {
            (
                Rect::new(mid.x - 100.0, mid.y - 17.0, 200.0, 14.0),
                TextAlign::Center,
            )
        });
    }
    None
}

/// The box around the text of `line`, which runs along `route`; `None` when it has no text. The width is estimated.
pub fn line_text(line: &Element, route: &[Point]) -> Option<Rect> {
    let text = line.text.trim();
    if text.is_empty() {
        return None;
    }
    let (slot, align) = line_text_slot(route)?;
    let size = line.style.font.as_ref().map_or(LINE_TEXT, |f| f.size);
    let w = (text.chars().count() as f32 * size * 0.6).min(slot.w);
    let x = match align {
        TextAlign::Left => slot.x,
        TextAlign::Center => slot.x + (slot.w - w) / 2.0,
        TextAlign::Right => slot.right() - w,
    };
    Some(Rect::new(x, slot.y, w, slot.h))
}

/// Text of a cardinality label: the cardinality followed by the trimmed role, such as `(1,n) enrolls`.
pub fn card_text(card_label: &CardLabel) -> String {
    if card_label.role.trim().is_empty() {
        card_label.card.label().to_string()
    } else {
        format!("{} {}", card_label.card.label(), card_label.role.trim())
    }
}

/// Route of the label's line and whether the label belongs at its `b` end.
///
/// Conceptual diagrams put the label at the end that touches an entity, which is
/// what Heuser notation requires. Logical diagrams use [`CardLabel::at_b`]. `None`
/// when the label has no resolvable line.
pub fn card_end(diagram: &Diagram, card_label: &CardLabel) -> Option<(Vec<Point>, bool)> {
    let le = diagram.get(card_label.line?)?;
    let line = le.line()?;
    let pts = route(diagram, le);
    if pts.len() < 2 {
        return None;
    }
    let is_entity = |id: Option<ElementId>| {
        id.and_then(|i| diagram.get(i))
            .is_some_and(|e| e.kind.is_entity())
    };
    let at_b = if diagram.kind == DiagramKind::Logical {
        card_label.at_b
    } else {
        !is_entity(line.a.element) && is_entity(line.line_end.element)
    };
    Some((pts, at_b))
}

/// For a label whose line runs beside a twin joining the same two elements, the side that keeps the label outside
/// the pair: in [`card_rect`] terms `1.0` is above a flat line or right of a steep one.
fn twin_side(diagram: &Diagram, card_label: &CardLabel, pts: &[Point], flat: bool) -> Option<f32> {
    let me = diagram.get(card_label.line?)?;
    let line = me.line()?;
    let (source, target) = (line.a.element?, line.line_end.element?);
    let twin = diagram.lines_of(source).find(|e| {
        e.id != me.id
            && e.line().is_some_and(|t| {
                (t.a.element == Some(source) && t.line_end.element == Some(target))
                    || (t.a.element == Some(target) && t.line_end.element == Some(source))
            })
    })?;
    let mid = |points: &[Point]| {
        let (start, end) = (points[0], points[points.len() - 1]);
        Point::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0)
    };
    let other = route(diagram, twin);
    if other.len() < 2 {
        return None;
    }
    let (middle, twin_middle) = (mid(pts), mid(&other));
    let gap = if flat {
        twin_middle.y - middle.y
    } else {
        middle.x - twin_middle.x
    };
    (gap.abs() > 0.5).then(|| gap.signum())
}

/// Box where the cardinality label `ce` is painted.
///
/// Manual labels keep their stored position. Otherwise the box sits just off the
/// line end, beside it, and moves toward the middle when the line is too short to fit it.
/// Width is estimated from the text at about 6.2 units per character.
pub fn card_rect(diagram: &Diagram, ce: &Element) -> Rect {
    let ElementKind::Cardinality(card_label) = &ce.kind else {
        return ce.bounds;
    };
    let w = (card_text(card_label).chars().count() as f32 * 6.2 + 6.0).max(30.0);
    let h = 15.0;
    if card_label.manual {
        return Rect::new(ce.bounds.x, ce.bounds.y, w, h);
    }
    let Some((pts, at_b)) = card_end(diagram, card_label) else {
        return Rect::new(ce.bounds.x, ce.bounds.y, w, h);
    };
    let (end, next) = if at_b {
        (pts[pts.len() - 1], pts[pts.len() - 2])
    } else {
        (pts[0], pts[1])
    };
    let (dx, dy) = (next.x - end.x, next.y - end.y);
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (ux, uy) = (dx / len, dy / len);
    let along = 6.0
        + if ux.abs() > uy.abs() {
            w / 2.0
        } else {
            h / 2.0 + 2.0
        };
    let extent = if ux.abs() > uy.abs() { w } else { h };
    let crowded = pts.len() == 2 && len < 2.0 * (along + extent / 2.0) + 4.0;
    let along = if crowded { len / 4.0 } else { along };
    let side = if crowded && at_b { -1.0 } else { 1.0 };
    let side = twin_side(diagram, card_label, &pts, ux.abs() > uy.abs()).unwrap_or(side);
    let (nx, ny) = if ux.abs() > uy.abs() {
        (0.0, -side)
    } else {
        (side, 0.0)
    };
    let off = if ux.abs() > uy.abs() {
        h / 2.0 + 2.0
    } else {
        w / 2.0 + 3.0
    };
    let cx = end.x + ux * along + nx * off;
    let cy = end.y + uy * along + ny * off;
    Rect::new(cx - w / 2.0, cy - h / 2.0, w, h)
}
