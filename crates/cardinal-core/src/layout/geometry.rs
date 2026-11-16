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
pub fn attribute_circle(element: &Element) -> Rect {
    let side = element.bounds.h.clamp(8.0, 16.0);
    let y = element.bounds.y + (element.bounds.h - side) / 2.0;
    match &element.kind {
        ElementKind::Attribute(attribute) if attribute.direction != 0 => {
            Rect::new(element.bounds.right() - side, y, side, side)
        }
        _ => Rect::new(element.bounds.x, y, side, side),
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
pub fn table_size(element: &Element) -> (f32, f32) {
    match &element.kind {
        ElementKind::Table(table) => {
            let (w, h) = crate::convert::estimate_table_size(&element.text, &table.fields);
            (element.bounds.w.max(w), h)
        }
        _ => (element.bounds.w, element.bounds.h),
    }
}

/// Rectangle an element occupies on screen: the stored bounds, except for tables, which grow to fit their fields.
pub fn drawn_bounds(element: &Element) -> Rect {
    match &element.kind {
        ElementKind::Table(_) => {
            let (w, h) = table_size(element);
            Rect::new(element.bounds.x, element.bounds.y, w, h)
        }
        _ => element.bounds,
    }
}

/// Silhouette used for attaching lines and for hit testing. Shapes follow their catalogue glyph and unknown glyphs are rectangles.
pub fn outline(element: &Element) -> Outline {
    let bounds = drawn_bounds(element);
    match &element.kind {
        ElementKind::Relationship => Outline::Diamond(bounds),
        ElementKind::Attribute(_) => Outline::Ellipse(attribute_circle(element)),
        ElementKind::Specialization(specialization) | ElementKind::Union(specialization) => {
            Outline::Triangle(triangle(bounds, specialization.direction))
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
            ) => Outline::Ellipse(bounds),
            crate::shapes::Glyph::Diamond
            | crate::shapes::Glyph::Bpmn(crate::shapes::Bpmn::Gateway) => Outline::Diamond(bounds),
            crate::shapes::Glyph::Triangle => Outline::Triangle(triangle(bounds, 0)),
            _ => Outline::Rect(bounds),
        },
        _ => Outline::Rect(bounds),
    }
}

/// Point a line aims at: the center, or the centroid for triangles, turned with the element.
pub fn anchor(element: &Element) -> Point {
    super::to_world(element, upright_anchor(element))
}

fn upright_anchor(element: &Element) -> Point {
    match outline(element) {
        Outline::Ellipse(rect) | Outline::Rect(rect) | Outline::Diamond(rect) => rect.center(),
        Outline::Triangle(corners) => Point::new(
            (corners[0].x + corners[1].x + corners[2].x) / 3.0,
            (corners[0].y + corners[1].y + corners[2].y) / 3.0,
        ),
    }
}

fn polygon(outline: &Outline) -> Vec<Point> {
    match *outline {
        Outline::Rect(rect) => vec![
            Point::new(rect.x, rect.y),
            Point::new(rect.right(), rect.y),
            Point::new(rect.right(), rect.bottom()),
            Point::new(rect.x, rect.bottom()),
        ],
        Outline::Diamond(rect) => rect.diamond().to_vec(),
        Outline::Triangle(corners) => corners.to_vec(),
        Outline::Ellipse(rect) => rect.ellipse_points(32),
    }
}

/// Where the segment `start`..`end` crosses `other_start`..`other_end`, as a fraction of the way from `start` to `end`; `None` for parallel or disjoint segments.
pub(crate) fn seg_intersect(
    start: Point,
    end: Point,
    other_start: Point,
    other_end: Point,
) -> Option<f32> {
    let along = (end.x - start.x, end.y - start.y);
    let other_along = (other_end.x - other_start.x, other_end.y - other_start.y);
    let den = along.0 * other_along.1 - along.1 * other_along.0;
    if den.abs() < 1e-6 {
        return None;
    }
    let fraction = ((other_start.x - start.x) * other_along.1
        - (other_start.y - start.y) * other_along.0)
        / den;
    let other_fraction =
        ((other_start.x - start.x) * along.1 - (other_start.y - start.y) * along.0) / den;
    ((0.0..=1.0).contains(&fraction) && (0.0..=1.0).contains(&other_fraction)).then_some(fraction)
}

/// Where the segment from `from` toward `toward` meets the outline `outline`.
///
/// For an ellipse the point is on the ray from the center toward `toward` and `from`
/// is ignored. For polygons it is the intersection farthest along the segment, and `from`
/// is returned when there is none. Targets inside an ellipse are returned as is.
pub fn clip(outline: &Outline, from: Point, toward: Point) -> Point {
    if let Outline::Ellipse(rect) = outline {
        let point = rect.center();
        let (dx, dy) = (toward.x - point.x, toward.y - point.y);
        let (radius_x, radius_y) = (rect.w / 2.0, rect.h / 2.0);
        let k = ((dx * dx) / (radius_x * radius_x) + (dy * dy) / (radius_y * radius_y)).sqrt();
        if k >= 1.0 {
            return Point::new(point.x + dx / k, point.y + dy / k);
        }
        return toward;
    }
    let poly = polygon(outline);
    let mut best: Option<f32> = None;
    for i in 0..poly.len() {
        if let Some(fraction) = seg_intersect(from, toward, poly[i], poly[(i + 1) % poly.len()]) {
            best = Some(best.map_or(fraction, |b: f32| b.max(fraction)));
        }
    }
    match best {
        Some(fraction) => Point::new(
            from.x + (toward.x - from.x) * fraction,
            from.y + (toward.y - from.y) * fraction,
        ),
        None => from,
    }
}

/// Whether `point` is inside `outline`. Ellipses get one unit of slack so thin attribute circles stay clickable; polygons use even-odd ray casting.
pub fn contains(outline: &Outline, point: Point) -> bool {
    match *outline {
        Outline::Rect(rect) => rect.contains(point),
        Outline::Ellipse(rect) => {
            let center = rect.center();
            let (radius_x, radius_y) = (rect.w / 2.0 + 1.0, rect.h / 2.0 + 1.0);
            ((point.x - center.x) / radius_x).powi(2) + ((point.y - center.y) / radius_y).powi(2)
                <= 1.0
        }
        _ => {
            let poly = polygon(outline);
            let mut inside = false;
            let mut j = poly.len() - 1;
            for i in 0..poly.len() {
                let (pi, pj) = (poly[i], poly[j]);
                if (pi.y > point.y) != (pj.y > point.y)
                    && point.x < (pj.x - pi.x) * (point.y - pi.y) / (pj.y - pi.y) + pi.x
                {
                    inside = !inside;
                }
                j = i;
            }
            inside
        }
    }
}

pub(super) fn dist_rect(rect: &Rect, point: Point) -> f32 {
    let dx = (rect.x - point.x).max(0.0).max(point.x - rect.right());
    let dy = (rect.y - point.y).max(0.0).max(point.y - rect.bottom());
    (dx * dx + dy * dy).sqrt()
}

/// Shortest distance from `point` to the segment `start`-`end`.
pub fn dist_segment(point: Point, start: Point, end: Point) -> f32 {
    let (vx, vy) = (end.x - start.x, end.y - start.y);
    let len2 = vx * vx + vy * vy;
    let fraction = if len2 < 1e-6 {
        0.0
    } else {
        (((point.x - start.x) * vx + (point.y - start.y) * vy) / len2).clamp(0.0, 1.0)
    };
    point.distance(Point::new(start.x + vx * fraction, start.y + vy * fraction))
}
