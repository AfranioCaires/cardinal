//! Writes inspector input back into the document.
//!
//! Every handler records its change with `Document::edit_coalesced`, keyed by box, selection and field, so typing a
//! name is one undo step instead of one per keystroke, and switching boxes starts a new step. Handlers act on
//! the single selected element ([`Workspace::target_one`]) and silently ignore a key that does not apply to its kind.

use super::*;
use cardinal_i18n::tr;

use cardinal_core::{edit, ElementId, ElementKind};
use gpui::{Context, Window};

use crate::workspace::{Tone, Workspace};

/// Applies `change` to the attribute data of element `id`; does nothing if `id` is not an attribute.
pub(crate) fn set_attr(
    diagram: &mut cardinal_core::Diagram,
    id: ElementId,
    change: impl FnOnce(&mut cardinal_core::Attribute),
) {
    if let Some(ElementKind::Attribute(attribute)) = diagram.get_mut(id).map(|e| &mut e.kind) {
        change(attribute);
    }
}

/// Applies `change` to the data of a specialization or union element; does nothing for other kinds.
pub(crate) fn set_spec(
    diagram: &mut cardinal_core::Diagram,
    id: ElementId,
    change: impl FnOnce(&mut cardinal_core::Specialization),
) {
    if let Some(ElementKind::Specialization(specialization) | ElementKind::Union(specialization)) =
        diagram.get_mut(id).map(|e| &mut e.kind)
    {
        change(specialization);
    }
}

/// Writes single-line input `k` into element `id`; keys that do not apply to the element's kind are ignored.
fn write_element_input(
    diagram: &mut cardinal_core::Diagram,
    id: ElementId,
    k: Key,
    text: String,
    field: Option<(ElementId, usize)>,
) {
    let relationship = matches!(
        diagram.get(id).map(|e| &e.kind),
        Some(ElementKind::Relationship)
    );
    if k == Key::Name && relationship {
        return edit::rename_relationship(diagram, id, text);
    }
    if matches!(k, Key::OnDelete | Key::OnUpdate) {
        return write_fk_action(diagram, id, k, text);
    }
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    match (k, &mut element.kind) {
        (Key::Name, ElementKind::Attribute(_)) => {
            element.bounds.w = edit::attribute_width(&text);
            element.set_text(text);
        }
        (Key::Name, _) => element.set_text(text),
        (Key::Link, _) => element.link = text.trim().to_string(),
        (
            Key::Area
            | Key::Ip
            | Key::Cidr
            | Key::Tech
            | Key::Number
            | Key::CodeFile
            | Key::CodeLang,
            _,
        ) => {
            let key = match k {
                Key::Area => cardinal_core::extra::AREA,
                Key::Ip => cardinal_core::extra::IP,
                Key::Cidr => cardinal_core::extra::CIDR,
                Key::Number => cardinal_core::extra::NUMBER,
                Key::CodeFile => cardinal_core::extra::CODE_FILE,
                Key::CodeLang => cardinal_core::extra::CODE_LANG,
                _ => cardinal_core::extra::TECH,
            };
            cardinal_core::extra::set_or_remove(&mut element.extra, key, text.trim().to_string());
        }
        (Key::RelName, _) => {
            element
                .extra
                .insert(cardinal_core::extra::RELATIONSHIP.into(), text);
        }
        (Key::DataType, ElementKind::Attribute(a)) => a.data_type = text,
        (Key::SqlDefault, ElementKind::Attribute(a)) => a.sql.default = text,
        (Key::CardMin, ElementKind::Attribute(a)) => a.card_min = text,
        (Key::CardMax, ElementKind::Attribute(a)) => a.card_max = text,
        (Key::Role, ElementKind::Cardinality(c)) => c.role = text,
        (Key::EndA, ElementKind::Line(l)) => l.a.label = text,
        (Key::EndB, ElementKind::Line(l)) => l.line_end.label = text,
        (Key::FieldName | Key::FieldType | Key::FieldComp, ElementKind::Table(t)) => {
            let selected = field
                .filter(|(t, _)| *t == id)
                .and_then(|(_, i)| t.fields.get_mut(i));
            if let Some(field) = selected {
                match k {
                    Key::FieldName => field.name = text,
                    Key::FieldType => field.data_type = text,
                    _ => field.complement = text,
                }
            }
        }
        (Key::FieldName, ElementKind::Legend { items }) => {
            let selected = field
                .filter(|(legend, _)| *legend == id)
                .and_then(|(_, i)| items.get_mut(i));
            if let Some(item) = selected {
                item.text = text;
                item.edited = true;
            }
            edit::arrange_legend(diagram, id);
        }
        _ => {}
    }
}

/// Stores a foreign-key action (`OnDelete` or `OnUpdate`) on every table constraint that owns line `id`. Does nothing unless `id` is a line.
fn write_fk_action(diagram: &mut cardinal_core::Diagram, id: ElementId, key: Key, text: String) {
    if !matches!(diagram.get(id).map(|e| &e.kind), Some(ElementKind::Line(_))) {
        return;
    }
    for el in diagram.elements.iter_mut() {
        let ElementKind::Table(table) = &mut el.kind else {
            continue;
        };
        for constraint in table.constraints.iter_mut().filter(|c| c.line == Some(id)) {
            if key == Key::OnDelete {
                constraint.on_delete = text.clone();
            } else {
                constraint.on_update = text.clone();
            }
        }
    }
}

impl Workspace {
    /// The selected element when exactly one is selected.
    pub(crate) fn target_one(&self) -> Option<ElementId> {
        let doc = self.doc()?;
        (doc.selection.len() == 1).then(|| doc.selection[0])
    }

    /// Stores the new text of single-line box `k` in the model.
    ///
    /// Without a selection `Name` renames the diagram. Renaming a relationship goes through `edit::rename_relationship` so
    /// the names derived from it stay consistent, and renaming an attribute resizes it to fit the text. The foreign-key
    /// actions are stored on the constraint that owns the selected line, not on the line.
    pub fn apply_input(&mut self, k: Key, text: String, cx: &mut Context<Self>) {
        let one = self.target_one();
        let Some(doc) = self.doc_mut() else { return };
        let field = doc.field;
        let key = format!("{k:?}:{one:?}:{field:?}");
        match (k, one) {
            (Key::Name, None) => {
                doc.edit_coalesced(&key, tr!("inspector.edit.rename_diagram"), |diagram| {
                    diagram.name = text
                })
            }
            (Key::Author, _) => {
                doc.edit_coalesced(&key, tr!("inspector.edit.author"), |d| d.author = text)
            }
            (Key::SqlSep, _) => {
                doc.edit_coalesced(&key, tr!("inspector.edit.sql_separator"), |diagram| {
                    cardinal_core::extra::set_statement_separator(&mut diagram.extra, text)
                })
            }
            (Key::SqlPrefix, _) => {
                doc.edit_coalesced(&key, tr!("inspector.edit.sql_prefix"), |diagram| {
                    cardinal_core::extra::set_schema_prefix(&mut diagram.extra, text)
                })
            }
            (_, None) => return,
            (k, Some(id)) => {
                let label = match k {
                    Key::Name => tr!("inspector.edit.rename"),
                    Key::FieldName => tr!("inspector.edit.rename_field"),
                    _ => tr!("inspector.edit.edit_property"),
                };
                doc.edit_coalesced(&key, label, |d| write_element_input(d, id, k, text, field));
            }
        }
        cx.notify();
    }

    /// Escape in a focused inspector box: puts back the text it had when it got focus, in the model too, and hands
    /// focus to the canvas. Returns whether it did, so Escape does its usual work otherwise.
    pub fn revert_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((target, original)) = self.inspector.restore_focused(window, cx) else {
            return false;
        };
        match target {
            Editing::Key(key) => self.apply_input(key, original, cx),
            Editing::Area(area) => self.apply_area(area, original, cx),
            Editing::Rotation => self.apply_rotation(&original, cx),
        }
        self.canvas_focus.focus(window, cx);
        cx.notify();
        true
    }

    /// Stores the new text of multi-line box `area`: notes, data dictionary, the hidden-attribute list, or the
    /// content of a class box, which is then resized to fit.
    ///
    /// For a selected table with a selected field the text belongs to the field. The hidden list is
    /// removed from the element when blank so it does not leave an empty entry in the file.
    pub fn apply_area(&mut self, area: Area, text: String, cx: &mut Context<Self>) {
        let one = self.target_one();
        let Some(doc) = self.doc_mut() else { return };
        let field = doc.field;
        let key = format!("{area:?}:{one:?}:{field:?}");
        doc.edit_coalesced(&key, tr!("inspector.edit.edit_text"), |d| match one {
            None => {
                if area == Area::Notes {
                    d.notes = text
                }
            }
            Some(id) => {
                let Some(element) = d.get_mut(id) else { return };
                if let (ElementKind::Table(table), Some((_, i))) =
                    (&mut element.kind, field.filter(|(t, _)| *t == id))
                {
                    if let Some(field) = table.fields.get_mut(i) {
                        match area {
                            Area::Notes => field.notes = text,
                            Area::Dict => field.dictionary = text,
                            Area::Hidden | Area::Body => {}
                        }
                    }
                    return;
                }
                match area {
                    Area::Notes => element.notes = text,
                    Area::Dict => element.dictionary = text,
                    Area::Body => {
                        element.set_text(text);
                        cardinal_core::uml::fit_class_box(element);
                    }
                    Area::Hidden => {
                        if text.trim().is_empty() {
                            element
                                .extra
                                .remove(cardinal_core::extra::HIDDEN_ATTRIBUTES);
                        } else {
                            element
                                .extra
                                .insert(cardinal_core::extra::HIDDEN_ATTRIBUTES.into(), text);
                        }
                    }
                }
            }
        });
        cx.notify();
    }

    /// Runs `change` on the single selected element as one undoable edit named `label`, and refreshes the inspector.
    pub(crate) fn edit_one(
        &mut self,
        label: &str,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut cardinal_core::Diagram, ElementId),
    ) {
        let Some(id) = self.target_one() else { return };
        if let Some(doc) = self.doc_mut() {
            doc.edit(label, |d| change(d, id));
        }
        self.inspector.invalidate();
        cx.notify();
    }

    /// Creates attributes on the selected element from the quick-entry box and clears it.
    ///
    /// Blank input, or only `*`, cancels and returns focus to the canvas. When nothing was created the status bar explains that an attribute needs an owner.
    pub fn add_attribute_from_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let st = self.inspector.inputs[&Key::NewAttr].clone();
        let text = st.read(cx).value().to_string();
        let Some(owner) = self.target_one() else {
            return;
        };
        if text.trim().trim_start_matches('*').trim().is_empty() {
            st.update(cx, |s, cx| s.set_value("", window, cx));
            self.canvas_focus.focus(window, cx);
            cx.notify();
            return;
        }
        let made = self
            .doc_mut()
            .map(|doc| {
                let mut made = Vec::new();
                doc.edit(tr!("inspector.edit.new_attribute"), |diagram| {
                    made = cardinal_core::edit::add_attribute(diagram, owner, &text)
                });
                made
            })
            .unwrap_or_default();
        if made.is_empty() {
            self.say(
                crate::workspace::said!(tr!("inspector.attr_needs_owner")),
                Tone::Info,
            );
        }
        st.update(cx, |s, cx| s.set_value("", window, cx));
        self.inspector.invalidate();
        cx.notify();
    }
}

impl Workspace {
    /// Runs `change` on the active diagram as one undoable edit named `label`, and refreshes the inspector.
    pub(crate) fn edit_doc(
        &mut self,
        label: &str,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut cardinal_core::Diagram),
    ) {
        if let Some(doc) = self.doc_mut() {
            doc.edit(label, change);
        }
        self.inspector.invalidate();
        cx.notify();
    }

    /// Draws the active diagram hand-drawn at roughness `level`, from 0 to 2, or precisely again with `None`.
    pub(crate) fn set_sketch(&mut self, level: Option<u8>, cx: &mut Context<Self>) {
        let now = self
            .doc()
            .map(|d| cardinal_core::extra::sketch_level(&d.diagram.extra));
        if now == Some(level.map(|l| l.min(2))) {
            return;
        }
        self.edit_doc(tr!("inspector.edit.stroke_style"), cx, |diagram| {
            cardinal_core::extra::set_sketch_level(&mut diagram.extra, level)
        });
    }
}
