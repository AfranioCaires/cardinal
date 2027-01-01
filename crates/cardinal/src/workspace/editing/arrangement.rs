//! Automatic layout and alignment commands.
use super::*;
use cardinal_i18n::tr;

use cardinal_core::layout;
use gpui::Context;

impl Workspace {
    /// Arranges the diagram with the engine for its kind, or only the selection when two or more shapes are selected, then fits the view.
    pub fn organize(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let picked = cardinal_editor::selection::top_boxes(&doc.diagram, &doc.selection);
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
        doc.edit(
            tr!("workspace.edit.arrange"),
            cardinal_editor::selection::organize_all,
        );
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

pub(super) use cardinal_editor::selection::organize_part;
