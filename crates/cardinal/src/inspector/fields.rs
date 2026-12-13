//! The field list of a selected table in the logical model.
//!
//! The list shows a tag (`PK`, `FK` or `UQ`), the name and the type of each field; clicking a row selects it
//! (`Document::field`) and reveals the editor for that field below. Tag precedence is key before unique, so a unique key
//! field shows `PK`.

use super::*;
use crate::theme::tokens::{SPACE_10, SPACE_4, SPACE_6, SPACE_8};
use cardinal_i18n::tr;

use cardinal_core::{edit, ElementId};
use gpui::{
    div, prelude::*, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled,
    Window,
};

use gpui_component::button::{Button, ButtonVariants};
use gpui_component::Selectable as _;

use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

impl Workspace {
    /// Builds the field list and, when `selected` is a valid index, the editor for that field: name, type, constraints, key and unique switches, reorder and delete.
    pub(crate) fn render_fields(
        &self,
        tokens: &Tokens,
        table: ElementId,
        tb: &cardinal_core::Table,
        selected: Option<usize>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let document = self
            .doc()
            .is_some_and(|d| d.diagram.kind == cardinal_core::DiagramKind::Document);
        let mut col = div().flex().flex_col();
        col = col.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(ui::section_label(
                    tokens,
                    &tr!("inspector.fields_n", n = tb.fields.len()),
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(SPACE_4))
                        .when(!document, |d| {
                            d.child(
                                ui::button(
                                    tokens,
                                    "add-key",
                                    tr!("inspector.add_key_btn"),
                                    Kind::Quiet,
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.add_field(table, true, window, cx)
                                    },
                                )),
                            )
                        })
                        .child(
                            ui::button(
                                tokens,
                                "add-field",
                                tr!("inspector.add_field_btn"),
                                Kind::Quiet,
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| this.add_field(table, false, window, cx),
                            )),
                        ),
                ),
        );
        let mut list = div()
            .flex()
            .flex_col()
            .rounded(ui::radius(ui::Component::ListRow))
            .border_1()
            .border_color(tokens.hairline)
            .bg(tokens.raised)
            .overflow_hidden();
        if tb.fields.is_empty() {
            list = list.child(
                div()
                    .p(px(SPACE_10))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(tr!("inspector.no_fields")),
            );
        }
        for (i, field) in tb.fields.iter().enumerate() {
            let sel = selected == Some(i);
            let tag = crate::render::scene::key_tag(field);
            let name = if field.name.is_empty() {
                "—".to_string()
            } else {
                field.name.clone()
            };
            list = list.child(
                Button::new(SharedString::from(format!("field-{i}")))
                    .ghost()
                    .selected(sel)
                    .accessibility_label(SharedString::from(format!("{name}, {}", field.data_type)))
                    .w_full()
                    .h(ui::height(ui::Control::Button))
                    .rounded(px(0.0))
                    .pr(px(SPACE_8))
                    .pl(px(8.0 + field.depth as f32 * 12.0))
                    .gap(px(SPACE_8))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .when(i > 0, |d| d.border_t_1().border_color(tokens.hairline))
                    .when(sel, |d| d.bg(tokens.accent_wash))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(doc) = this.doc_mut() {
                            doc.field = if doc.field == Some((table, i)) {
                                None
                            } else {
                                Some((table, i))
                            };
                        }
                        this.inspector.invalidate();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(34.0))
                            .flex_none()
                            .font_family(MONO_FONT)
                            .text_size(ui::text_size(ui::TextRole::Chip))
                            .text_color(if field.primary_key {
                                tokens.accent_text
                            } else {
                                tokens.text_muted
                            })
                            .child(tag),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_left()
                            .child(SharedString::from(name)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .max_w(px(110.0))
                            .truncate()
                            .font_family(MONO_FONT)
                            .text_size(ui::text_size(ui::TextRole::Chip))
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(field.data_type.clone())),
                    ),
            );
        }
        col = col.child(list);
        if let Some(i) = selected.filter(|i| *i < tb.fields.len()) {
            let field = tb.fields[i].clone();
            let count = tb.fields.len();
            let row = |label: &str, el: AnyElement| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_4))
                    .pb(px(SPACE_10))
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Label))
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(label.to_string())),
                    )
                    .child(el)
            };
            col = col.child(ui::section_label(tokens, tr!("inspector.selected_field")));
            col = col.child(row(
                tr!("inspector.name"),
                self.input(Key::FieldName, tr!("inspector.name"))
                    .into_any_element(),
            ));
            col = col.child(row(
                tr!("inspector.type"),
                self.mono_input(Key::FieldType, tr!("inspector.type"))
                    .into_any_element(),
            ));
            if document {
                col = col.child(self.nested_field_tools(tokens, table, i, &field, cx));
            }
            col = col.when(!document, |col| {
                col.child(row(
                    tr!("inspector.constraints"),
                    self.mono_input(Key::FieldComp, tr!("inspector.constraints"))
                        .into_any_element(),
                ))
            });
            col = col.when(!document, |col| {
                col.child(ui::toggle(
                    tokens,
                    "f-pk",
                    tr!("inspector.primary_key"),
                    field.primary_key,
                    true,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(doc) = this.doc_mut() {
                            doc.edit(tr!("inspector.primary_key"), |diagram| {
                                edit::set_primary_key(diagram, table, i, !field.primary_key)
                            });
                        }
                        cx.notify();
                    }),
                ))
            });
            col = col.when(!document, |col| {
                col.child(ui::toggle(
                    tokens,
                    "f-uq",
                    tr!("inspector.unique"),
                    field.unique,
                    true,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(doc) = this.doc_mut() {
                            doc.edit(tr!("inspector.unique"), |diagram| {
                                edit::set_unique(diagram, table, i, !field.unique)
                            });
                        }
                        cx.notify();
                    }),
                ))
            });
            col = col.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(SPACE_6))
                    .pt(px(SPACE_8))
                    .child(
                        ui::button_if(tokens, "f-up", tr!("inspector.move_up"), Kind::Quiet, i > 0)
                            .when(i > 0, |d| {
                                d.on_click(cx.listener(move |this, _, _, cx| {
                                    this.move_field(table, i, true, cx)
                                }))
                            }),
                    )
                    .child(
                        ui::button_if(
                            tokens,
                            "f-down",
                            tr!("inspector.move_down"),
                            Kind::Quiet,
                            i + 1 < count,
                        )
                        .when(i + 1 < count, |d| {
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                this.move_field(table, i, false, cx)
                            }))
                        }),
                    )
                    .child(div().flex_1())
                    .child(
                        ui::button(tokens, "f-del", tr!("inspector.delete_field"), Kind::Danger)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(doc) = this.doc_mut() {
                                    doc.edit(tr!("inspector.delete_field"), |diagram| {
                                        edit::remove_field(diagram, table, i)
                                    });
                                    doc.field = None;
                                }
                                this.inspector.invalidate();
                                cx.notify();
                            })),
                    ),
            );
            col = col.child(ui::section_label(tokens, tr!("inspector.data_dictionary")));
            col = col.child(self.area(Area::Dict, tr!("inspector.data_dictionary")));
        }
        col.into_any_element()
    }

    /// Appends a field to `table` (a key field when `pk` is true), selects it and focuses its name box.
    pub(crate) fn add_field(
        &mut self,
        table: ElementId,
        pk: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        let mut idx = None;
        doc.edit(
            if pk {
                tr!("inspector.edit.add_key")
            } else {
                tr!("inspector.edit.add_field")
            },
            |d| idx = edit::add_field(d, table, pk, false),
        );
        doc.field = idx.map(|i| (table, i));
        self.inspector.invalidate();
        self.inspector.focus_name_next(window, cx);
        cx.notify();
    }

    /// Moves field `i` of `table` one place up or down and keeps it selected. Does nothing at either end of the list.
    pub(crate) fn move_field(
        &mut self,
        table: ElementId,
        i: usize,
        up: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        let mut moved = doc.diagram.clone();
        let Some(index) = edit::reorder_field(&mut moved, table, i, up) else {
            return;
        };
        doc.edit(tr!("inspector.edit.move_field"), |d| *d = moved);
        doc.field = Some((table, index));
        self.inspector.invalidate();
        cx.notify();
    }
}
