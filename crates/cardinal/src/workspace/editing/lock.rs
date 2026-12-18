use super::*;
use cardinal_i18n::{tr, tr_n};

use cardinal_core::ElementId;
use gpui::Context;

impl Workspace {
    /// Locks the selected elements and clears the selection, as one undo step.
    pub fn lock_selection(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let ids = doc.selection.clone();
        if ids.is_empty() {
            return;
        }
        doc.edit(tr!("workspace.edit.lock"), |d| set_locked(d, &ids, true));
        doc.select(Vec::new());
        self.say(
            crate::workspace::said!(tr_n!("workspace.locked_n", ids.len())),
            Tone::Info,
        );
        self.inspector.invalidate();
        cx.notify();
    }

    /// Unlocks `id`, or every locked element when `None`, and selects what was unlocked.
    pub fn unlock(&mut self, id: Option<ElementId>, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let ids: Vec<ElementId> = match id {
            Some(id) => vec![id],
            None => doc
                .diagram
                .elements
                .iter()
                .filter(|e| e.locked)
                .map(|e| e.id)
                .collect(),
        };
        if ids.is_empty() {
            return;
        }
        doc.edit(tr!("workspace.edit.unlock"), |d| set_locked(d, &ids, false));
        doc.select(ids.clone());
        self.say(
            crate::workspace::said!(tr_n!("workspace.unlocked_n", ids.len())),
            Tone::Info,
        );
        self.inspector.invalidate();
        cx.notify();
    }
}

fn set_locked(diagram: &mut cardinal_core::Diagram, ids: &[ElementId], locked: bool) {
    for id in ids {
        if let Some(element) = diagram.get_mut(*id) {
            element.locked = locked;
        }
    }
}
