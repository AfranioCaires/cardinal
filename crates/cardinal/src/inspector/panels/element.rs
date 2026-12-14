//! The panel for one selected element.
//!
//! [`Workspace::panel_element`] puts the name first and then the sections that apply to the element's kind. Which
//! sections appear mirrors what each kind can hold: only entities and relationships list attributes, only entities hide
//! attributes, and lines and text boxes have no data dictionary.

use super::*;
use crate::theme::tokens::SPACE_10;
use cardinal_i18n::tr;

use cardinal_core::{Diagram, Element, ElementKind};
use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, Styled};

use crate::doc::Document;
use crate::theme::Tokens;
use crate::ui::{self};
use crate::workspace::Workspace;

impl Workspace {
    /// Returns the sections of the inspector for element `element`, in display order.
    pub(super) fn panel_element(
        &self,
        tokens: &Tokens,
        doc: &Document,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let diagram = &doc.diagram;
        if matches!(element.kind, ElementKind::Group) {
            return self.panel_group(tokens, diagram, element, cx);
        }
        let mut out = self.section_name(tokens, diagram, element);
        out.extend(self.section_picture(tokens, element, cx));
        if element.picture.is_some() {
            out.extend(self.section_frame(tokens, element, cx));
            if diagram.kind.spec().whiteboard {
                out.extend(self.section_link(tokens, doc, element, cx));
            }
            return out;
        }
        out.extend(self.section_service(tokens, diagram.kind, element, cx));
        out.extend(self.section_ui_icon(tokens, element, cx));
        out.extend(self.section_area(tokens, element));
        out.extend(self.section_status(tokens, element, cx));
        out.extend(self.section_address(tokens, diagram, element));
        out.extend(self.section_c4(tokens, element, cx));
        out.extend(self.section_code(tokens, element, cx));
        out.extend(self.section_legend(tokens, element, cx));
        out.extend(self.section_dfd(tokens, element, cx));
        out.extend(self.section_sticky(tokens, element, cx));
        out.extend(self.section_bpmn(tokens, element, cx));
        if diagram.kind.spec().whiteboard {
            out.extend(self.section_sketch(tokens, element, cx));
            out.extend(self.section_rotation(tokens, element, cx));
            if let ElementKind::Line(line) = &element.kind {
                out.extend(self.section_line(tokens, diagram, element.id, line, cx));
            }
            out.extend(self.section_link(tokens, doc, element, cx));
            return out;
        }
        out.extend(self.section_format(tokens, cx));
        out.extend(self.section_rotation(tokens, element, cx));
        match &element.kind {
            ElementKind::AssociativeEntity => {
                out.push(row(
                    tokens,
                    tr!("inspector.internal_relationship"),
                    self.input(Key::RelName, tr!("inspector.internal_relationship")),
                ));
            }
            ElementKind::Attribute(attribute) => {
                out.extend(self.section_attribute(tokens, attribute, cx))
            }
            ElementKind::Cardinality(cardinality) => {
                out.extend(self.section_cardinality(tokens, cardinality, cx))
            }
            ElementKind::Specialization(specialization) | ElementKind::Union(specialization) => {
                let is_spec = matches!(element.kind, ElementKind::Specialization(_));
                out.extend(self.section_specialization(
                    tokens,
                    diagram,
                    element.id,
                    specialization,
                    is_spec,
                    cx,
                ));
            }
            ElementKind::Line(line) => {
                out.extend(self.section_line(tokens, diagram, element.id, line, cx))
            }
            ElementKind::Table(tb) => {
                let field = doc.field.filter(|(x, _)| *x == element.id).map(|f| f.1);
                out.push(
                    self.render_fields(tokens, element.id, tb, field, cx)
                        .into_any_element(),
                );
            }
            _ => {}
        }
        if element.kind.takes_attributes() {
            out.extend(self.section_attributes(tokens, diagram, element, cx));
        }
        if element.kind.is_entity() {
            out.push(
                ui::section_label(tokens, tr!("inspector.hidden_attributes")).into_any_element(),
            );
            out.push(row(
                tokens,
                tr!("inspector.hidden_hint"),
                self.area(Area::Hidden, tr!("inspector.hidden_hint")),
            ));
        }
        let editing_field = matches!(element.kind, ElementKind::Table(_)) && doc.field.is_some();
        if !element.kind.is_line() && element.kind != ElementKind::Text && !editing_field {
            out.push(
                ui::section_label(tokens, tr!("inspector.data_dictionary")).into_any_element(),
            );
            out.push(
                self.area(Area::Dict, tr!("inspector.data_dictionary"))
                    .into_any_element(),
            );
            out.push(
                div()
                    .pt(px(SPACE_10))
                    .child(row(
                        tokens,
                        tr!("inspector.notes"),
                        self.area(Area::Notes, tr!("inspector.notes")),
                    ))
                    .into_any_element(),
            );
        }
        if !element.kind.is_line() {
            out.extend(self.section_links(tokens, diagram, element, cx));
        }
        out.extend(self.section_container(tokens, diagram, element, cx));
        out.extend(self.section_link(tokens, doc, element, cx));
        if !matches!(element.kind, ElementKind::Cardinality(_)) {
            out.extend(self.section_colors(tokens, &element.style, element.line().is_some(), cx));
        }
        out
    }

    /// The box that names the element: the multi-line content of a class box, the label of a line in a UML
    /// diagram, the text of a text box, or the name of anything else. Other lines and cardinalities have none.
    fn section_name(
        &self,
        tokens: &Tokens,
        diagram: &Diagram,
        element: &Element,
    ) -> Vec<AnyElement> {
        match super::widget::widget_of(element) {
            Some(cardinal_core::shapes::Widget::Table) => return self.section_table_text(tokens),
            Some(cardinal_core::shapes::Widget::Icon) => return Vec::new(),
            _ => {}
        }
        if cardinal_core::uml::is_class_box(element) {
            return vec![
                ui::section_label(tokens, tr!("inspector.class_content")).into_any_element(),
                self.tall_area(Area::Body, ui::Lines::Tall, tr!("inspector.class_content"))
                    .into_any_element(),
            ];
        }
        if element.kind.is_line() && diagram.kind.is_uml() {
            return vec![row(
                tokens,
                tr!("inspector.line_label"),
                self.input(Key::Name, tr!("inspector.line_label")),
            )];
        }
        if element.kind.is_connector() {
            return Vec::new();
        }
        let label = if matches!(element.kind, ElementKind::Text) {
            tr!("inspector.text")
        } else {
            tr!("inspector.name")
        };
        vec![row(tokens, label, self.input(Key::Name, label))]
    }
}
