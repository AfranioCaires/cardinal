use cardinal_core::layout::drawn_bounds;
use cardinal_core::{edit, Diagram, DiagramKind, ElementId, Point, Rect};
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

/// The shapes that can grow from a port on diagrams of kind `kind`, as indexes into `cardinal_core::shapes::SHAPES`:
/// the shape tools of the kind, without the frames that hold other shapes.
pub(crate) fn choices(kind: DiagramKind) -> Vec<u8> {
    Tool::for_kind(kind)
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

/// Which of the four ports of `rect` (top, right, bottom, left) is nearest to `target`.
pub fn port_side(rect: Rect, target: Point) -> usize {
    let point = rect.center();
    let (dx, dy) = (
        (target.x - point.x) / rect.w.max(1.0),
        (target.y - point.y) / rect.h.max(1.0),
    );
    if dx.abs() > dy.abs() {
        return [3, 1][(dx > 0.0) as usize];
    }
    [0, 2][(dy > 0.0) as usize]
}

/// Where a new shape `size` large goes on `side` of the shape at `rect`: one gap away and centered on it, or further
/// out while that spot is taken.
fn free_spot(
    diagram: &Diagram,
    from: ElementId,
    rect: Rect,
    size: (f32, f32),
    side: usize,
) -> Rect {
    let (ux, uy) = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)][side];
    let point = rect.center();
    let first = (
        ux * ((rect.w + size.0) / 2.0 + GAP),
        uy * ((rect.h + size.1) / 2.0 + GAP),
    );
    let step = (ux * (size.0 + GAP), uy * (size.1 + GAP));
    let taken = |at: Rect| {
        diagram.elements.iter().any(|e| {
            e.id != from
                && e.parent.is_none()
                && e.kind.is_box()
                && !e.container
                && diagram.shown(e)
                && drawn_bounds(e).intersects(&at.inflate(8.0))
        })
    };
    let mut at = Rect::new(
        (point.x - size.0 / 2.0 + first.0).round(),
        (point.y - size.1 / 2.0 + first.1).round(),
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
                if let Some(element) = probe.get_mut(id) {
                    element.bounds = spot;
                    element.layer = src.layer;
                }
                if probe.kind == DiagramKind::Document {
                    edit::add_field(&mut probe, id, true, false);
                }
                id
            }
            None => {
                let spot = free_spot(&probe, from, src.bounds, (src.bounds.w, src.bounds.h), side);
                let Some(id) = edit::blank_copy(&mut probe, from, spot) else {
                    return;
                };
                // A shape drawn in draw.io keeps its look, which lives in the cell's style.
                let style = cardinal_drawio::keys::STYLE;
                if let (Some(text), Some(element)) = (src.extra.get(style), probe.get_mut(id)) {
                    element.extra.insert(style.into(), text.clone());
                }
                id
            }
        };
        let linked = edit::connect(&mut probe, from, id);
        if let Err(msg) = &linked {
            self.say(msg.clone(), Tone::Error);
            return;
        }
        cardinal_layout::keep_arranged(&mut probe);
        let Some(doc) = self.doc_mut() else {
            return;
        };
        probe.adopt(&[id]);
        doc.commit(tr!("canvas.edit.sprout"), probe);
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
            let shape = &cardinal_core::shapes::SHAPES[*i as usize];
            shape.kind == DiagramKind::Flowchart && !shape.glyph.is_container()
        }));
        assert!(choices(DiagramKind::Conceptual).is_empty());
    }

    #[test]
    fn a_new_shape_sits_one_gap_out_centered_on_its_source() {
        let diagram = Diagram::new(DiagramKind::Flowchart, "x");
        let rect = Rect::new(0.0, 0.0, 100.0, 40.0);
        let spot = free_spot(&diagram, ElementId(9), rect, (60.0, 60.0), 1);
        assert_eq!(spot, Rect::new(160.0, -10.0, 60.0, 60.0));
    }
}
