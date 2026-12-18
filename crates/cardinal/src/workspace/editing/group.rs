use super::*;
use cardinal_i18n::{tr, tr_n};

use cardinal_core::ElementId;
use gpui::Context;

impl Workspace {
    /// Wraps the selection in a new group and selects it, as one undo step.
    pub fn group_selection(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let ids = doc.selection.clone();
        if ids.len() < 2 {
            return;
        }
        let mut made = None;
        doc.edit(tr!("workspace.edit.group"), |d| made = d.group(&ids));
        let Some(element_id) = made else { return };
        doc.select(vec![element_id]);
        let members = doc
            .diagram
            .elements
            .iter()
            .filter(|e| e.owner == Some(element_id))
            .count();
        self.say(
            crate::workspace::said!(tr_n!("workspace.grouped_n", members)),
            Tone::Info,
        );
        self.inspector.invalidate();
        cx.notify();
    }

    /// Dissolves the selected groups and selects their members, as one undo step.
    pub fn ungroup_selection(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let ids = doc.selection.clone();
        if !ids.iter().any(|id| is_group(doc, *id)) {
            return;
        }
        let mut freed = Vec::new();
        doc.edit(tr!("workspace.edit.ungroup"), |d| freed = d.ungroup(&ids));
        let kept = ids.into_iter().filter(|id| doc.diagram.get(*id).is_some());
        let picked: Vec<ElementId> = freed.into_iter().chain(kept).collect();
        doc.select(picked);
        self.inspector.invalidate();
        cx.notify();
    }

    /// Turns the container flag of the selected shapes on or off, as one undo step.
    pub fn set_container(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let ids = doc.selection.clone();
        doc.edit(tr!("workspace.edit.container"), |diagram| {
            for id in &ids {
                let freed: Vec<ElementId> = diagram
                    .elements
                    .iter()
                    .filter(|e| e.owner == Some(*id))
                    .map(|e| e.id)
                    .collect();
                let Some(element) = diagram.get_mut(*id) else {
                    continue;
                };
                if !element.kind.is_box() || element.parent.is_some() {
                    continue;
                }
                element.container = on;
                let inside = element.bounds;
                if !on {
                    for element in diagram
                        .elements
                        .iter_mut()
                        .filter(|e| freed.contains(&e.id))
                    {
                        element.owner = None;
                    }
                    continue;
                }
                // Free shapes already sitting inside join the new container.
                let loose: Vec<ElementId> = diagram
                    .elements
                    .iter()
                    .filter(|e| {
                        e.id != *id && e.owner.is_none() && inside.contains(e.bounds.center())
                    })
                    .map(|e| e.id)
                    .collect();
                diagram.adopt(&loose);
            }
        });
        self.inspector.invalidate();
        cx.notify();
    }
}

/// True when `id` is a group in `doc`.
pub fn is_group(doc: &Document, id: ElementId) -> bool {
    doc.diagram
        .get(id)
        .is_some_and(|e| matches!(e.kind, ElementKind::Group))
}
