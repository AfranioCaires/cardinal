//! Hit testing and rectangle selection against the routed geometry.

use super::*;
use crate::geom::{Point, Rect};
use crate::model::*;
use std::borrow::Cow;

/// Bounding box of `element` as drawn: the routed path for lines, the label box for cardinalities, [`drawn_bounds`] otherwise.
pub fn element_rect(diagram: &Diagram, element: &Element) -> Rect {
    match &element.kind {
        ElementKind::Line(_) => {
            let pts = drawn_route(diagram, element);
            if pts.is_empty() {
                return element.bounds;
            }
            pts.iter()
                .skip(1)
                .fold(Rect::new(pts[0].x, pts[0].y, 0.0, 0.0), |r, p| {
                    r.union(&Rect::new(p.x, p.y, 0.0, 0.0))
                })
        }
        ElementKind::Cardinality(_) => card_rect(diagram, element),
        _ => turned_box(drawn_bounds(element), turn(element)),
    }
}

/// Union of [`element_rect`] over the whole diagram, or `None` when empty. Used for fit-to-screen and export bounds.
pub fn extent(diagram: &Diagram) -> Option<Rect> {
    crate::route::with_routes(diagram, || {
        let mut it = diagram.elements.iter().map(|e| element_rect(diagram, e));
        let first = it.next()?;
        Some(it.fold(first, |a, b| a.union(&b)))
    })
}

/// Result of `hit`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Element(ElementId),
    /// A row of a table, as an index into its fields.
    Field(ElementId, usize),
}

impl Hit {
    /// The element hit, whichever variant.
    pub fn id(self) -> ElementId {
        match self {
            Hit::Element(id) | Hit::Field(id, _) => id,
        }
    }
}

/// Whether `point` falls on the disclosure triangle of field `i` of collection `element`, the one that shows or hides
/// the fields nested under it.
pub fn on_disclosure(element: &Element, i: usize, point: Point) -> bool {
    let Some(table) = element.table() else {
        return false;
    };
    if !crate::model::has_children(&table.fields, i) {
        return false;
    }
    let x = drawn_bounds(element).x + 8.0 + table.fields[i].depth as f32 * super::NEST_INDENT;
    (x - 2.0..x + super::DISCLOSURE_W).contains(&point.x)
}

/// Topmost element under `point`, or `None`.
///
/// `tol` is the pick distance in diagram units for thin targets (lines and
/// specialization triangles). Cardinality labels win over everything below them, then
/// elements are tried in reverse paint order, and containers (swimlanes, frames, UML boundaries)
/// only last, so whatever sits inside them wins. Clicking a table row reports [`Hit::Field`]; the
/// header reports the table.
///
/// Locked elements, elements on hidden or locked layers and groups are skipped, so clicks reach whatever is below them; see [`hit_any`].
pub fn hit(diagram: &Diagram, point: Point, tol: f32) -> Option<Hit> {
    crate::route::with_routes(diagram, || {
        hit_inner(diagram, point, tol, |e| diagram.pickable(e))
    })
}

/// How far, in diagram units, a finger still picks what it did not land on.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    /// From the edge of a shape.
    pub shape: f32,
    /// From the path or the text of a line, which are too thin to land on.
    pub line: f32,
}

/// Like [`hit`], for a finger: what is right under `point` wins, then the nearest element within `reach`, lines
/// measured to their path or their text. A container only wins when nothing in it is that near.
pub fn hit_within(diagram: &Diagram, point: Point, reach: Reach) -> Option<Hit> {
    let exact = hit(diagram, point, 1.0);
    let contained = |id| diagram.get(id).is_some_and(crate::shapes::is_container);
    if exact.is_some_and(|hit| !contained(hit.id())) {
        return exact;
    }
    crate::route::with_routes(diagram, || {
        diagram
            .elements
            .iter()
            .filter(|e| diagram.pickable(e) && !crate::shapes::is_container(e))
            .filter(|e| !matches!(e.kind, ElementKind::Group))
            .filter_map(|e| {
                let (distance, most) = if e.kind.is_line() {
                    (line_distance(diagram, e, point)?, reach.line)
                } else {
                    (dist_rect(&element_rect(diagram, e), point), reach.shape)
                };
                (distance <= most).then_some((distance, e.id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| Hit::Element(id))
    })
    .or(exact)
}

/// How far `point` is from the drawn path of `line` or from its text, the nearer of the two.
fn line_distance(diagram: &Diagram, line: &Element, point: Point) -> Option<f32> {
    let route = drawn_route(diagram, line);
    let path = route
        .windows(2)
        .filter_map(|ends| match ends {
            [start, end] => Some(dist_segment(point, *start, *end)),
            _ => None,
        })
        .min_by(f32::total_cmp)?;
    let text = line_text(line, &route).map_or(f32::MAX, |text| dist_rect(&text, point));
    Some(path.min(text))
}

/// Like [`hit`], but locked elements and locked layers count too, for the context menu that unlocks them.
pub fn hit_any(diagram: &Diagram, point: Point, tol: f32) -> Option<Hit> {
    crate::route::with_routes(diagram, || {
        hit_inner(diagram, point, tol, |e| diagram.shown(e))
    })
}

fn hit_inner(
    diagram: &Diagram,
    point: Point,
    tol: f32,
    pick: impl Fn(&Element) -> bool,
) -> Option<Hit> {
    let order = diagram
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| pick(e) && !matches!(e.kind, ElementKind::Group))
        .collect();
    let containers = diagram.elements.iter().rev();
    resolve(
        diagram,
        point,
        tol,
        order,
        containers,
        |_, element| Cow::Owned(drawn_route(diagram, element)),
        |_, element| card_rect(diagram, element),
    )
}

/// The topmost hit among `order`, the pickable elements as (position in the diagram, element) in paint order, then
/// among `containers`, every container from the last to the first. Lines and cardinality labels are measured through
/// `line_points` and `label_rect`, so an index can answer from what it stored.
pub(super) fn resolve<'a>(
    diagram: &Diagram,
    point: Point,
    tol: f32,
    mut order: Vec<(usize, &'a Element)>,
    containers: impl Iterator<Item = &'a Element>,
    line_points: impl Fn(usize, &Element) -> Cow<'a, [Point]>,
    label_rect: impl Fn(usize, &Element) -> Rect,
) -> Option<Hit> {
    // Front to back: the front layer first, then the paint order within each layer.
    order.sort_by_key(|(_, e)| diagram.layer_index(e));
    order.reverse();
    for (at, element) in order.iter().copied() {
        if let ElementKind::Cardinality(_) = element.kind {
            if label_rect(at, element).inflate(1.0).contains(point) {
                return Some(Hit::Element(element.id));
            }
        }
    }
    for (at, element) in order {
        match &element.kind {
            ElementKind::Cardinality(_) => {}
            ElementKind::Line(_) => {
                let pts = line_points(at, element);
                if pts
                    .windows(2)
                    .any(|w| dist_segment(point, w[0], w[1]) <= tol)
                {
                    return Some(Hit::Element(element.id));
                }
            }
            ElementKind::Table(table) => {
                let bounds = drawn_bounds(element);
                if bounds.contains(point) {
                    let field = row_at(bounds, point.y).and_then(|r| table.rows().get(r).copied());
                    if let Some(i) = field {
                        return Some(Hit::Field(element.id, i));
                    }
                    return Some(Hit::Element(element.id));
                }
            }
            ElementKind::Attribute(_) => {
                if element.bounds.inflate(1.0).contains(point) {
                    return Some(Hit::Element(element.id));
                }
            }
            ElementKind::Specialization(_) | ElementKind::Union(_) => {
                if element.bounds.inflate(tol).contains(point) {
                    return Some(Hit::Element(element.id));
                }
            }
            _ => {
                if crate::shapes::is_container(element) {
                    continue;
                }
                if contains_on(element, point)
                    || (matches!(element.kind, ElementKind::Text | ElementKind::Legend { .. })
                        && element.bounds.contains(point))
                {
                    return Some(Hit::Element(element.id));
                }
            }
        }
    }
    containers
        .filter(|e| crate::shapes::is_container(e))
        .find(|e| contains_on(e, point))
        .map(|e| Hit::Element(e.id))
}

/// Elements selected by a rubber band over `rect`: shapes that intersect it, and lines only when every point of the route is inside. Cardinality labels follow their line and are never returned.
pub fn in_rect(diagram: &Diagram, rect: Rect) -> Vec<ElementId> {
    diagram
        .elements
        .iter()
        .filter(|e| diagram.selectable(e))
        .filter(|e| match &e.kind {
            ElementKind::Line(_) => {
                let pts = drawn_route(diagram, e);
                !pts.is_empty() && pts.iter().all(|p| rect.contains(*p))
            }
            _ => rect.intersects(&element_rect(diagram, e)),
        })
        .map(|e| e.id)
        .collect()
}
