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

/// Applies `f` to the attribute data of element `id`; does nothing if `id` is not an attribute.
pub(crate) fn set_attr(
    d: &mut cardinal_core::Diagram,
    id: ElementId,
    f: impl FnOnce(&mut cardinal_core::Attribute),
) {
    if let Some(ElementKind::Attribute(a)) = d.get_mut(id).map(|e| &mut e.kind) {
        f(a);
    }
}

/// Applies `f` to the data of a specialization or union element; does nothing for other kinds.
pub(crate) fn set_spec(
    d: &mut cardinal_core::Diagram,
    id: ElementId,
    f: impl FnOnce(&mut cardinal_core::Specialization),
) {
    if let Some(ElementKind::Specialization(s) | ElementKind::Union(s)) =
        d.get_mut(id).map(|e| &mut e.kind)
    {
        f(s);
    }
}

/// Writes single-line input `k` into element `id`; keys that do not apply to the element's kind are ignored.
fn write_element_input(
    d: &mut cardinal_core::Diagram,
    id: ElementId,
    k: Key,
    v: String,
    field: Option<(ElementId, usize)>,
) {
    let relationship = matches!(d.get(id).map(|e| &e.kind), Some(ElementKind::Relationship));
    if k == Key::Name && relationship {
        return edit::rename_relationship(d, id, v);
    }
    if matches!(k, Key::OnDelete | Key::OnUpdate) {
        return write_fk_action(d, id, k, v);
    }
    let Some(e) = d.get_mut(id) else { return };
    match (k, &mut e.kind) {
        (Key::Name, ElementKind::Attribute(_)) => {
            e.bounds.w = edit::attribute_width(&v);
            e.set_text(v);
        }
        (Key::Name, _) => e.set_text(v),
        (Key::Link, _) => e.link = v.trim().to_string(),
        (Key::Area, _) if v.trim().is_empty() => {
            e.extra.remove(cardinal_core::extra::AREA);
        }
        (Key::Area, _) => {
            e.extra
                .insert(cardinal_core::extra::AREA.into(), v.trim().to_string());
        }
        (Key::Ip | Key::Cidr | Key::Tech | Key::Number, _) => {
            let key = match k {
                Key::Ip => cardinal_core::extra::IP,
                Key::Cidr => cardinal_core::extra::CIDR,
                Key::Number => cardinal_core::extra::NUMBER,
                _ => cardinal_core::extra::TECH,
            };
            if v.trim().is_empty() {
                e.extra.remove(key);
            } else {
                e.extra.insert(key.into(), v.trim().to_string());
            }
        }
        (Key::RelName, _) => {
            e.extra.insert(cardinal_core::extra::RELATIONSHIP.into(), v);
        }
        (Key::DataType, ElementKind::Attribute(a)) => a.data_type = v,
        (Key::SqlDefault, ElementKind::Attribute(a)) => a.sql.default = v,
        (Key::CardMin, ElementKind::Attribute(a)) => a.card_min = v,
        (Key::CardMax, ElementKind::Attribute(a)) => a.card_max = v,
        (Key::Role, ElementKind::Cardinality(c)) => c.role = v,
        (Key::EndA, ElementKind::Line(l)) => l.a.label = v,
        (Key::EndB, ElementKind::Line(l)) => l.b.label = v,
        (Key::FieldName | Key::FieldType | Key::FieldComp, ElementKind::Table(t)) => {
            let selected = field
                .filter(|(t, _)| *t == id)
                .and_then(|(_, i)| t.fields.get_mut(i));
            if let Some(f) = selected {
                match k {
                    Key::FieldName => f.name = v,
                    Key::FieldType => f.data_type = v,
                    _ => f.complement = v,
                }
            }
        }
        _ => {}
    }
}

/// Stores a foreign-key action (`OnDelete` or `OnUpdate`) on every table constraint that owns line `id`. Does nothing unless `id` is a line.
fn write_fk_action(d: &mut cardinal_core::Diagram, id: ElementId, k: Key, v: String) {
    if !matches!(d.get(id).map(|e| &e.kind), Some(ElementKind::Line(_))) {
        return;
    }
    for el in d.elements.iter_mut() {
        let ElementKind::Table(t) = &mut el.kind else {
            continue;
        };
        for c in t.constraints.iter_mut().filter(|c| c.line == Some(id)) {
            if k == Key::OnDelete {
                c.on_delete = v.clone();
            } else {
                c.on_update = v.clone();
            }
        }
    }
}

impl Workspace {
    /// The selected element when exactly one is selected.
    pub(crate) fn target_one(&self) -> Option<ElementId> {
        let d = self.doc()?;
        (d.selection.len() == 1).then(|| d.selection[0])
    }

    /// Stores the new text of single-line box `k` in the model.
    ///
    /// Without a selection `Name` renames the diagram. Renaming a relationship goes through `edit::rename_relationship` so
    /// the names derived from it stay consistent, and renaming an attribute resizes it to fit the text. The foreign-key
    /// actions are stored on the constraint that owns the selected line, not on the line.
    pub fn apply_input(&mut self, k: Key, v: String, cx: &mut Context<Self>) {
        if k == Key::Hex {
            let slot = self.inspector.color_slot;
            let current = slot
                .zip(self.selection_style())
                .and_then(|(s, (st, _))| s.get(&st));
            if let (Some(slot), Some(c)) = (slot, super::colors::parse_hex(&v)) {
                if current != Some(c) {
                    self.set_color(slot, Some(c), cx);
                }
            }
            return;
        }
        let one = self.target_one();
        let Some(doc) = self.doc_mut() else { return };
        let field = doc.field;
        let key = format!("{k:?}:{one:?}:{field:?}");
        match (k, one) {
            (Key::Name, None) => {
                doc.edit_coalesced(&key, tr!("inspector.edit.rename_diagram"), |d| d.name = v)
            }
            (Key::Author, _) => {
                doc.edit_coalesced(&key, tr!("inspector.edit.author"), |d| d.author = v)
            }
            (Key::SqlSep, _) => {
                doc.edit_coalesced(&key, tr!("inspector.edit.sql_separator"), |d| {
                    if v.is_empty() {
                        d.extra.remove(cardinal_core::extra::STATEMENT_SEPARATOR);
                    } else {
                        d.extra
                            .insert(cardinal_core::extra::STATEMENT_SEPARATOR.into(), v);
                    }
                })
            }
            (Key::SqlPrefix, _) => {
                doc.edit_coalesced(&key, tr!("inspector.edit.sql_prefix"), |d| {
                    if v.is_empty() {
                        d.extra.remove(cardinal_core::extra::SCHEMA_PREFIX);
                    } else {
                        d.extra
                            .insert(cardinal_core::extra::SCHEMA_PREFIX.into(), v);
                    }
                })
            }
            (_, None) => return,
            (k, Some(id)) => {
                let label = match k {
                    Key::Name => tr!("inspector.edit.rename"),
                    Key::FieldName => tr!("inspector.edit.rename_field"),
                    _ => tr!("inspector.edit.edit_property"),
                };
                doc.edit_coalesced(&key, label, |d| write_element_input(d, id, k, v, field));
            }
        }
        cx.notify();
    }

    /// Stores the new text of multi-line box `a`: notes, data dictionary, the hidden-attribute list, or the
    /// content of a class box, which is then resized to fit.
    ///
    /// For a selected table with a selected field the text belongs to the field. The hidden list is
    /// removed from the element when blank so it does not leave an empty entry in the file.
    pub fn apply_area(&mut self, a: Area, v: String, cx: &mut Context<Self>) {
        let one = self.target_one();
        let Some(doc) = self.doc_mut() else { return };
        let field = doc.field;
        let key = format!("{a:?}:{one:?}:{field:?}");
        doc.edit_coalesced(&key, tr!("inspector.edit.edit_text"), |d| match one {
            None => {
                if a == Area::Notes {
                    d.notes = v
                }
            }
            Some(id) => {
                let Some(e) = d.get_mut(id) else { return };
                if let (ElementKind::Table(t), Some((_, i))) =
                    (&mut e.kind, field.filter(|(t, _)| *t == id))
                {
                    if let Some(f) = t.fields.get_mut(i) {
                        match a {
                            Area::Notes => f.notes = v,
                            Area::Dict => f.dictionary = v,
                            Area::Hidden | Area::Body => {}
                        }
                    }
                    return;
                }
                match a {
                    Area::Notes => e.notes = v,
                    Area::Dict => e.dictionary = v,
                    Area::Body => {
                        e.set_text(v);
                        cardinal_core::uml::fit_class_box(e);
                    }
                    Area::Hidden => {
                        if v.trim().is_empty() {
                            e.extra.remove(cardinal_core::extra::HIDDEN_ATTRIBUTES);
                        } else {
                            e.extra
                                .insert(cardinal_core::extra::HIDDEN_ATTRIBUTES.into(), v);
                        }
                    }
                }
            }
        });
        cx.notify();
    }

    /// Runs `f` on the single selected element as one undoable edit named `label`, and refreshes the inspector.
    pub(crate) fn edit_one(
        &mut self,
        label: &str,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut cardinal_core::Diagram, ElementId),
    ) {
        let Some(id) = self.target_one() else { return };
        if let Some(doc) = self.doc_mut() {
            doc.edit(label, |d| f(d, id));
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
                doc.edit(tr!("inspector.edit.new_attribute"), |d| {
                    made = cardinal_core::edit::add_attribute(d, owner, &text)
                });
                made
            })
            .unwrap_or_default();
        if made.is_empty() {
            self.say(tr!("inspector.attr_needs_owner"), Tone::Info);
        }
        st.update(cx, |s, cx| s.set_value("", window, cx));
        self.inspector.invalidate();
        cx.notify();
    }
}

impl Workspace {
    /// Runs `f` on the active diagram as one undoable edit named `label`, and refreshes the inspector.
    pub(crate) fn edit_doc(
        &mut self,
        label: &str,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut cardinal_core::Diagram),
    ) {
        if let Some(doc) = self.doc_mut() {
            doc.edit(label, f);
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
        self.edit_doc(tr!("inspector.edit.stroke_style"), cx, |d| match level {
            Some(l) => {
                d.extra
                    .insert(cardinal_core::extra::SKETCH.into(), l.min(2).to_string());
            }
            None => {
                d.extra.remove(cardinal_core::extra::SKETCH);
            }
        });
    }
}
