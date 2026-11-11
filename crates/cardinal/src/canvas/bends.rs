use cardinal_core::layout;
use cardinal_core::{Diagram, Element, ElementId, Point};
use cardinal_i18n::tr;

use crate::tools::Tool;
use crate::workspace::{Drag, Workspace};

/// A bend handle of the selected line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bend {
    /// The stored point at this index of [`cardinal_core::Line::points`].
    At(usize),
    /// The middle of a segment: dragging it adds a point at this index.
    Split(usize),
}

/// The line's ends and its bends: the drawn first and last points with the stored bends between them.
fn control(d: &Diagram, e: &Element) -> Vec<Point> {
    let Some(l) = e.line() else { return Vec::new() };
    let route = layout::route(d, e);
    let (Some(first), Some(last)) = (route.first(), route.last()) else {
        return Vec::new();
    };
    let n = l.points.len();
    let via = if n > 2 { &l.points[1..n - 1] } else { &[][..] };
    let mut pts = vec![*first];
    pts.extend_from_slice(via);
    pts.push(*last);
    pts
}

/// Where the bend handles of `e` sit, each with what dragging it does. On a curve drawn through its bends, as on
/// Excalidraw boards, the handles that add a bend sit on the curve halfway between two bends.
pub fn handles(d: &Diagram, e: &Element) -> Vec<(Point, Bend)> {
    let pts = control(d, e);
    let through = d.kind == cardinal_core::DiagramKind::Excalidraw
        && e.line()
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

impl Workspace {
    /// The lone selected line, when the Select tool is active and it can be bent: not a routed foreign key or a UML message.
    fn bendable(&self) -> Option<(&Diagram, &Element)> {
        let doc = self.doc()?;
        if doc.selection.len() != 1 || self.tool != Tool::Select {
            return None;
        }
        let e = doc.diagram.get(doc.selection[0])?;
        let routed = cardinal_core::route::lookup(&doc.diagram, e).is_some()
            || cardinal_core::uml::message_route(&doc.diagram, e).is_some();
        let freehand = e.extra.contains_key(cardinal_core::extra::FREEHAND);
        (e.line().is_some() && !routed && !freehand && doc.diagram.pickable(e))
            .then_some((&doc.diagram, e))
    }

    /// Bend handles to draw for the selection.
    pub(crate) fn bend_handles(&self) -> Vec<(Point, Bend)> {
        self.bendable()
            .map(|(d, e)| handles(d, e))
            .unwrap_or_default()
    }

    /// The bend handle under `p`, within 5 pixels.
    pub(crate) fn bend_at(&self, p: Point) -> Option<(ElementId, Bend)> {
        let (d, e) = self.bendable()?;
        let zoom = self.doc()?.zoom;
        let tol = 6.0 / zoom;
        handles(d, e)
            .into_iter()
            .find(|(h, _)| (h.x - p.x).abs() <= tol && (h.y - p.y).abs() <= tol)
            .map(|(_, b)| (e.id, b))
    }

    /// Starts dragging bend `bend` of line `id`, or removes the bend on a double click.
    pub(crate) fn press_bend(&mut self, id: ElementId, bend: Bend, double: bool) {
        if let Bend::At(i) = bend {
            if double {
                let Some(doc) = self.doc_mut() else { return };
                doc.edit(tr!("canvas.edit.remove_bend"), |d| {
                    if let Some(l) = d.get_mut(id).and_then(|e| e.line_mut()) {
                        l.points.remove(i);
                        l.smart = l.points.len() <= 2;
                    }
                });
                return;
            }
        }
        self.drag = Drag::Bend {
            id,
            bend,
            recorded: false,
        };
    }

    /// Moves the dragged bend to `p`, lining it up with a neighbour within 6 pixels. The first move records the undo step and adds the point for a split.
    pub(crate) fn drag_bend(&mut self, id: ElementId, bend: Bend, recorded: bool, p: Point) {
        let Some(doc) = self.doc_mut() else { return };
        if !recorded {
            doc.history.record(tr!("canvas.edit.bend"), &doc.diagram);
        }
        let zoom = doc.zoom;
        let pts = doc
            .diagram
            .get(id)
            .map(|e| control(&doc.diagram, e))
            .unwrap_or_default();
        let Some(l) = doc.diagram.get_mut(id).and_then(|e| e.line_mut()) else {
            return;
        };
        if l.points.len() < 2 {
            l.points = vec![pts[0], pts[pts.len() - 1]];
        }
        let i = match bend {
            Bend::At(i) => i,
            Bend::Split(i) => {
                l.points.insert(i, p);
                i
            }
        };
        l.smart = false;
        let snap = 6.0 / zoom;
        let mut q = p;
        let last = l.points.len() - 1;
        // The stored ends of an attached line can be stale, so the drawn ends stand in for them.
        let near = |n: usize| match n {
            0 => pts.first().copied(),
            n if n == last => pts.last().copied(),
            n => l.points.get(n).copied(),
        };
        for n in [near(i - 1), near(i + 1)].into_iter().flatten() {
            if (n.x - q.x).abs() <= snap {
                q.x = n.x;
            }
            if (n.y - q.y).abs() <= snap {
                q.y = n.y;
            }
        }
        l.points[i] = q;
        doc.touch();
        self.drag = Drag::Bend {
            id,
            bend: Bend::At(i),
            recorded: true,
        };
    }
}
