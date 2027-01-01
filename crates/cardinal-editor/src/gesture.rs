//! The rules of the canvas gestures, with no window: how a press picks what it acts on, how each drag advances with
//! the pointer, and what its release changes in the document. An interface turns its pointer events into diagram
//! points and calls these; it keeps only its own side effects (menus, cursors, focus, redraws).

use cardinal_core::layout::{self, guides, Hit};
use cardinal_core::{edit, extra, Diagram, Element, ElementId, ElementKind, Line, Point, Rect};
use cardinal_i18n::tr;

use crate::doc::Document;
use crate::geometry::{connectable, resized, HIT_PX};

/// Pointer travel, in pixels, below which releasing the arrow or line tool draws nothing.
const MIN_DRAG_PX: f32 = 4.0;
/// Points of a stroke, eraser or lasso trail closer than this many pixels to the previous one are dropped.
const MIN_STEP_PX: f32 = 2.0;
/// How close to the eraser trail an element is caught, in pixels.
const ERASE_REACH_PX: f32 = 6.0;
/// How close a moved selection comes to another shape's edge or middle before it snaps to it, in pixels.
const SNAP_PX: f32 = 6.0;

/// What lies under `point`, with the usual pointer tolerance at the document's zoom.
pub fn hit_at(doc: &Document, point: Point) -> Option<Hit> {
    layout::hit(&doc.diagram, point, HIT_PX / doc.zoom)
}

/// The view offset while panning: the offset `ox`, `oy` the pan began with, moved by the pointer's travel from
/// `start` to `position`, both in window pixels.
pub fn pan_offset(ox: f32, oy: f32, start: Point, position: Point) -> (f32, f32) {
    (ox + (position.x - start.x), oy + (position.y - start.y))
}

/// What a press on `target` with the Select tool selects. `add` (Shift or Ctrl) toggles the element in the
/// selection. A press inside a group that is already selected keeps it, so the group can be dragged, and returns the
/// next level in as what a release without moving selects. Returns the element pressed and that next level.
pub fn press_select(doc: &mut Document, target: Hit, add: bool) -> (ElementId, Option<ElementId>) {
    let id = doc.diagram.pick_target(target.id(), &[]);
    let inside = doc
        .diagram
        .owner_path(target.id())
        .iter()
        .skip(1)
        .any(|p| doc.selection.contains(p));
    let mut then_pick = None;
    if add {
        if doc.selection.contains(&id) {
            doc.selection.retain(|x| *x != id);
        } else {
            doc.selection.push(id);
        }
        doc.field = None;
    } else if inside {
        then_pick = Some(doc.diagram.pick_target(target.id(), &doc.selection));
    } else {
        if !doc.selection.contains(&id) {
            doc.select(vec![id]);
        }
        doc.field = match target {
            Hit::Field(table, i) if table == id => Some((table, i)),
            _ => None,
        };
    }
    (id, then_pick)
}

/// One step of moving the selection: the displacement since the last step and the guides to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoveStep {
    /// Total displacement from where the move began, after snapping.
    pub total: Point,
    /// Displacement to apply now: `total` minus what was already applied.
    pub dx: f32,
    pub dy: f32,
    /// The alignment guides the snap found, as segments.
    pub guides: Vec<(Point, Point)>,
}

impl MoveStep {
    /// Whether the step moves nothing.
    pub fn is_still(&self) -> bool {
        self.dx.abs() + self.dy.abs() < 0.01
    }
}

/// Where a move that began at `start`, and has applied `moved` so far, goes with the pointer at `point`. Unless
/// `free`, the selection snaps to the edges and middles of other shapes and straightens the lines it is linked by.
pub fn move_step(doc: &Document, start: Point, moved: Point, point: Point, free: bool) -> MoveStep {
    let raw = Point::new(point.x - start.x, point.y - start.y);
    let ids = &doc.selection;
    let mut travelling = ids.clone();
    travelling.extend(doc.diagram.held_by(ids));
    let snap = guides::selection_bounds(&doc.diagram, ids)
        .filter(|_| !free)
        .map(|now| {
            let at = now.translate(raw.x - moved.x, raw.y - moved.y);
            let others = guides::other_bounds(&doc.diagram, &travelling);
            let straight = guides::linked_bounds(&doc.diagram, &travelling);
            guides::snap_straight(at, &others, &straight, SNAP_PX / doc.zoom)
        })
        .unwrap_or_default();
    let total = Point::new(raw.x + snap.dx, raw.y + snap.dy);
    MoveStep {
        total,
        dx: total.x - moved.x,
        dy: total.y - moved.y,
        guides: snap.guides,
    }
}

/// Applies a move step to the selection. The first step of a gesture (`recorded` false) takes the undo entry.
pub fn apply_move(doc: &mut Document, dx: f32, dy: f32, recorded: bool) {
    let ids = doc.selection.clone();
    if !recorded {
        doc.record(if ids.len() == 1 {
            tr!("canvas.edit.move_element")
        } else {
            tr!("canvas.edit.move_elements")
        });
    }
    layout::move_elements(&mut doc.diagram, &ids, dx, dy);
    doc.touch();
}

/// Ends a move that changed the diagram: the selection joins the containers it was dropped on and stays where it
/// was put. Part of the move's undo step.
pub fn finish_move(doc: &mut Document) {
    let ids = doc.selection.clone();
    doc.diagram.adopt(&ids);
    // A node dragged by hand stays where it was dropped instead of snapping back into the layout.
    cardinal_layout::placed_by_hand(&mut doc.diagram);
    doc.touch();
}

/// Ends a rubber band from `start` to `cur`: selects the top-level elements it covers, adding to the selection when
/// `add`. A band smaller than 2 units is a plain click and selects nothing. Returns whether it selected.
pub fn finish_band(doc: &mut Document, start: Point, cur: Point, add: bool) -> bool {
    let rect = Rect::from_points(start, cur);
    if rect.w <= 2.0 && rect.h <= 2.0 {
        return false;
    }
    let mut ids: Vec<ElementId> = Vec::new();
    for id in layout::in_rect(&doc.diagram, rect) {
        let top = doc.diagram.pick_target(id, &[]);
        if !ids.contains(&top) {
            ids.push(top);
        }
    }
    if add {
        for id in ids {
            if !doc.selection.contains(&id) {
                doc.selection.push(id);
            }
        }
    } else {
        doc.select(ids);
    }
    true
}

/// One step of resizing element `id`, which was `orig`, by `handle` dragged from `start` to `point`. A picture keeps
/// its proportions unless `free` (Shift). The first step (`recorded` false) takes the undo entry.
pub fn resize_step(
    doc: &mut Document,
    id: ElementId,
    (handle, orig): (usize, Rect),
    (start, point): (Point, Point),
    free: bool,
    recorded: bool,
) {
    if !recorded {
        doc.record(tr!("canvas.edit.resize"));
    }
    if let Some(element) = doc.diagram.get_mut(id) {
        let ratio = element.picture.is_some() && !free;
        element.bounds = resized(element, orig, handle, (start, point), ratio);
    }
    doc.touch();
}

/// The rotation, in degrees from 0 to 360, of a shape turned about `center` by its knob dragged to `point`: whole
/// degrees, or steps of 15 when `coarse` (Shift).
pub fn rotation(center: Point, point: Point, coarse: bool) -> f32 {
    let raw = (point.y - center.y).atan2(point.x - center.x).to_degrees() + 90.0;
    let step = [1.0, 15.0][coarse as usize];
    ((raw / step).round() * step).rem_euclid(360.0)
}

/// One step of turning element `id` about `center` with the pointer at `point`. The first step (`recorded` false)
/// takes the undo entry.
pub fn rotate_step(
    doc: &mut Document,
    id: ElementId,
    center: Point,
    point: Point,
    coarse: bool,
    recorded: bool,
) {
    if !recorded {
        doc.record(tr!("canvas.edit.rotate"));
    }
    if let Some(element) = doc.diagram.get_mut(id) {
        element.rotation = rotation(center, point, coarse);
    }
    doc.touch();
}

/// Whether the pointer at `point` is outside link source `from`, which turns a link press into a drag.
pub fn outside_source(doc: &Document, from: ElementId, point: Point) -> bool {
    doc.diagram
        .get(from)
        .is_some_and(|e| !layout::drawn_bounds(e).contains(point))
}

/// What releasing a link drag from `from` at `point` did.
#[derive(Clone, Debug, PartialEq)]
pub enum LinkEnd {
    /// Nothing is under the pointer.
    NoTarget,
    /// Released on its own source without meaning to link it to itself.
    Ignored,
    /// The target is a line; links join shapes.
    OnLine,
    /// The link was made and `selected` selected; `to_self` when it joins a shape to itself.
    Linked {
        selected: Option<ElementId>,
        to_self: bool,
    },
    /// The diagram type refused the link, with its reason.
    Refused(String),
}

/// Links `from` to the element under `point`, as one undo step, and selects the new relationship (or the first thing
/// made). Linking a shape to itself happens only when `deliberate`. A sequence message lands at the height it was
/// dropped at.
pub fn finish_link(doc: &mut Document, from: ElementId, point: Point, deliberate: bool) -> LinkEnd {
    let Some(to) = hit_at(doc, point).map(|h| h.id()) else {
        return LinkEnd::NoTarget;
    };
    if to == from && !deliberate {
        return LinkEnd::Ignored;
    }
    if doc.diagram.get(to).is_some_and(|e| e.kind.is_connector()) {
        return LinkEnd::OnLine;
    }
    let mut probe = doc.diagram.clone();
    let made = match edit::connect(&mut probe, from, to) {
        Ok(made) => made,
        Err(reason) => return LinkEnd::Refused(reason),
    };
    if probe.kind == cardinal_core::DiagramKind::Sequence {
        if let Some(element) = made.first().and_then(|id| probe.get_mut(*id)) {
            cardinal_core::uml::set_message_height(element, point.y);
        }
    }
    cardinal_layout::keep_arranged(&mut probe);
    doc.commit(tr!("canvas.edit.link"), probe);
    let selected = made
        .iter()
        .copied()
        .find(|id| {
            doc.diagram
                .get(*id)
                .is_some_and(|e| matches!(e.kind, ElementKind::Relationship))
        })
        .or(made.first().copied());
    doc.select(selected.into_iter().collect());
    LinkEnd::Linked {
        selected,
        to_self: to == from,
    }
}

/// The shape an arrow end at `point` glues to: the topmost element under the pointer that lines can attach to.
pub fn glue_target(doc: &Document, point: Point) -> Option<ElementId> {
    let id = hit_at(doc, point)?.id();
    doc.diagram
        .get(id)
        .filter(|e| connectable(&e.kind))
        .map(|e| e.id)
}

/// Ends a drag of the arrow or line tool at `to`: draws the line from `from`, glued to `start` and to the shape under
/// `to`, in the active layer, and selects it. Returns `false`, changing nothing, when the drag was too short to mean
/// a line.
pub fn finish_draw(
    doc: &mut Document,
    (from, start): (Point, Option<ElementId>),
    to: Point,
    arrow: bool,
) -> bool {
    if (to.x - from.x).hypot(to.y - from.y) * doc.zoom < MIN_DRAG_PX {
        return false;
    }
    let end = glue_target(doc, to);
    let label = if arrow {
        tr!("canvas.edit.draw_arrow")
    } else {
        tr!("canvas.edit.draw_line")
    };
    let layer = doc.layer.filter(|_| !doc.diagram.layers.is_empty());
    let mut made = None;
    doc.edit(label, |diagram| {
        made = edit::draw_line(diagram, (from, start), (to, end), arrow);
        if let Some(element) = made.and_then(|id| diagram.get_mut(id)) {
            element.layer = layer;
        }
    });
    doc.select(made.into_iter().collect());
    true
}

/// Adds `point` to a pen stroke or lasso trail `pts` unless it is within 2 pixels of the last point at `zoom`.
/// Returns how far it was from the last point, in pixels, when it was added.
pub fn extend_trail(pts: &mut Vec<Point>, point: Point, zoom: f32) -> Option<f32> {
    let step = pts.last().map_or(f32::INFINITY, |q| {
        (point.x - q.x).hypot(point.y - q.y) * zoom
    });
    if step < MIN_STEP_PX {
        return None;
    }
    pts.push(point);
    Some(step)
}

/// Turns a finished pen stroke through `pts` into a freehand line in the active layer, as one undo step. A stroke
/// of fewer than two points draws nothing.
pub fn finish_stroke(doc: &mut Document, pts: Vec<Point>) -> bool {
    let Some(&first) = pts.first() else {
        return false;
    };
    if pts.len() < 2 {
        return false;
    }
    let layer = doc.layer.filter(|_| !doc.diagram.layers.is_empty());
    doc.edit(tr!("canvas.edit.draw"), |diagram| {
        let id = diagram.next_id();
        let bounds = pts
            .iter()
            .skip(1)
            .fold(Rect::from_points(first, first), |r, p| {
                r.union(&Rect::from_points(*p, *p))
            });
        let line = Line {
            points: pts,
            smart: false,
            width: 1.5,
            ..Line::default()
        };
        let mut element = Element::new(id, ElementKind::Line(line), bounds, "");
        element.extra.insert(extra::FREEHAND.into(), "1".into());
        element.layer = layer;
        diagram.elements.push(element);
    });
    true
}

/// Adds the element under `point` to what the eraser will remove, `doomed`: the whole group when it belongs to one.
pub fn catch_at(doc: &Document, point: Point, doomed: &mut Vec<ElementId>) {
    let diagram = &doc.diagram;
    let hit = layout::hit(diagram, point, ERASE_REACH_PX / doc.zoom)
        .map(|h| diagram.pick_target(h.id(), &[]));
    if let Some(id) = hit.filter(|id| !doomed.contains(id)) {
        doomed.push(id);
    }
}

/// Extends the eraser trail `pts` to `point` and catches what lies along the way since the last point. Returns
/// whether the trail grew.
pub fn extend_erase(
    doc: &Document,
    pts: &mut Vec<Point>,
    doomed: &mut Vec<ElementId>,
    point: Point,
) -> bool {
    let Some(&last) = pts.last() else {
        return false;
    };
    let Some(step) = extend_trail(pts, point, doc.zoom) else {
        return false;
    };
    let samples = (step / ERASE_REACH_PX).ceil().max(1.0) as usize;
    for i in 1..=samples {
        let progress = i as f32 / samples as f32;
        catch_at(
            doc,
            Point::new(
                last.x + (point.x - last.x) * progress,
                last.y + (point.y - last.y) * progress,
            ),
            doomed,
        );
    }
    true
}

/// Removes what the eraser caught, as one undo step. Returns whether anything was removed.
pub fn finish_erase(doc: &mut Document, doomed: &[ElementId]) -> bool {
    if doomed.is_empty() {
        return false;
    }
    doc.edit(tr!("canvas.edit.erase"), |diagram| {
        edit::delete(diagram, doomed);
        cardinal_layout::keep_arranged(diagram);
    });
    doc.selection.retain(|id| !doomed.contains(id));
    true
}

/// Selects what the closed lasso `pts` surrounds, adding to the selection when `add`. A lasso of fewer than three
/// points surrounds nothing, and without `add` clears the selection. Returns whether it selected anything.
pub fn finish_lasso(doc: &mut Document, pts: &[Point], add: bool) -> bool {
    if pts.len() < 3 {
        if !add {
            doc.select(Vec::new());
        }
        return false;
    }
    let mut ids: Vec<ElementId> = Vec::new();
    for id in surrounded(&doc.diagram, pts) {
        let top = doc.diagram.pick_target(id, &[]);
        if !ids.contains(&top) {
            ids.push(top);
        }
    }
    if add {
        ids.retain(|id| !doc.selection.contains(id));
        doc.selection.extend(ids);
    } else {
        doc.select(ids);
    }
    true
}

/// The pickable elements of `diagram` inside the polygon `pts`: shapes whose middle it surrounds, lines whose whole
/// route it does. Cardinality labels follow their line and groups their members.
pub fn surrounded(diagram: &Diagram, pts: &[Point]) -> Vec<ElementId> {
    cardinal_core::route::with_routes(diagram, || {
        diagram
            .elements
            .iter()
            .filter(|e| diagram.selectable(e))
            .filter(|e| match &e.kind {
                ElementKind::Line(_) => {
                    let route = layout::drawn_route(diagram, e);
                    !route.is_empty() && route.iter().all(|p| inside(pts, *p))
                }
                _ => inside(pts, layout::element_rect(diagram, e).center()),
            })
            .map(|e| e.id)
            .collect()
    })
}

/// Whether `point` is inside the polygon `poly`, by even-odd ray casting.
fn inside(poly: &[Point], point: Point) -> bool {
    let mut on = false;
    let mut previous = poly.last().copied();
    for &corner in poly {
        if let Some(other) = previous {
            if (corner.y > point.y) != (other.y > point.y)
                && point.x
                    < (other.x - corner.x) * (point.y - corner.y) / (other.y - corner.y) + corner.x
            {
                on = !on;
            }
        }
        previous = Some(corner);
    }
    on
}

#[cfg(test)]
mod tests;
