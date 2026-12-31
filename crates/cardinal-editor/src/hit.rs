//! What lies under the pointer on the canvas: resize handles and link ports. Tolerances are in screen pixels and
//! divided by the zoom, so they feel the same at any scale.

use cardinal_core::layout;
use cardinal_core::{ElementId, Point, Rect};

use crate::doc::Document;
use crate::geometry::{connectable, grips_fit, handle_points, ports, HANDLE, PORT_R};

/// How far around an element its link ports appear, in screen pixels.
const PORT_REACH: f32 = 22.0;

/// The resize handle under `point`, as (element, handle index, original bounds), or `None`.
///
/// Only a lone selected, resizable element shows handles. The grab area is the handle size or 4 pixels, whichever is
/// larger.
pub fn handle_at(doc: &Document, point: Point) -> Option<(ElementId, usize, Rect)> {
    let [id] = doc.selection[..] else {
        return None;
    };
    let element = doc.diagram.get(id)?;
    if !element.kind.is_box() || !grips_fit(layout::drawn_bounds(element), doc.zoom) {
        return None;
    }
    let tol = (HANDLE / doc.zoom).max(4.0);
    handle_points(element, doc.zoom)
        .iter()
        .position(|h| (h.x - point.x).abs() <= tol && (h.y - point.y).abs() <= tol)
        .map(|i| (element.id, i, element.bounds))
}

/// The connectable, unlocked top-level element whose neighborhood (22 pixels around it) contains `point`, topmost
/// first. This decides whose link ports appear. Diagrams whose lines are drawn freely have none.
pub fn port_owner_near(doc: &Document, point: Point) -> Option<ElementId> {
    if doc.diagram.kind.spec().free_lines {
        return None;
    }
    let reach = PORT_REACH / doc.zoom;
    doc.hit_index()
        .near(point, reach)
        .into_iter()
        .rev()
        .filter_map(|at| doc.diagram.elements.get(at))
        .filter(|e| connectable(&e.kind) && e.parent.is_none() && doc.diagram.pickable(e))
        .find(|e| layout::drawn_bounds(e).inflate(reach).contains(point))
        .map(|e| e.id)
}

/// Whether one of the link ports of `owner` lies under `point`, within a port plus 2 pixels.
pub fn on_port(doc: &Document, owner: ElementId, point: Point) -> bool {
    let Some(element) = doc.diagram.get(owner) else {
        return false;
    };
    if !grips_fit(layout::drawn_bounds(element), doc.zoom) {
        return false;
    }
    let tol = (PORT_R + 2.0) / doc.zoom;
    ports(layout::drawn_bounds(element), doc.zoom)
        .iter()
        .map(|&q| layout::to_world(element, q))
        .any(|q| (q.x - point.x).abs() <= tol && (q.y - point.y).abs() <= tol)
}
