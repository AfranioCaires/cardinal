//! Line routes and cardinality-label placement.
//!
//! [`route`] is the single source of truth for where a line is drawn. Logical diagrams
//! use the cached router in [`crate::route`]; other diagrams get a straight or
//! user-bent polyline clipped to the endpoint outlines, with special cases for
//! attribute trees (square branches), specialization apexes and parallel lines.

use super::*;
use crate::geom::{Point, Rect};
use crate::model::*;

fn parallel_offset(d: &Diagram, le: &Element, l: &Line) -> f32 {
    let (Some(a), Some(b)) = (l.a.element, l.b.element) else {
        return 0.0;
    };
    let key = if a <= b { (a, b) } else { (b, a) };
    let peers: Vec<ElementId> = d
        .elements
        .iter()
        .filter(|e| {
            e.line().is_some_and(|x| {
                x.points.len() <= 2 && matches!((x.a.element, x.b.element), (Some(p), Some(q)) if (if p <= q { (p, q) } else { (q, p) }) == key)
            })
        })
        .map(|e| e.id)
        .collect();
    if peers.len() < 2 {
        return 0.0;
    }
    let i = peers.iter().position(|&x| x == le.id).unwrap_or(0) as f32;
    let sign = if a <= b { 1.0 } else { -1.0 };
    (i - (peers.len() as f32 - 1.0) / 2.0) * 16.0 * sign
}

fn end_point(
    d: &Diagram,
    end_el: &Element,
    other: Option<ElementId>,
    from: Point,
    toward: Point,
) -> Point {
    if let ElementKind::Specialization(s) | ElementKind::Union(s) = &end_el.kind {
        if other.is_some() && d.triangle_general(end_el.id) == other {
            return triangle(end_el.bounds, s.direction)[0];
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
    let (a, b) = (ea?, eb?);
    let both = matches!(
        (&a.kind, &b.kind),
        (ElementKind::Attribute(_), ElementKind::Attribute(_))
    );
    if !both {
        return None;
    }
    let (ra, rb) = (attribute_circle(a), attribute_circle(b));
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
    let b = drawn_bounds(owner);
    const INSET: f32 = 4.0;
    if from.y > b.y + INSET && from.y < b.bottom() - INSET {
        return Point::new(centre.x, from.y);
    }
    if from.x > b.x + INSET && from.x < b.right() - INSET {
        return Point::new(from.x, centre.y);
    }
    centre
}

/// The axis the branches of `d` run along when it is a tree laid out automatically: horizontal (`true`) unless
/// an org chart grows top to bottom; mind maps always branch sideways, and network cables leave devices by their
/// sides, keeping clear of the names drawn below them.
fn tree_axis(d: &Diagram) -> Option<bool> {
    let down = d
        .extra
        .get(crate::extra::TREE_DIRECTION)
        .is_some_and(|v| v == "down");
    match d.kind {
        DiagramKind::OrgChart => Some(!down),
        DiagramKind::MindMap | DiagramKind::Network => Some(true),
        _ => None,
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
pub fn route(d: &Diagram, le: &Element) -> Vec<Point> {
    crate::route::memo(d, le, || route_now(d, le))
}

fn route_now(d: &Diagram, le: &Element) -> Vec<Point> {
    let Some(l) = le.line() else {
        return Vec::new();
    };
    let ea = l.a.element.and_then(|id| d.get(id));
    let eb = l.b.element.and_then(|id| d.get(id));
    if let Some(special) =
        crate::uml::message_route(d, le).or_else(|| crate::uml::self_loop_route(d, le))
    {
        return special;
    }
    if let Some(routed) = crate::route::lookup(d, le) {
        return routed;
    }
    if l.path == LinePath::Orthogonal {
        return orthogonal_route_along(l, ea, eb, tree_axis(d));
    }
    let mut pts = l.points.clone();
    if pts.len() < 2 {
        let a = ea.map(anchor).unwrap_or_default();
        let b = eb.map(anchor).unwrap_or_default();
        pts = vec![a, b];
    }
    let n = pts.len();
    if n == 2 {
        let ca = ea.map(anchor).unwrap_or(pts[0]);
        let cb = eb.map(anchor).unwrap_or(pts[1]);
        if let Some(branch) = composite_branch(ea, eb) {
            return branch;
        }
        let (ca, cb) = square_attribute(ea, eb, ca, cb);
        let off = parallel_offset(d, le, l);
        let (dx, dy) = (cb.x - ca.x, cb.y - ca.y);
        let len = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (nx, ny) = (-dy / len * off, dx / len * off);
        let (ca, cb) = (ca.offset(nx, ny), cb.offset(nx, ny));
        pts[0] = ea
            .map(|e| end_point(d, e, l.b.element, ca, cb))
            .unwrap_or(pts[0]);
        pts[1] = eb
            .map(|e| end_point(d, e, l.a.element, cb, ca))
            .unwrap_or(pts[1]);
        return pts;
    }
    for (end, near, el, other) in [
        (0usize, 1usize, ea, l.b.element),
        (n - 1, n - 2, eb, l.a.element),
    ] {
        let Some(e) = el else { continue };
        let b = drawn_bounds(e);
        if let ElementKind::Specialization(s) | ElementKind::Union(s) = &e.kind {
            if d.triangle_general(e.id) == other {
                pts[end] = triangle(e.bounds, s.direction)[0];
                continue;
            }
        }
        let here = to_local(e, pts[end]);
        if dist_rect(&b.inflate(-1.0), here) > 10.0 || b.inflate(-3.0).contains(here) {
            pts[end] = clip_on(e, anchor(e), pts[near]);
        }
    }
    pts
}

/// Text of a cardinality label: the cardinality followed by the trimmed role, such as `(1,n) enrolls`.
pub fn card_text(c: &CardLabel) -> String {
    if c.role.trim().is_empty() {
        c.card.label().to_string()
    } else {
        format!("{} {}", c.card.label(), c.role.trim())
    }
}

/// Route of the label's line and whether the label belongs at its `b` end.
///
/// Conceptual diagrams put the label at the end that touches an entity, which is
/// what Heuser notation requires. Logical diagrams use [`CardLabel::at_b`]. `None`
/// when the label has no resolvable line.
pub fn card_end(d: &Diagram, c: &CardLabel) -> Option<(Vec<Point>, bool)> {
    let le = d.get(c.line?)?;
    let l = le.line()?;
    let pts = route(d, le);
    if pts.len() < 2 {
        return None;
    }
    let is_entity = |id: Option<ElementId>| {
        id.and_then(|i| d.get(i))
            .is_some_and(|e| matches!(e.kind, ElementKind::Entity | ElementKind::AssociativeEntity))
    };
    let at_b = if d.kind == DiagramKind::Logical {
        c.at_b
    } else {
        !is_entity(l.a.element) && is_entity(l.b.element)
    };
    Some((pts, at_b))
}

/// For a label whose line runs beside a twin joining the same two elements, the side that keeps the label outside
/// the pair: in [`card_rect`] terms `1.0` is above a flat line or right of a steep one.
fn twin_side(d: &Diagram, c: &CardLabel, pts: &[Point], flat: bool) -> Option<f32> {
    let me = d.get(c.line?)?;
    let l = me.line()?;
    let (a, b) = (l.a.element?, l.b.element?);
    let twin = d.lines_of(a).find(|e| {
        e.id != me.id
            && e.line().is_some_and(|t| {
                (t.a.element == Some(a) && t.b.element == Some(b))
                    || (t.a.element == Some(b) && t.b.element == Some(a))
            })
    })?;
    let mid = |p: &[Point]| {
        let (s, e) = (p[0], p[p.len() - 1]);
        Point::new((s.x + e.x) / 2.0, (s.y + e.y) / 2.0)
    };
    let other = route(d, twin);
    if other.len() < 2 {
        return None;
    }
    let (m, o) = (mid(pts), mid(&other));
    let gap = if flat { o.y - m.y } else { m.x - o.x };
    (gap.abs() > 0.5).then(|| gap.signum())
}

/// Box where the cardinality label `ce` is painted.
///
/// Manual labels keep their stored position. Otherwise the box sits just off the
/// line end, beside it, and moves toward the middle when the line is too short to fit it.
/// Width is estimated from the text at about 6.2 units per character.
pub fn card_rect(d: &Diagram, ce: &Element) -> Rect {
    let ElementKind::Cardinality(c) = &ce.kind else {
        return ce.bounds;
    };
    let w = (card_text(c).chars().count() as f32 * 6.2 + 6.0).max(30.0);
    let h = 15.0;
    if c.manual {
        return Rect::new(ce.bounds.x, ce.bounds.y, w, h);
    }
    let Some((pts, at_b)) = card_end(d, c) else {
        return Rect::new(ce.bounds.x, ce.bounds.y, w, h);
    };
    let (p, q) = if at_b {
        (pts[pts.len() - 1], pts[pts.len() - 2])
    } else {
        (pts[0], pts[1])
    };
    let (dx, dy) = (q.x - p.x, q.y - p.y);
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
    let side = twin_side(d, c, &pts, ux.abs() > uy.abs()).unwrap_or(side);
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
    let cx = p.x + ux * along + nx * off;
    let cy = p.y + uy * along + ny * off;
    Rect::new(cx - w / 2.0, cy - h / 2.0, w, h)
}
