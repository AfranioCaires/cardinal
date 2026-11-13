//! Hit testing and rectangle selection against the routed geometry.

use super::*;
use crate::geom::{Point, Rect};
use crate::model::*;

/// Bounding box of `e` as drawn: the routed path for lines, the label box for cardinalities, [`drawn_bounds`] otherwise.
pub fn element_rect(d: &Diagram, e: &Element) -> Rect {
    match &e.kind {
        ElementKind::Line(_) => {
            let pts = drawn_route(d, e);
            if pts.is_empty() {
                return e.bounds;
            }
            pts.iter()
                .skip(1)
                .fold(Rect::new(pts[0].x, pts[0].y, 0.0, 0.0), |r, p| {
                    r.union(&Rect::new(p.x, p.y, 0.0, 0.0))
                })
        }
        ElementKind::Cardinality(_) => card_rect(d, e),
        _ => turned_box(drawn_bounds(e), turn(e)),
    }
}

/// Union of [`element_rect`] over the whole diagram, or `None` when empty. Used for fit-to-screen and export bounds.
pub fn extent(d: &Diagram) -> Option<Rect> {
    crate::route::with_routes(d, || {
        let mut it = d.elements.iter().map(|e| element_rect(d, e));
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

/// Whether `p` falls on the disclosure triangle of field `i` of collection `e`, the one that shows or hides the
/// fields nested under it.
pub fn on_disclosure(e: &Element, i: usize, p: Point) -> bool {
    let Some(t) = e.table() else { return false };
    if !crate::model::has_children(&t.fields, i) {
        return false;
    }
    let x = drawn_bounds(e).x + 8.0 + t.fields[i].depth as f32 * super::NEST_INDENT;
    (x - 2.0..x + super::DISCLOSURE_W).contains(&p.x)
}

/// Topmost element under `p`, or `None`.
///
/// `tol` is the pick distance in diagram units for thin targets (lines and
/// specialization triangles). Cardinality labels win over everything below them, then
/// elements are tried in reverse paint order, and containers (swimlanes, frames, UML boundaries)
/// only last, so whatever sits inside them wins. Clicking a table row reports [`Hit::Field`]; the
/// header reports the table.
///
/// Locked elements, elements on hidden or locked layers and groups are skipped, so clicks reach whatever is below them; see [`hit_any`].
pub fn hit(d: &Diagram, p: Point, tol: f32) -> Option<Hit> {
    crate::route::with_routes(d, || hit_inner(d, p, tol, |e| d.pickable(e)))
}

/// Like [`hit`], but locked elements and locked layers count too, for the context menu that unlocks them.
pub fn hit_any(d: &Diagram, p: Point, tol: f32) -> Option<Hit> {
    crate::route::with_routes(d, || hit_inner(d, p, tol, |e| d.shown(e)))
}

fn hit_inner(d: &Diagram, p: Point, tol: f32, pick: impl Fn(&Element) -> bool) -> Option<Hit> {
    // Groups draw nothing, so only their members can be hit.
    let pick = |e: &&Element| pick(e) && !matches!(e.kind, ElementKind::Group);
    // Front to back: the front layer first, then the paint order within each layer.
    let mut order: Vec<&Element> = d.elements.iter().filter(pick).collect();
    order.sort_by_key(|e| d.layer_index(e));
    order.reverse();
    for e in order.iter().copied() {
        if let ElementKind::Cardinality(_) = e.kind {
            if card_rect(d, e).inflate(1.0).contains(p) {
                return Some(Hit::Element(e.id));
            }
        }
    }
    for e in order {
        match &e.kind {
            ElementKind::Cardinality(_) => {}
            ElementKind::Line(_) => {
                let pts = drawn_route(d, e);
                if pts.windows(2).any(|w| dist_segment(p, w[0], w[1]) <= tol) {
                    return Some(Hit::Element(e.id));
                }
            }
            ElementKind::Table(t) => {
                let b = drawn_bounds(e);
                if b.contains(p) {
                    let row = ((p.y - b.y - HEADER_H) / ROW_H).floor();
                    let field = (row >= 0.0)
                        .then(|| t.rows().get(row as usize).copied())
                        .flatten();
                    if let Some(i) = field {
                        return Some(Hit::Field(e.id, i));
                    }
                    return Some(Hit::Element(e.id));
                }
            }
            ElementKind::Attribute(_) => {
                if e.bounds.inflate(1.0).contains(p) {
                    return Some(Hit::Element(e.id));
                }
            }
            ElementKind::Specialization(_) | ElementKind::Union(_) => {
                if e.bounds.inflate(tol).contains(p) {
                    return Some(Hit::Element(e.id));
                }
            }
            _ => {
                if crate::shapes::is_container(e) {
                    continue;
                }
                if contains_on(e, p)
                    || (matches!(e.kind, ElementKind::Text | ElementKind::Legend { .. })
                        && e.bounds.contains(p))
                {
                    return Some(Hit::Element(e.id));
                }
            }
        }
    }
    d.elements
        .iter()
        .rev()
        .filter(|e| crate::shapes::is_container(e))
        .find(|e| contains_on(e, p))
        .map(|e| Hit::Element(e.id))
}

/// Elements selected by a rubber band over `r`: shapes that intersect it, and lines only when every point of the route is inside. Cardinality labels follow their line and are never returned.
pub fn in_rect(d: &Diagram, r: Rect) -> Vec<ElementId> {
    d.elements
        .iter()
        .filter(|e| !matches!(e.kind, ElementKind::Cardinality(_) | ElementKind::Group))
        .filter(|e| d.pickable(e))
        .filter(|e| match &e.kind {
            ElementKind::Line(_) => {
                let pts = drawn_route(d, e);
                !pts.is_empty() && pts.iter().all(|p| r.contains(*p))
            }
            _ => r.intersects(&element_rect(d, e)),
        })
        .map(|e| e.id)
        .collect()
}
