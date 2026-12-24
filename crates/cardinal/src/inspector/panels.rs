//! Layout of the inspector panel.
//!
//! [`Workspace::render_inspector`] chooses a body for the selection: the diagram panel when nothing is
//! selected, the alignment tools for a multi-selection, and the element panel for a single element. The `element`,
//! `attribute`, `relationship` and `diagram` modules each build the sections for one kind of subject.
//! When an attribute or a table field is selected, a back link at the top returns to its owner.

use super::apply::*;
use super::*;
use crate::theme::tokens::{inset, space, FIELD_LABEL_W};
use crate::ui::Face as _;
use cardinal_i18n::tr;
use cardinal_i18n::tr_n;
use gpui_component::scroll::ScrollableElement as _;

use cardinal_core::{Diagram, Element, ElementKind};
use gpui::{
    div, prelude::*, px, AnyElement, Context, Div, FontWeight, IntoElement, ParentElement,
    SharedString, Styled, Window,
};

use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

mod attribute;
/// Event triggers, gateway kinds and task types of BPMN diagrams.
mod bpmn;
/// Technology and zooming in of C4 elements.
mod c4;
/// File, language and numbering of a code block.
mod code;
/// Fill, border and text colors of the selection.
mod colors;
/// Path, bends and jumps of a line.
mod connector;
/// Numbers, notation and exploding of data flow diagrams.
mod dfd;
mod diagram;
mod element;
/// Bold, italic, colors, size and alignment of the element's text.
mod format;
/// The border and corners of images.
mod frame;
/// Groups and containers.
mod holder;
/// Refreshing, anchoring and arranging a legend.
mod legend;
/// Where an element links to.
mod link;
/// Device addresses, zone blocks and cables of network diagrams.
mod network;
/// Replacing the image of image shapes.
mod picture;
mod relationship;
/// The cloud service a system design shape stands for.
mod service;
/// Excalidraw's properties on an Excalidraw board.
mod sketch;
/// The kind of Event Storming sticky notes.
mod storm;
/// The area of org chart people and the direction of the tree.
mod tree;
/// The angle of shapes that turn.
mod turn;
/// The table text and icon picker of wireframe widgets.
mod widget;

/// Counts the diagram's shapes by kind label, in first-seen order, ignoring lines and cardinality labels. Used for the diagram's summary.
pub(crate) fn count_summary(diagram: &Diagram) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for element in &diagram.elements {
        if element.kind.is_connector() {
            continue;
        }
        let text = element.kind.label().to_string();
        match counts.iter_mut().find(|x| x.0 == text) {
            Some(x) => x.1 += 1,
            None => counts.push((text, 1)),
        }
    }
    counts
}

/// A labelled field row (the book's `.ir`): the caption in a fixed column on the left, level with a one-line control
/// and at the top of a taller one, and the control filling the rest.
pub(crate) fn row(tokens: &Tokens, label: &str, el: impl IntoElement) -> AnyElement {
    div()
        .w_full()
        .flex()
        .items_start()
        .gap(px(space::RELATED))
        .pb(px(space::INSIDE))
        .child(
            div()
                .w(px(FIELD_LABEL_W))
                .flex_none()
                .min_h(ui::height(ui::Control::Input))
                .flex()
                .flex_col()
                .justify_center()
                .text_size(ui::text_size(ui::TextRole::Label))
                .font_weight(FontWeight::NORMAL)
                .text_color(tokens.text_muted)
                .child(div().w_full().child(SharedString::from(label.to_string()))),
        )
        .child(div().flex_1().min_w(px(0.0)).child(el))
        .into_any_element()
}

/// A paragraph of secondary text.
pub(super) fn muted(tokens: &Tokens, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(ui::text_size(ui::TextRole::Control))
        .text_color(tokens.text_muted)
        .child(text.into())
}

/// The element's text, or a localized "unnamed" placeholder when it is empty.
pub(super) fn display_name(element: &Element) -> String {
    if element.text.is_empty() {
        tr!("inspector.unnamed").into()
    } else {
        element.text.clone()
    }
}

impl Workspace {
    /// A compact single-line box bound to `key`; `label` is the name a screen reader announces.
    pub(crate) fn input(&self, key: Key, label: impl Into<SharedString>) -> impl IntoElement {
        ui::input(&self.inspector.inputs[&key]).aria_label(label)
    }

    /// Like [`Workspace::input`] in the monospace font, for SQL types and constraints. Boxes that have suggestions
    /// show them under the box while the user types.
    pub(crate) fn mono_input(&self, key: Key, label: impl Into<SharedString>) -> impl IntoElement {
        let input = ui::input(&self.inspector.inputs[&key]).aria_label(label);
        let input = match self.inspector.lists.get(&key) {
            Some(list) => input.list(list),
            None => input,
        };
        div().font_family(MONO_FONT).child(input)
    }

    /// A multi-line box bound to `area`.
    pub(crate) fn area(&self, area: Area, label: impl Into<SharedString>) -> impl IntoElement {
        ui::textarea(&self.inspector.areas[&area], ui::Lines::Short).aria_label(label)
    }

    /// A multi-line box bound to `area` in the monospace font, for content where columns line up, such as class members.
    pub(crate) fn tall_area(
        &self,
        area: Area,
        lines: ui::Lines,
        label: impl Into<SharedString>,
    ) -> impl IntoElement {
        div()
            .font_family(MONO_FONT)
            .child(ui::textarea(&self.inspector.areas[&area], lines).aria_label(label))
    }

    /// Builds the whole inspector: a scrollable column with the title, the optional back link and the body for the current selection.
    pub fn render_inspector(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let diagram = &doc.diagram;
        let sel = &doc.selection;
        let one = (sel.len() == 1).then(|| diagram.get(sel[0])).flatten();
        let title = match one {
            Some(element) => element.kind.label().to_string(),
            None if sel.len() > 1 => tr_n!("inspector.elements_n", sel.len()),
            None => tr!(
                "inspector.diagram_title",
                kind = diagram.kind.label().to_lowercase()
            ),
        };
        let back = one.and_then(|e| {
            let owner = diagram.attribute_owner(e.id)?;
            Some((owner, display_name(diagram.get(owner)?)))
        });
        let field_back = one
            .filter(|e| matches!(e.kind, ElementKind::Table(_)) && doc.field.is_some())
            .map(|e| (e.id, display_name(e)));
        let crumb = back.clone().or(field_back.clone()).map(|(owner, name)| {
            let to_table = field_back.is_some() && back.is_none();
            ui::control(
                "inspector-back",
                ui::ButtonVariant::Ghost,
                ui::ButtonSize::Default,
            )
            .ml(px(-inset::BUTTON))
            .text_color(tokens.text_muted)
            .icon_caption(
                gpui_kit_assets::IconName::ArrowLeft,
                SharedString::from(name),
            )
            .tooltip(tr!("inspector.back_tip"))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(doc) = this.doc_mut() {
                    if to_table {
                        doc.field = None;
                    } else {
                        doc.select(vec![owner]);
                    }
                }
                this.inspector.invalidate();
                cx.notify();
            }))
        });
        let body = div()
            .flex()
            .flex_col()
            .px(px(inset::PANEL))
            .pb(px(space::GROUPS))
            .pt(px(inset::PANEL))
            .children(crumb.map(|crumb| div().flex().child(crumb)))
            .child(
                div()
                    .pt(px(space::LABEL))
                    .pb(px(space::RELATED))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(title)),
            );
        let body = match one {
            Some(element) => body.children(self.panel_element(tokens, doc, element, window, cx)),
            None if sel.len() > 1 => body
                .children(
                    diagram
                        .get(sel[0])
                        .map(|first| {
                            self.section_colors(tokens, &first.style, first.line().is_some(), cx)
                        })
                        .unwrap_or_default(),
                )
                .child(self.arrange_buttons(tokens, sel.len(), cx))
                .child(
                    div()
                        .pt(px(space::ROWS))
                        .flex()
                        .flex_wrap()
                        .gap(px(space::RELATED))
                        .child(
                            ui::button(tokens, "sel-group", tr!("inspector.group"), Kind::Quiet)
                                .on_click(cx.listener(|this, _, _, cx| this.group_selection(cx))),
                        )
                        .child(
                            ui::button(
                                tokens,
                                "sel-organize",
                                tr!("inspector.arrange_these"),
                                Kind::Quiet,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.organize(cx))),
                        )
                        .child(
                            ui::button(
                                tokens,
                                "sel-view",
                                tr!("inspector.create_view"),
                                Kind::Quiet,
                            )
                            .tooltip(tr!("inspector.view_tip"))
                            .on_click(
                                cx.listener(|this, _, _, cx| this.add_view_from_selection(cx)),
                            ),
                        ),
                ),
            None => body.children(self.panel_diagram(tokens, doc, cx)),
        };
        div()
            .id("inspector-scroll")
            .key_context("Inspector")
            .capture_action(
                cx.listener(|this, _: &gpui_component::input::Escape, window, cx| {
                    if this.revert_input(window, cx) {
                        cx.stop_propagation();
                    }
                }),
            )
            .capture_action(cx.listener(
                |this, _: &gpui_component::input::IndentInline, window, cx| {
                    let name = gpui::Focusable::focus_handle(
                        this.inspector.inputs[&Key::Name].read(cx),
                        cx,
                    );
                    if name.is_focused(window) && this.add_mind_topic(false, window, cx) {
                        cx.stop_propagation();
                    }
                },
            ))
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scrollbar()
            .child(body)
            .into_any_element()
    }
}
