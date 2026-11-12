use cardinal_core::layout::drawn_bounds;
use cardinal_core::{edit, Diagram, DiagramKind, ElementId, ElementKind, Point, Rect};
use cardinal_i18n::tr;
use gpui::{Context, Window};

use crate::tools::Tool;
use crate::workspace::{Tone, Workspace};

/// The shapes offered by the menu of a link port.
mod menu;

/// The menu open on a link port: what can grow from shape `from` on `side`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SproutMenu {
    pub from: ElementId,
    /// Side of the port: 0 top, 1 right, 2 bottom, 3 left.
    pub side: usize,
}

/// The shapes that can grow from a port on diagrams of kind `k`, as indexes into `cardinal_core::shapes::SHAPES`:
/// the shape tools of the kind, without the frames that hold other shapes.
pub(crate) fn choices(k: DiagramKind) -> Vec<u8> {
    Tool::for_kind(k)
        .into_iter()
        .filter_map(|t| match t {
            Tool::Shape(i) => Some(i),
            _ => None,
        })
        .filter(|i| {
            cardinal_core::shapes::SHAPES
                .get(*i as usize)
                .is_some_and(|d| !d.glyph.is_container())
        })
        .collect()
}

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

/// Where a new shape `size` large goes on `side` of the shape at `r`: one gap away and centered on it, or further out
/// while that spot is taken.
fn free_spot(d: &Diagram, from: ElementId, r: Rect, size: (f32, f32), side: usize) -> Rect {
    let (ux, uy) = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)][side];
    let c = r.center();
    let first = (
        ux * ((r.w + size.0) / 2.0 + GAP),
        uy * ((r.h + size.1) / 2.0 + GAP),
    );
    let step = (ux * (size.0 + GAP), uy * (size.1 + GAP));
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
    let mut at = Rect::new(
        (c.x - size.0 / 2.0 + first.0).round(),
        (c.y - size.1 / 2.0 + first.1).round(),
        size.0,
        size.1,
    );
    for _ in 0..6 {
        if !taken(at) {
            break;
        }
        at = at.translate(step.0, step.1);
    }
    at
}

impl Workspace {
    /// Handles a click on the port of shape `from` on `side`: opens the menu of shapes that can grow there, or grows
    /// a copy at once on diagrams with nothing else to offer.
    pub(crate) fn port_click(
        &mut self,
        from: ElementId,
        side: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(kind) = self.doc().map(|d| d.diagram.kind) else {
            return;
        };
        if kind == DiagramKind::MindMap || choices(kind).is_empty() {
            self.sprout(from, side, None, window, cx);
            return;
        }
        self.sprout_menu = Some(SproutMenu { from, side });
        cx.notify();
    }

    /// Puts a new shape on `side` of shape `from` and links the two, as one undo step, then selects it and focuses
    /// its name. The new shape is `shape`, an index into `cardinal_core::shapes::SHAPES`, or an empty copy of `from`.
    pub(crate) fn sprout(
        &mut self,
        from: ElementId,
        side: usize,
        shape: Option<u8>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sprout_menu = None;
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
        let def = shape.and_then(|i| cardinal_core::shapes::SHAPES.get(i as usize));
        let id = match def {
            Some(def) => {
                let id = edit::create_shape(&mut probe, def, src.bounds.center());
                let size = probe.get(id).map_or(def.size, |e| (e.bounds.w, e.bounds.h));
                let spot = free_spot(&probe, from, src.bounds, size, side);
                if let Some(e) = probe.get_mut(id) {
                    e.bounds = spot;
                    e.layer = src.layer;
                }
                id
            }
            None => {
                let id = probe.next_id();
                let mut e = src.clone();
                e.id = id;
                e.text.clear();
                e.bounds = free_spot(&probe, from, src.bounds, (src.bounds.w, src.bounds.h), side);
                e.locked = false;
                e.container = false;
                e.owner = None;
                e.rich = None;
                e.link.clear();
                e.notes.clear();
                e.dictionary.clear();
                e.extra.retain(|k, _| k == cardinal_drawio::keys::STYLE);
                if let ElementKind::Table(t) = &mut e.kind {
                    t.fields.clear();
                }
                probe.elements.push(e);
                id
            }
        };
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
        doc.record(tr!("canvas.edit.sprout"));
        doc.diagram = probe;
        doc.diagram.adopt(&[id]);
        doc.touch();
        doc.select(vec![id]);
        self.inspector.invalidate();
        self.reveal_properties(cx);
        self.inspector.focus_name_next(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_offer_the_kind_shapes_without_frames() {
        let flow = choices(DiagramKind::Flowchart);
        assert!(!flow.is_empty());
        assert!(flow.iter().all(|i| {
            let d = &cardinal_core::shapes::SHAPES[*i as usize];
            d.kind == DiagramKind::Flowchart && !d.glyph.is_container()
        }));
        assert!(choices(DiagramKind::Conceptual).is_empty());
    }

    #[test]
    fn a_new_shape_sits_one_gap_out_centered_on_its_source() {
        let d = Diagram::new(DiagramKind::Flowchart, "x");
        let r = Rect::new(0.0, 0.0, 100.0, 40.0);
        let spot = free_spot(&d, ElementId(9), r, (60.0, 60.0), 1);
        assert_eq!(spot, Rect::new(160.0, -10.0, 60.0, 60.0));
    }
}
