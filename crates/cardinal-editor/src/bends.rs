use cardinal_core::layout;
use cardinal_core::{Diagram, Element, ElementId, Point};
use cardinal_i18n::tr;

use crate::doc::Document;

/// A bend handle of the selected line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bend {
    /// The stored point at this index of [`cardinal_core::Line::points`].
    At(usize),
    /// The middle of a segment: dragging it adds a point at this index.
    Split(usize),
}

/// The line's ends and its bends: the drawn first and last points with the stored bends between them.
fn control(diagram: &Diagram, element: &Element) -> Vec<Point> {
    let Some(line) = element.line() else {
        return Vec::new();
    };
    let route = layout::route(diagram, element);
    let (Some(first), Some(last)) = (route.first(), route.last()) else {
        return Vec::new();
    };
    let count = line.points.len();
    let via = if count > 2 {
        &line.points[1..count - 1]
    } else {
        &[][..]
    };
    let mut pts = vec![*first];
    pts.extend_from_slice(via);
    pts.push(*last);
    pts
}

/// Where the bend handles of `element` sit, each with what dragging it does. On a curve drawn through its bends, as on
/// Excalidraw boards, the handles that add a bend sit on the curve halfway between two bends.
pub fn handles(diagram: &Diagram, element: &Element) -> Vec<(Point, Bend)> {
    let pts = control(diagram, element);
    let through = diagram.kind.spec().whiteboard
        && element
            .line()
            .is_some_and(|l| l.bends == cardinal_core::Bends::Curved);
    let mut out = Vec::new();
    for (i, w) in pts.windows(2).enumerate() {
        if i > 0 {
            out.push((w[0], Bend::At(i)));
        }
        let chord = Point::new((w[0].x + w[1].x) / 2.0, (w[0].y + w[1].y) / 2.0);
        let middle = [chord, layout::through_at(&pts, i, 0.5)][through as usize];
        out.push((middle, Bend::Split(i + 1)));
    }
    out
}

/// The lone selected line of `doc`, when it can be bent: not a routed foreign key, a UML message or a freehand stroke.
pub fn bendable(doc: &Document) -> Option<(&Diagram, &Element)> {
    let [id] = doc.selection[..] else {
        return None;
    };
    let element = doc.diagram.get(id)?;
    let routed = cardinal_core::route::lookup(&doc.diagram, element).is_some()
        || cardinal_core::uml::message_route(&doc.diagram, element).is_some();
    let freehand = cardinal_core::extra::freehand(&element.extra);
    (element.line().is_some() && !routed && !freehand && doc.diagram.pickable(element))
        .then_some((&doc.diagram, element))
}

/// The bend handle of `element` under `point`, within 6 pixels at `zoom`.
pub fn bend_at(
    diagram: &Diagram,
    element: &Element,
    zoom: f32,
    point: Point,
) -> Option<(ElementId, Bend)> {
    let tol = 6.0 / zoom;
    handles(diagram, element)
        .into_iter()
        .find(|(h, _)| (h.x - point.x).abs() <= tol && (h.y - point.y).abs() <= tol)
        .map(|(_, b)| (element.id, b))
}

/// Removes bend `index` of line `id`, as one undo step.
pub fn remove_bend(doc: &mut Document, id: ElementId, index: usize) {
    doc.edit(tr!("canvas.edit.remove_bend"), |diagram| {
        if let Some(line) = diagram.get_mut(id).and_then(|e| e.line_mut()) {
            line.points.remove(index);
            line.smart = line.points.len() <= 2;
        }
    });
}

/// Moves bend `bend` of line `id` to `target`, lining it up with a neighbour within 6 pixels. The first move
/// (`recorded` false) records the undo step and adds the point for a split. Returns the bend now dragged, `None` when
/// `id` is not a line.
pub fn drag_bend(
    doc: &mut Document,
    id: ElementId,
    bend: Bend,
    recorded: bool,
    target: Point,
) -> Option<Bend> {
    if !recorded {
        doc.record(tr!("canvas.edit.bend"));
    }
    let zoom = doc.zoom;
    let pts = doc
        .diagram
        .get(id)
        .map(|e| control(&doc.diagram, e))
        .unwrap_or_default();
    let line = doc.diagram.get_mut(id).and_then(|e| e.line_mut())?;
    if line.points.len() < 2 {
        line.points = vec![pts[0], pts[pts.len() - 1]];
    }
    let i = match bend {
        Bend::At(i) => i,
        Bend::Split(i) => {
            line.points.insert(i, target);
            i
        }
    };
    line.smart = false;
    let snap = 6.0 / zoom;
    let mut point = target;
    let last = line.points.len() - 1;
    // The stored ends of an attached line can be stale, so the drawn ends stand in for them.
    let near = |index: usize| match index {
        0 => pts.first().copied(),
        index if index == last => pts.last().copied(),
        index => line.points.get(index).copied(),
    };
    for neighbour in [near(i - 1), near(i + 1)].into_iter().flatten() {
        if (neighbour.x - point.x).abs() <= snap {
            point.x = neighbour.x;
        }
        if (neighbour.y - point.y).abs() <= snap {
            point.y = neighbour.y;
        }
    }
    line.points[i] = point;
    doc.touch();
    Some(Bend::At(i))
}
