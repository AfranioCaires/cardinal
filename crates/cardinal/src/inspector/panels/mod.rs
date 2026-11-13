//! Layout of the inspector panel.
//!
//! [`Workspace::render_inspector`] chooses a body for the selection: the diagram panel when nothing is
//! selected, the alignment tools for a group, and the element panel for a single element. The `element`,
//! `attribute`, `relationship` and `diagram` modules each build the sections for one kind of subject.
//! When an attribute or a table field is selected, a back link at the top returns to its owner.

use super::apply::*;
use super::*;
use cardinal_i18n::tr;
use cardinal_i18n::tr_n;
use gpui_component::scroll::ScrollableElement as _;

use cardinal_core::{Diagram, Element, ElementId, ElementKind};
use gpui::{
    div, prelude::*, px, AnyElement, Context, Div, FontWeight, IntoElement, ParentElement,
    SharedString, Styled, Window,
};
use gpui_component::input::{Input, Textarea};
use gpui_component::Sizable;

use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

mod attribute;
/// Event triggers, gateway kinds and task types of BPMN diagrams.
mod bpmn;
/// Technology and zooming in of C4 elements.
mod c4;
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
pub(crate) fn count_summary(d: &Diagram) -> Vec<(String, usize)> {
    let mut v: Vec<(String, usize)> = Vec::new();
    for e in &d.elements {
        if matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_)) {
            continue;
        }
        let l = e.kind.label().to_string();
        match v.iter_mut().find(|x| x.0 == l) {
            Some(x) => x.1 += 1,
            None => v.push((l, 1)),
        }
    }
    v
}

/// A labelled form row: small caption above the control.
pub(super) fn row(t: &Tokens, label: &str, el: impl IntoElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .pb(px(10.0))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(t.text_muted)
                .child(SharedString::from(label.to_string())),
        )
        .child(el)
        .into_any_element()
}

/// A paragraph of secondary text.
pub(super) fn muted(t: &Tokens, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.0))
        .text_color(t.text_muted)
        .child(text.into())
}

/// True for the conceptual kinds that can have attributes attached: entities, associative entities, relationships and (composite) attributes.
pub(super) fn owns_attributes(k: &ElementKind) -> bool {
    matches!(
        k,
        ElementKind::Entity
            | ElementKind::AssociativeEntity
            | ElementKind::Relationship
            | ElementKind::Attribute(_)
    )
}

/// The element an attribute hangs from, or `None` for anything that is not an attribute.
///
/// An attribute's owner is its neighbor that is not an attribute, or an attribute that itself has other neighbors (the parent of a composite attribute).
pub(crate) fn attribute_owner(d: &Diagram, id: ElementId) -> Option<ElementId> {
    let e = d.get(id)?;
    if !matches!(e.kind, ElementKind::Attribute(_)) {
        return None;
    }
    d.neighbors(id).into_iter().find(|n| {
        d.get(*n).is_some_and(|x| {
            !matches!(x.kind, ElementKind::Attribute(_)) || d.neighbors(*n).len() > 1
        })
    })
}

/// The element's text, or a localized "unnamed" placeholder when it is empty.
pub(super) fn display_name(e: &Element) -> String {
    if e.text.is_empty() {
        tr!("inspector.unnamed").into()
    } else {
        e.text.clone()
    }
}

impl Workspace {
    /// A compact single-line box bound to `k`.
    pub(crate) fn input(&self, k: Key) -> impl IntoElement {
        Input::new(&self.inspector.inputs[&k]).small()
    }

    /// Like [`Workspace::input`] in the monospace font, for SQL types and constraints.
    pub(crate) fn mono_input(&self, k: Key) -> impl IntoElement {
        div()
            .font_family(MONO_FONT)
            .child(Input::new(&self.inspector.inputs[&k]).small())
    }

    /// A multi-line box bound to `a`, 72 pixels high.
    pub(crate) fn area(&self, a: Area) -> impl IntoElement {
        Textarea::new(&self.inspector.areas[&a]).small().h(px(72.0))
    }

    /// A multi-line box bound to `a` in the monospace font, `height` pixels high, for content where columns line up, such as class members.
    pub(crate) fn tall_area(&self, a: Area, height: f32) -> impl IntoElement {
        div().font_family(MONO_FONT).child(
            Textarea::new(&self.inspector.areas[&a])
                .small()
                .h(px(height)),
        )
    }

    /// Builds the whole inspector: a scrollable column with the title, the optional back link and the body for the current selection.
    pub fn render_inspector(
        &mut self,
        t: &Tokens,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let d = &doc.diagram;
        let sel = &doc.selection;
        let one = (sel.len() == 1).then(|| d.get(sel[0])).flatten();
        let title = match one {
            Some(e) => e.kind.label().to_string(),
            None if sel.len() > 1 => tr_n!("inspector.elements_n", sel.len()),
            None => tr!(
                "inspector.diagram_title",
                kind = d.kind.label().to_lowercase()
            ),
        };
        let back = one.and_then(|e| {
            let owner = attribute_owner(d, e.id)?;
            Some((owner, display_name(d.get(owner)?)))
        });
        let field_back = one
            .filter(|e| matches!(e.kind, ElementKind::Table(_)) && doc.field.is_some())
            .map(|e| (e.id, display_name(e)));
        let hov = t.hover;
        let crumb = back.clone().or(field_back.clone()).map(|(owner, name)| {
            let to_table = field_back.is_some() && back.is_none();
            div()
                .id("inspector-back")
                .h(px(24.0))
                .max_w_full()
                .px(px(6.0))
                .ml(px(-6.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .rounded(px(4.0))
                .cursor_pointer()
                .text_size(px(12.0))
                .text_color(t.accent_text)
                .hover(move |s| s.bg(hov))
                .child(ui::icon(
                    gpui_kit_assets::IconName::ArrowLeft,
                    t.accent_text,
                    13.0,
                ))
                .child(
                    div()
                        .min_w(px(0.0))
                        .truncate()
                        .child(SharedString::from(name)),
                )
                .tooltip(|w, cx| {
                    gpui_component::tooltip::Tooltip::new(tr!("inspector.back_tip")).build(w, cx)
                })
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
            .px(px(14.0))
            .pb(px(16.0))
            .pt(px(10.0))
            .children(crumb)
            .child(
                div()
                    .pt(px(2.0))
                    .pb(px(10.0))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(title)),
            );
        let body = match one {
            Some(e) => body.children(self.panel_element(t, doc, e, cx)),
            None if sel.len() > 1 => body
                .child(muted(t, tr!("inspector.multi_hint")))
                .children(
                    d.get(sel[0])
                        .map(|first| {
                            self.section_colors(t, &first.style, first.line().is_some(), cx)
                        })
                        .unwrap_or_default(),
                )
                .child(self.arrange_buttons(t, sel.len(), cx))
                .child(
                    div()
                        .pt(px(12.0))
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(
                            ui::button(t, "sel-group", tr!("inspector.group"), Kind::Quiet)
                                .on_click(cx.listener(|this, _, _, cx| this.group_selection(cx))),
                        )
                        .child(
                            ui::button(
                                t,
                                "sel-organize",
                                tr!("inspector.arrange_these"),
                                Kind::Quiet,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.organize(cx))),
                        )
                        .child(
                            ui::button(t, "sel-view", tr!("inspector.create_view"), Kind::Quiet)
                                .tooltip(|w, cx| {
                                    gpui_component::tooltip::Tooltip::new(tr!("inspector.view_tip"))
                                        .build(w, cx)
                                })
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.add_view_from_selection(cx)),
                                ),
                        ),
                ),
            None => body.children(self.panel_diagram(t, doc, cx)),
        };
        div()
            .id("inspector-scroll")
            .key_context("Inspector")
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
