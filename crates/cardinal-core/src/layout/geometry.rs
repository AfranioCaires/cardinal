//! Element outlines and the geometric primitives built on them.
//!
//! An [`Outline`] is the silhouette lines attach to. [`clip`] and [`contains`] work on
//! outlines so routing and hit testing agree with what is painted.

use crate::geom::{Point, Rect};
use crate::model::*;

/// Silhouette of an element as lines see it.
///
/// Ellipse is exact; the others are polygons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outline {
    Rect(Rect),
    Diamond(Rect),
    Ellipse(Rect),
    Triangle([Point; 3]),
}

/// Bounds of the small circle drawn for an attribute, a square of side `bounds.h` clamped to 8..=16.
///
/// The circle sits at the left end of the element, or the right end when the
/// attribute's `direction` is non-zero. The rest of the bounds holds the label.
pub fn attribute_circle(e: &Element) -> Rect {
    let d = e.bounds.h.clamp(8.0, 16.0);
    let y = e.bounds.y + (e.bounds.h - d) / 2.0;
    match &e.kind {
        ElementKind::Attribute(a) if a.direction != 0 => Rect::new(e.bounds.right() - d, y, d, d),
        _ => Rect::new(e.bounds.x, y, d, d),
    }
}

/// Vertices of a specialization triangle inscribed in `bounds`: apex first, then the two base corners.
///
/// `direction` uses the codes of [`Specialization::direction`]; unknown values mean up.
pub fn triangle(bounds: Rect, direction: u8) -> [Point; 3] {
    let Rect { x, y, w, h } = bounds;
    match direction {
        1 => [
            Point::new(x + w, y + h / 2.0),
            Point::new(x, y),
            Point::new(x, y + h),
        ],
        2 => [
            Point::new(x + w / 2.0, y + h),
            Point::new(x, y),
            Point::new(x + w, y),
        ],
        3 => [
            Point::new(x, y + h / 2.0),
            Point::new(x + w, y),
            Point::new(x + w, y + h),
        ],
        _ => [
            Point::new(x + w / 2.0, y),
            Point::new(x, y + h),
            Point::new(x + w, y + h),
        ],
    }
}

/// Rendered size of a table, which can exceed its stored bounds when the content is wider or taller. Other elements return their bounds size.
pub fn table_size(e: &Element) -> (f32, f32) {
    match &e.kind {
        ElementKind::Table(t) => {
            let (w, h) = crate::convert::estimate_table_size(&e.text, &t.fields);
            (e.bounds.w.max(w), h)
        }
        _ => (e.bounds.w, e.bounds.h),
    }
}

/// Rectangle an element occupies on screen: the stored bounds, except for tables, which grow to fit their fields.
pub fn drawn_bounds(e: &Element) -> Rect {
    match &e.kind {
        ElementKind::Table(_) => {
            let (w, h) = table_size(e);
            Rect::new(e.bounds.x, e.bounds.y, w, h)
        }
        _ => e.bounds,
    }
}

/// Silhouette used for attaching lines and for hit testing. Shapes follow their catalogue glyph and unknown glyphs are rectangles.
pub fn outline(e: &Element) -> Outline {
    let b = drawn_bounds(e);
    match &e.kind {
        ElementKind::Relationship => Outline::Diamond(b),
        ElementKind::Attribute(_) => Outline::Ellipse(attribute_circle(e)),
        ElementKind::Specialization(s) | ElementKind::Union(s) => {
            Outline::Triangle(triangle(b, s.direction))
        }
        ElementKind::Shape { shape } => match crate::shapes::glyph(shape) {
            crate::shapes::Glyph::Ellipse
            | crate::shapes::Glyph::Dot
            | crate::shapes::Glyph::Bullseye
            | crate::shapes::Glyph::Dfd(crate::shapes::Dfd::Bubble)
            | crate::shapes::Glyph::Bpmn(
                crate::shapes::Bpmn::Start
                | crate::shapes::Bpmn::Intermediate
                | crate::shapes::Bpmn::End,
            ) => Outline::Ellipse(b),
            crate::shapes::Glyph::Diamond
            | crate::shapes::Glyph::Bpmn(crate::shapes::Bpmn::Gateway) => Outline::Diamond(b),
            crate::shapes::Glyph::Triangle => Outline::Triangle(triangle(b, 0)),
            _ => Outline::Rect(b),
        },
        _ => Outline::Rect(b),
    }
}

/// Point a line aims at: the center, or the centroid for triangles, turned with the element.
pub fn anchor(e: &Element) -> Point {
    super::to_world(e, upright_anchor(e))
}

fn upright_anchor(e: &Element) -> Point {
    match outline(e) {
        Outline::Ellipse(r) | Outline::Rect(r) | Outline::Diamond(r) => r.center(),
        Outline::Triangle(t) => Point::new(
            (t[0].x + t[1].x + t[2].x) / 3.0,
            (t[0].y + t[1].y + t[2].y) / 3.0,
        ),
    }
}

fn polygon(o: &Outline) -> Vec<Point> {
    match *o {
        Outline::Rect(r) => vec![
            Point::new(r.x, r.y),
            Point::new(r.right(), r.y),
            Point::new(r.right(), r.bottom()),
            Point::new(r.x, r.bottom()),
        ],
        Outline::Diamond(r) => {
            let c = r.center();
            vec![
                Point::new(c.x, r.y),
                Point::new(r.right(), c.y),
                Point::new(c.x, r.bottom()),
                Point::new(r.x, c.y),
            ]
        }
        Outline::Triangle(t) => t.to_vec(),
        Outline::Ellipse(r) => (0..32)
            .map(|i| {
                let a = i as f32 / 32.0 * std::f32::consts::TAU;
                Point::new(
                    r.center().x + r.w / 2.0 * a.cos(),
                    r.center().y + r.h / 2.0 * a.sin(),
                )
            })
            .collect(),
    }
}

/// Where the segment `p`..`p2` crosses `q`..`q2`, as a fraction of the way from `p` to `p2`; `None` for parallel or disjoint segments.
pub(crate) fn seg_intersect(p: Point, p2: Point, q: Point, q2: Point) -> Option<f32> {
    let r = (p2.x - p.x, p2.y - p.y);
    let s = (q2.x - q.x, q2.y - q.y);
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-6 {
        return None;
    }
    let t = ((q.x - p.x) * s.1 - (q.y - p.y) * s.0) / den;
    let u = ((q.x - p.x) * r.1 - (q.y - p.y) * r.0) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// Where the segment from `from` toward `toward` meets the outline `o`.
///
/// For an ellipse the point is on the ray from the center toward `toward` and `from`
/// is ignored. For polygons it is the intersection farthest along the segment, and `from`
/// is returned when there is none. Targets inside an ellipse are returned as is.
pub fn clip(o: &Outline, from: Point, toward: Point) -> Point {
    if let Outline::Ellipse(r) = o {
        let c = r.center();
        let (dx, dy) = (toward.x - c.x, toward.y - c.y);
        let (a, b) = (r.w / 2.0, r.h / 2.0);
        let k = ((dx * dx) / (a * a) + (dy * dy) / (b * b)).sqrt();
        if k > 1e-6 && k >= 1.0 {
            return Point::new(c.x + dx / k, c.y + dy / k);
        }
        return toward;
    }
    let poly = polygon(o);
    let mut best: Option<f32> = None;
    for i in 0..poly.len() {
        if let Some(t) = seg_intersect(from, toward, poly[i], poly[(i + 1) % poly.len()]) {
            best = Some(best.map_or(t, |b: f32| b.max(t)));
        }
    }
    match best {
        Some(t) => Point::new(
            from.x + (toward.x - from.x) * t,
            from.y + (toward.y - from.y) * t,
        ),
        None => from,
    }
}

/// Whether `p` is inside `o`. Ellipses get one unit of slack so thin attribute circles stay clickable; polygons use even-odd ray casting.
pub fn contains(o: &Outline, p: Point) -> bool {
    match *o {
        Outline::Rect(r) => r.contains(p),
        Outline::Ellipse(r) => {
            let c = r.center();
            let (a, b) = (r.w / 2.0 + 1.0, r.h / 2.0 + 1.0);
            ((p.x - c.x) / a).powi(2) + ((p.y - c.y) / b).powi(2) <= 1.0
        }
        _ => {
            let poly = polygon(o);
            let mut inside = false;
            let mut j = poly.len() - 1;
            for i in 0..poly.len() {
                let (pi, pj) = (poly[i], poly[j]);
                if (pi.y > p.y) != (pj.y > p.y)
                    && p.x < (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y) + pi.x
                {
                    inside = !inside;
                }
                j = i;
            }
            inside
        }
    }
}

pub(super) fn dist_rect(r: &Rect, p: Point) -> f32 {
    let dx = (r.x - p.x).max(0.0).max(p.x - r.right());
    let dy = (r.y - p.y).max(0.0).max(p.y - r.bottom());
    (dx * dx + dy * dy).sqrt()
}

/// Shortest distance from `p` to the segment `a`-`b`.
pub fn dist_segment(p: Point, a: Point, b: Point) -> f32 {
    let (vx, vy) = (b.x - a.x, b.y - a.y);
    let len2 = vx * vx + vy * vy;
    let t = if len2 < 1e-6 {
        0.0
    } else {
        (((p.x - a.x) * vx + (p.y - a.y) * vy) / len2).clamp(0.0, 1.0)
    };
    p.distance(Point::new(a.x + vx * t, a.y + vy * t))
}
