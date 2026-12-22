//! Automatic layout and alignment commands.
use super::*;
use cardinal_i18n::tr;

use cardinal_core::layout;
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
                    .is_some_and(cardinal_core::Element::is_top_box)
            })
            .count();
        if picked >= 2 {
            let sel = doc.selection.clone();
            doc.edit(tr!("workspace.edit.arrange_selection"), |diagram| {
                organize_part(diagram, &sel)
            });
            self.inspector.invalidate();
            self.say(
                crate::workspace::said!(tr!("workspace.arranged_selection")),
                Tone::Ok,
            );
            cx.notify();
            return;
        }
        let opts = cardinal_layout::LayoutOptions::default();
        doc.edit(tr!("workspace.edit.arrange"), |diagram| {
            // Organizing hands the positions back to the layout.
            cardinal_core::extra::set_manual_layout(&mut diagram.extra, false);
            cardinal_layout::arrange(diagram, &opts)
        });
        self.inspector.invalidate();
        self.say(crate::workspace::said!(tr!("workspace.arranged")), Tone::Ok);
        self.zoom_fit(cx);
    }

    /// Aligns or distributes the selected shapes as `how` says; reports how many shapes are needed when too few are selected.
    pub fn arrange(&mut self, how: cardinal_core::layout::guides::Arrange, cx: &mut Context<Self>) {
        use cardinal_core::layout::guides;
        let Some(doc) = self.doc_mut() else { return };
        let shapes: Vec<(cardinal_core::ElementId, cardinal_core::Rect)> = doc
            .diagram
            .elements
            .iter()
            .filter(|e| e.is_top_box() && doc.selection.contains(&e.id))
            .map(|e| (e.id, layout::drawn_bounds(e)))
            .collect();
        if shapes.len() < how.needs() {
            let needed = how.needs();
            self.say(
                crate::workspace::said!(tr!("workspace.select_n_shapes", n = needed)),
                Tone::Info,
            );
            cx.notify();
            return;
        }
        let rects: Vec<_> = shapes.iter().map(|s| s.1).collect();
        let moves = guides::arrange(&rects, how);
        doc.edit(how.label(), |diagram| {
            for ((id, _), (dx, dy)) in shapes.iter().zip(moves) {
                layout::move_elements(diagram, &[*id], dx, dy);
            }
        });
        self.inspector.invalidate();
        cx.notify();
    }

    /// Untangles overlaps among the selected elements, or all of them when nothing is selected.
    pub fn tidy(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let sel = doc.selection.clone();
        doc.edit(tr!("workspace.edit.untangle"), |diagram| {
            cardinal_layout::tidy(diagram, &sel)
        });
        self.inspector.invalidate();
        cx.notify();
    }
}

/// Lays out the elements in the closure of `sel` as a separate diagram and moves the result back to where the group was, then untangles the whole diagram.
pub(super) fn organize_part(
    diagram: &mut cardinal_core::Diagram,
    sel: &[cardinal_core::ElementId],
) {
    let keep = crate::shell::views::expand(diagram, sel);
    let inside = |e: &cardinal_core::Element| {
        keep.contains(&e.id) || e.parent.is_some_and(|p| keep.contains(&p))
    };
    let bounds = |d: &cardinal_core::Diagram| {
        d.elements
            .iter()
            .filter(|e| inside(e) && cardinal_layout::is_node(e))
            .map(layout::drawn_bounds)
            .reduce(|a, b| a.union(&b))
    };
    let Some(before) = bounds(diagram) else {
        return;
    };
    let mut part = diagram.clone();
    part.elements.retain(|e| inside(e));
    cardinal_layout::arrange(&mut part, &cardinal_layout::LayoutOptions::default());
    let Some(after) = bounds(&part) else { return };
    let ids: Vec<cardinal_core::ElementId> = part
        .elements
        .iter()
        .filter(|e| cardinal_layout::is_node(e))
        .map(|e| e.id)
        .collect();
    layout::move_elements(&mut part, &ids, before.x - after.x, before.y - after.y);
    for element in part.elements {
        if let Some(slot) = diagram.get_mut(element.id) {
            *slot = element;
        }
    }
    cardinal_layout::tidy(diagram, &ids);
}
