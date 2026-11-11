use cardinal_core::layout::drawn_bounds;
use cardinal_core::{edit, Diagram, DiagramKind, ElementId, ElementKind, Point, Rect};
use cardinal_i18n::tr;
use gpui::{Context, Window};

use crate::workspace::{Tone, Workspace};

/// Space left between a shape and the copy made next to it, in diagram units.
const GAP: f32 = 60.0;

/// Which of the four ports of `r` (top, right, bottom, left) is nearest to `p`.
pub fn port_side(r: Rect, p: Point) -> usize {
    let c = r.center();
    let (dx, dy) = ((p.x - c.x) / r.w.max(1.0), (p.y - c.y) / r.h.max(1.0));
    if dx.abs() > dy.abs() {
        return [3, 1][(dx > 0.0) as usize];
    }
    [0, 2][(dy > 0.0) as usize]
}

/// Where a copy of the shape at `r` goes on `side`: one gap away, or further out while that spot is taken.
fn free_spot(d: &Diagram, from: ElementId, r: Rect, side: usize) -> Rect {
    let (ux, uy) = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)][side];
    let step = (ux * (r.w + GAP), uy * (r.h + GAP));
    let taken = |at: Rect| {
        d.elements.iter().any(|e| {
            e.id != from
                && e.parent.is_none()
                && !matches!(
                    e.kind,
                    ElementKind::Line(_) | ElementKind::Cardinality(_) | ElementKind::Group
                )
                && !e.container
                && d.shown(e)
                && drawn_bounds(e).intersects(&at.inflate(8.0))
        })
    };
    let mut at = r.translate(step.0, step.1);
    for _ in 0..6 {
        if !taken(at) {
            break;
        }
        at = at.translate(step.0, step.1);
    }
    at
}

impl Workspace {
    /// Puts an empty copy of shape `from` on `side` and links the two, as one undo step, then selects the copy and focuses its name.
    pub(crate) fn sprout(
        &mut self,
        from: ElementId,
        side: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        if doc.diagram.kind == DiagramKind::MindMap {
            self.grow_topic(from, window, cx);
            return;
        }
        let Some(doc) = self.doc_mut() else { return };
        let Some(src) = doc.diagram.get(from).cloned() else {
            return;
        };
        let mut probe = doc.diagram.clone();
        let id = probe.next_id();
        let mut e = src.clone();
        e.id = id;
        e.text.clear();
        e.bounds = free_spot(&probe, from, src.bounds, side);
        e.locked = false;
        e.container = false;
        e.extra.retain(|k, _| k == cardinal_drawio::keys::STYLE);
        if let ElementKind::Table(t) = &mut e.kind {
            t.fields.clear();
        }
        probe.elements.push(e);
        if probe.kind == DiagramKind::Document {
            edit::add_field(&mut probe, id, true, false);
        }
        let linked = match probe.kind {
            DiagramKind::Logical => edit::connect_tables(&mut probe, from, id),
            DiagramKind::Document => edit::connect_collections(&mut probe, from, id),
            DiagramKind::Conceptual => edit::connect_conceptual(&mut probe, from, id),
            _ => edit::connect_shapes(&mut probe, from, id),
        };
        if let Err(msg) = &linked {
            self.say(msg.clone(), Tone::Error);
            return;
        }
        cardinal_layout::keep_arranged(&mut probe);
        let doc = self.doc_mut().unwrap();
        doc.history.record(tr!("canvas.edit.sprout"), &doc.diagram);
        doc.diagram = probe;
        doc.diagram.adopt(&[id]);
        doc.touch();
        doc.select(vec![id]);
        self.inspector.invalidate();
        self.reveal_properties(cx);
        self.inspector.focus_name_next(window, cx);
    }
}
