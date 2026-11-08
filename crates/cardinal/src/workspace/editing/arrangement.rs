//! Automatic layout and alignment commands.
use super::*;
use cardinal_i18n::tr;

use cardinal_core::{layout, DiagramKind, ElementKind};
use gpui::Context;

impl Workspace {
    /// Arranges the diagram with the engine for its kind, or only the selection when two or more shapes are selected, then fits the view.
    pub fn organize(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let picked = doc
            .selection
            .iter()
            .filter(|id| {
                doc.diagram
                    .get(**id)
                    .is_some_and(crate::canvas::guides::is_shape)
            })
            .count();
        if picked >= 2 {
            let sel = doc.selection.clone();
            doc.edit(tr!("workspace.edit.arrange_selection"), |d| {
                organize_part(d, &sel)
            });
            self.inspector.invalidate();
            self.say(tr!("workspace.arranged_selection"), Tone::Ok);
            cx.notify();
            return;
        }
        let opts = cardinal_layout::LayoutOptions::default();
        match doc.diagram.kind {
            DiagramKind::Logical => doc.edit(tr!("workspace.edit.arrange"), |d| {
                cardinal_layout::layout_logical(d, &opts)
            }),
            DiagramKind::Conceptual => doc.edit(tr!("workspace.edit.arrange"), |d| {
                cardinal_layout::layout_conceptual(d, &opts)
            }),
            _ => doc.edit(tr!("workspace.edit.arrange"), |d| {
                cardinal_layout::tidy(d, &[])
            }),
        }
        self.inspector.invalidate();
        self.say(tr!("workspace.arranged"), Tone::Ok);
        self.zoom_fit(cx);
    }

    /// Aligns or distributes the selected shapes as `how` says; reports how many shapes are needed when too few are selected.
    pub fn arrange(&mut self, how: crate::canvas::guides::Arrange, cx: &mut Context<Self>) {
        use crate::canvas::guides;
        let Some(doc) = self.doc_mut() else { return };
        let shapes: Vec<(cardinal_core::ElementId, cardinal_core::Rect)> = doc
            .diagram
            .elements
            .iter()
            .filter(|e| guides::is_shape(e) && doc.selection.contains(&e.id))
            .map(|e| (e.id, layout::drawn_bounds(e)))
            .collect();
        if shapes.len() < how.needs() {
            let n = how.needs();
            self.say(tr!("workspace.select_n_shapes", n = n), Tone::Info);
            cx.notify();
            return;
        }
        let rects: Vec<_> = shapes.iter().map(|s| s.1).collect();
        let moves = guides::arrange(&rects, how);
        doc.edit(how.label(), |d| {
            for ((id, _), (dx, dy)) in shapes.iter().zip(moves) {
                layout::move_elements(d, &[*id], dx, dy);
            }
        });
        self.inspector.invalidate();
        cx.notify();
    }

    /// Untangles overlaps among the selected elements, or all of them when nothing is selected.
    pub fn tidy(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let sel = doc.selection.clone();
        doc.edit(tr!("workspace.edit.untangle"), |d| {
            cardinal_layout::tidy(d, &sel)
        });
        self.inspector.invalidate();
        cx.notify();
    }
}

/// Lays out the elements in the closure of `sel` as a separate diagram and moves the result back to where the group was, then untangles the whole diagram.
pub(super) fn organize_part(d: &mut cardinal_core::Diagram, sel: &[cardinal_core::ElementId]) {
    let keep = crate::shell::views::expand(d, sel);
    let is_shape = |e: &cardinal_core::Element| {
        !matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_))
    };
    let inside = |e: &cardinal_core::Element| {
        keep.contains(&e.id) || e.parent.is_some_and(|p| keep.contains(&p))
    };
    let bounds = |d: &cardinal_core::Diagram| {
        d.elements
            .iter()
            .filter(|e| inside(e) && is_shape(e) && e.parent.is_none())
            .map(layout::drawn_bounds)
            .reduce(|a, b| a.union(&b))
    };
    let Some(before) = bounds(d) else { return };
    let mut part = d.clone();
    part.elements.retain(|e| inside(e));
    let opts = cardinal_layout::LayoutOptions::default();
    match part.kind {
        DiagramKind::Logical => cardinal_layout::layout_logical(&mut part, &opts),
        DiagramKind::Conceptual => cardinal_layout::layout_conceptual(&mut part, &opts),
        _ => cardinal_layout::tidy(&mut part, &[]),
    }
    let Some(after) = bounds(&part) else { return };
    let ids: Vec<cardinal_core::ElementId> = part
        .elements
        .iter()
        .filter(|e| is_shape(e) && e.parent.is_none())
        .map(|e| e.id)
        .collect();
    layout::move_elements(&mut part, &ids, before.x - after.x, before.y - after.y);
    for e in part.elements {
        if let Some(slot) = d.get_mut(e.id) {
            *slot = e;
        }
    }
    cardinal_layout::tidy(d, &ids);
}
