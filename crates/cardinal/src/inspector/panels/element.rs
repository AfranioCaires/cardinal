//! The panel for one selected element.
//!
//! [`Workspace::panel_element`] puts the name first and then the sections that apply to the element's kind. Which
//! sections appear mirrors what each kind can hold: only entities and relationships list attributes, only entities hide
//! attributes, and lines and text boxes have no data dictionary.

use super::*;
use cardinal_i18n::tr;

use cardinal_core::{Diagram, Element, ElementKind};
use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, Styled};

use crate::doc::Document;
use crate::theme::Tokens;
use crate::ui::{self};
use crate::workspace::Workspace;

impl Workspace {
    /// Returns the sections of the inspector for element `e`, in display order.
    pub(super) fn panel_element(
        &self,
        t: &Tokens,
        doc: &Document,
        e: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let d = &doc.diagram;
        if matches!(e.kind, ElementKind::Group) {
            return self.panel_group(t, d, e, cx);
        }
        let mut out = self.section_name(t, d, e);
        out.extend(self.section_picture(t, e, cx));
        if e.picture.is_some() {
            out.extend(self.section_frame(t, e, cx));
            if d.kind == cardinal_core::DiagramKind::Excalidraw {
                out.extend(self.section_link(t, doc, e, cx));
            }
            return out;
        }
        out.extend(self.section_service(t, d.kind, e, cx));
        out.extend(self.section_ui_icon(t, e, cx));
        out.extend(self.section_area(t, e));
        out.extend(self.section_status(t, e, cx));
        out.extend(self.section_address(t, d, e));
        out.extend(self.section_c4(t, e, cx));
        out.extend(self.section_dfd(t, e, cx));
        out.extend(self.section_sticky(t, e, cx));
        out.extend(self.section_bpmn(t, e, cx));
        if d.kind == cardinal_core::DiagramKind::Excalidraw {
            out.extend(self.section_sketch(t, e, cx));
            out.extend(self.section_rotation(t, e, cx));
            if let ElementKind::Line(l) = &e.kind {
                out.extend(self.section_line(t, d, e.id, l, cx));
            }
            out.extend(self.section_link(t, doc, e, cx));
            return out;
        }
        out.extend(self.section_format(t, cx));
        out.extend(self.section_rotation(t, e, cx));
        match &e.kind {
            ElementKind::AssociativeEntity => {
                out.push(row(
                    t,
                    tr!("inspector.internal_relationship"),
                    self.input(Key::RelName),
                ));
            }
            ElementKind::Attribute(a) => out.extend(self.section_attribute(t, a, cx)),
            ElementKind::Cardinality(c) => out.extend(self.section_cardinality(t, c, cx)),
            ElementKind::Specialization(s) | ElementKind::Union(s) => {
                let is_spec = matches!(e.kind, ElementKind::Specialization(_));
                out.extend(self.section_specialization(t, d, e.id, s, is_spec, cx));
            }
            ElementKind::Line(l) => out.extend(self.section_line(t, d, e.id, l, cx)),
            ElementKind::Table(tb) => {
                let field = doc.field.filter(|(x, _)| *x == e.id).map(|f| f.1);
                out.push(
                    self.render_fields(t, e.id, tb, field, cx)
                        .into_any_element(),
                );
            }
            _ => {}
        }
        if owns_attributes(&e.kind) {
            out.extend(self.section_attributes(t, d, e, cx));
        }
        if matches!(e.kind, ElementKind::Entity | ElementKind::AssociativeEntity) {
            out.push(ui::section_label(t, tr!("inspector.hidden_attributes")).into_any_element());
            out.push(row(
                t,
                tr!("inspector.hidden_hint"),
                self.area(Area::Hidden),
            ));
        }
        let editing_field = matches!(e.kind, ElementKind::Table(_)) && doc.field.is_some();
        if !matches!(e.kind, ElementKind::Line(_) | ElementKind::Text) && !editing_field {
            out.push(ui::section_label(t, tr!("inspector.data_dictionary")).into_any_element());
            out.push(self.area(Area::Dict).into_any_element());
            out.push(
                div()
                    .pt(px(10.0))
                    .child(row(t, tr!("inspector.notes"), self.area(Area::Notes)))
                    .into_any_element(),
            );
        }
        if !matches!(e.kind, ElementKind::Line(_)) {
            out.extend(self.section_links(t, d, e, cx));
        }
        out.extend(self.section_container(t, d, e, cx));
        out.extend(self.section_link(t, doc, e, cx));
        if !matches!(e.kind, ElementKind::Cardinality(_)) {
            out.extend(self.section_colors(t, &e.style, e.line().is_some(), cx));
        }
        out
    }

    /// The box that names the element: the multi-line content of a class box, the label of a line in a UML
    /// diagram, the text of a text box, or the name of anything else. Other lines and cardinalities have none.
    fn section_name(&self, t: &Tokens, d: &Diagram, e: &Element) -> Vec<AnyElement> {
        match super::widget::widget_of(e) {
            Some(cardinal_core::shapes::Widget::Table) => return self.section_table_text(t),
            Some(cardinal_core::shapes::Widget::Icon) => return Vec::new(),
            _ => {}
        }
        if cardinal_core::uml::is_class_box(e) {
            return vec![
                ui::section_label(t, tr!("inspector.class_content")).into_any_element(),
                self.tall_area(Area::Body, 160.0).into_any_element(),
                muted(t, tr!("inspector.class_hint"))
                    .pt(px(4.0))
                    .into_any_element(),
            ];
        }
        if matches!(e.kind, ElementKind::Line(_)) && d.kind.is_uml() {
            return vec![row(t, tr!("inspector.line_label"), self.input(Key::Name))];
        }
        if matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_)) {
            return Vec::new();
        }
        let label = if matches!(e.kind, ElementKind::Text) {
            tr!("inspector.text")
        } else {
            tr!("inspector.name")
        };
        vec![row(t, label, self.input(Key::Name))]
    }
}
