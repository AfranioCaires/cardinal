//! Views: named subsets of a model's elements shown alone on the canvas.
//!
//! A view stores only its explicit members; [`expand`] adds what must travel with them (attributes, lines between members and their cardinality labels) every time the view is shown, so later edits to the diagram stay consistent.
use cardinal_i18n::tr;
use std::collections::HashSet;

use cardinal_core::project::View;
use cardinal_core::{Diagram, ElementId, ElementKind};
use gpui::{Context, Window};

use crate::ui;
use crate::workspace::{Tone, Workspace};

/// Closes `members` over attributes attached to a member, lines whose two ends are both in the set, and cardinality labels on those lines.
pub fn expand(diagram: &Diagram, members: &[ElementId]) -> HashSet<ElementId> {
    let mut set: HashSet<ElementId> = members.iter().copied().collect();
    let is_attr = |id: ElementId| {
        diagram
            .get(id)
            .is_some_and(|e| matches!(e.kind, ElementKind::Attribute(_)))
    };
    let ends = |e: &cardinal_core::Element| {
        e.line()
            .and_then(|l| Some((l.a.element?, l.line_end.element?)))
    };
    loop {
        let before = set.len();
        for (from, to) in diagram.elements.iter().filter_map(ends) {
            let (has_a, has_b) = (set.contains(&from), set.contains(&to));
            if has_a && !has_b && is_attr(to) {
                set.insert(to);
            }
            if !has_a && has_b && is_attr(from) {
                set.insert(from);
            }
        }
        if set.len() == before {
            break;
        }
    }
    let lines: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| ends(e).is_some_and(|(a, b)| set.contains(&a) && set.contains(&b)))
        .map(|e| e.id)
        .collect();
    set.extend(lines);
    let cards: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| match &e.kind {
            ElementKind::Cardinality(cardinality) => {
                cardinality.line.is_some_and(|l| set.contains(&l))
            }
            _ => false,
        })
        .map(|e| e.id)
        .collect();
    set.extend(cards);
    set
}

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
        let members: Vec<ElementId> = doc
            .selection
            .iter()
            .copied()
            .filter(|id| doc.diagram.get(*id).is_some_and(|e| !e.kind.is_line()))
            .collect();
        if members.is_empty() {
            self.say(
                crate::workspace::said!(tr!("shell.view_select_first")),
                Tone::Info,
            );
            cx.notify();
            return;
        }
        let names: Vec<String> = members
            .iter()
            .filter_map(|id| doc.diagram.get(*id))
            .filter(|e| !matches!(e.kind, ElementKind::Attribute(_)))
            .map(|e| e.text.replace('\n', " "))
            .filter(|s| !s.trim().is_empty())
            .take(2)
            .collect();
        let name = match names.as_slice() {
            [] => tr!("shell.view_default").to_string(),
            [a] => a.clone(),
            [a, b] => format!("{a}, {b}…"),
            _ => unreachable!("take(2)"),
        };
        let model = doc.active_model.clone();
        let mut new_id = String::new();
        doc.edit_project(|project| {
            let Some(target) = project.model_mut(&model) else {
                return;
            };
            let number = (1..)
                .find(|n| !target.views.iter().any(|v| v.id == format!("v{n}")))
                .unwrap_or(1);
            new_id = format!("v{number}");
            target.views.push(View {
                id: new_id.clone(),
                name: name.clone(),
                members,
                positions: Default::default(),
            });
        });
        doc.view = Some(new_id);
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
