//! Views: named subsets of a model's elements shown alone on the canvas.
//!
//! A view stores only its explicit members; [`expand`] adds what must travel with them (attributes, lines between members and their cardinality labels) every time the view is shown, so later edits to the diagram stay consistent.
use cardinal_i18n::tr;
use std::collections::HashSet;

use cardinal_core::project::View;
use cardinal_core::ElementId;
use gpui::{Context, Window};

use crate::ui;
use crate::workspace::{Tone, Workspace};

pub use cardinal_editor::selection::expand;

impl Workspace {
    /// Views of the active model, empty without a document.
    pub(crate) fn views(&self) -> Vec<View> {
        self.doc()
            .and_then(|d| d.project_ref().model(&d.active_model))
            .map(|m| m.views.clone())
            .unwrap_or_default()
    }

    /// Elements visible in the active view, or `None` when the whole model is shown.
    pub fn view_set(&self) -> Option<HashSet<ElementId>> {
        let doc = self.doc()?;
        let id = doc.view.as_ref()?;
        let view = self.views().into_iter().find(|v| &v.id == id)?;
        Some(expand(&doc.diagram, &view.members))
    }

    /// Shows view `id`, or the whole model for `None`, and fits it to the window.
    pub fn set_view(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            doc.view = id;
        }
        self.zoom_fit(cx);
    }

    /// Creates a view from the selected non-line elements and shows it.
    /// Its name comes from the first two element labels. Reports an info message when nothing usable is selected.
    pub fn add_view_from_selection(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let Some(name) = cardinal_editor::selection::add_view(doc) else {
            self.say(
                crate::workspace::said!(tr!("shell.view_select_first")),
                Tone::Info,
            );
            cx.notify();
            return;
        };
        self.zoom_fit(cx);
        self.say(
            crate::workspace::said!(tr!("shell.view_created", name = name)),
            Tone::Ok,
        );
        cx.notify();
    }

    /// Asks for confirmation, then deletes the active view and returns to the whole model.
    pub fn remove_active_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let Some(id) = doc.view.clone() else { return };
        let name = self
            .views()
            .into_iter()
            .find(|v| v.id == id)
            .map_or(id.clone(), |v| v.name);
        let confirm = crate::panels::confirm::Confirm::new(
            tr!("shell.view_remove_title"),
            tr!("shell.view_remove_detail", name = name),
            vec![
                (tr!("shell.remove"), ui::Kind::Danger),
                (tr!("shell.cancel"), ui::Kind::Quiet),
            ],
            1,
            move |this, choice, _, cx| {
                if choice != 0 {
                    return;
                }
                let Some(doc) = this.doc_mut() else { return };
                if doc.view.as_ref() == Some(&id) {
                    doc.view = None;
                }
                let model = doc.active_model.clone();
                doc.edit_project(|project| {
                    if let Some(target) = project.model_mut(&model) {
                        target.views.retain(|v| v.id != id);
                    }
                });
                this.say(
                    crate::workspace::said!(tr!("shell.view_removed")),
                    Tone::Info,
                );
                cx.notify();
            },
        );
        self.ask(confirm, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_keeps_attributes_and_inner_lines() {
        let diagram = cardinal_brmodelo::open(
            include_bytes!("../../../cardinal-brmodelo/fixtures/rich.brM3"),
            "rich",
        )
        .expect("fixture")
        .diagram;
        let cliente = diagram
            .elements
            .iter()
            .find(|e| e.text == "Cliente")
            .expect("Cliente")
            .id;
        let set = expand(&diagram, &[cliente]);
        let names: Vec<&str> = set
            .iter()
            .filter_map(|id| diagram.get(*id))
            .map(|e| e.text.as_str())
            .collect();
        assert!(names.contains(&"Nome"));
        assert!(names.contains(&"Rua"), "nested attribute of Endereço");
        assert!(!names.contains(&"Pedido"));
    }
}
