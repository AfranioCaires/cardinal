//! The field list of a selected table in the logical model.
//!
//! The list shows a tag (`PK`, `FK` or `UQ`), the name and the type of each field; clicking a row selects it
//! (`Document::field`) and reveals the editor for that field below. Tag precedence is key before unique, so a unique key
//! field shows `PK`.

use super::*;
use cardinal_i18n::tr;

use cardinal_core::{edit, ElementId};
use gpui::{
    div, prelude::*, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled,
    Window,
};

use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

impl Workspace {
    /// Builds the field list and, when `selected` is a valid index, the editor for that field: name, type, constraints, key and unique switches, reorder and delete.
    pub(crate) fn render_fields(
        &self,
        t: &Tokens,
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
                    t,
                    &tr!("inspector.fields_n", n = tb.fields.len()),
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .when(!document, |d| {
                            d.child(
                                ui::button(t, "add-key", tr!("inspector.add_key_btn"), Kind::Quiet)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.add_field(table, true, window, cx)
                                    })),
                            )
                        })
                        .child(
                            ui::button(t, "add-field", tr!("inspector.add_field_btn"), Kind::Quiet)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.add_field(table, false, window, cx)
                                })),
                        ),
                ),
        );
        let mut list = div()
            .flex()
            .flex_col()
            .rounded(px(6.0))
            .border_1()
            .border_color(t.hairline)
            .bg(t.raised)
            .overflow_hidden();
        if tb.fields.is_empty() {
            list = list.child(
                div()
                    .p(px(10.0))
                    .text_size(px(12.0))
                    .text_color(t.text_muted)
                    .child(tr!("inspector.no_fields")),
            );
        }
        for (i, f) in tb.fields.iter().enumerate() {
            let sel = selected == Some(i);
            let hov = t.hover;
            let tag = crate::render::scene::key_tag(f);
            list = list.child(
                div()
                    .id(SharedString::from(format!("field-{i}")))
                    .h(px(28.0))
                    .pr(px(8.0))
                    .pl(px(8.0 + f.depth as f32 * 12.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.5))
                    .cursor_pointer()
                    .when(i > 0, |d| d.border_t_1().border_color(t.hairline))
                    .when(sel, |d| d.bg(t.accent_wash))
                    .when(!sel, |d| d.hover(move |s| s.bg(hov)))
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
                            .text_size(px(10.0))
                            .text_color(if f.primary_key {
                                t.accent_text
                            } else {
                                t.text_muted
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
                            .child(SharedString::from(if f.name.is_empty() {
                                "—".to_string()
                            } else {
                                f.name.clone()
                            })),
                    )
                    .child(
                        div()
                            .flex_none()
                            .max_w(px(110.0))
                            .truncate()
                            .font_family(MONO_FONT)
                            .text_size(px(11.0))
                            .text_color(t.text_muted)
                            .child(SharedString::from(f.data_type.clone())),
                    ),
            );
        }
        col = col.child(list);
        if let Some(i) = selected.filter(|i| *i < tb.fields.len()) {
            let f = tb.fields[i].clone();
            let n = tb.fields.len();
            let row = |label: &str, el: AnyElement| {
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
            };
            col = col.child(ui::section_label(t, tr!("inspector.selected_field")));
            col = col.child(row(
                tr!("inspector.name"),
                self.input(Key::FieldName).into_any_element(),
            ));
            col = col.child(row(
                tr!("inspector.type"),
                self.mono_input(Key::FieldType).into_any_element(),
            ));
            if document {
                col = col.child(self.nested_field_tools(t, table, i, &f, cx));
            }
            col = col.when(!document, |col| {
                col.child(row(
                    tr!("inspector.constraints"),
                    self.mono_input(Key::FieldComp).into_any_element(),
                ))
            });
            col = col.when(!document, |col| {
                col.child(ui::toggle(
                    t,
                    "f-pk",
                    tr!("inspector.primary_key"),
                    f.primary_key,
                    true,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(doc) = this.doc_mut() {
                            doc.edit(tr!("inspector.primary_key"), |d| {
                                edit::set_primary_key(d, table, i, !f.primary_key)
                            });
                        }
                        cx.notify();
                    }),
                ))
            });
            col = col.when(!document, |col| {
                col.child(ui::toggle(
                    t,
                    "f-uq",
                    tr!("inspector.unique"),
                    f.unique,
                    true,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(doc) = this.doc_mut() {
                            doc.edit(tr!("inspector.unique"), |d| {
                                edit::set_unique(d, table, i, !f.unique)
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
                    .gap(px(6.0))
                    .pt(px(8.0))
                    .child(
                        ui::button_if(t, "f-up", tr!("inspector.move_up"), Kind::Quiet, i > 0)
                            .when(i > 0, |d| {
                                d.on_click(cx.listener(move |this, _, _, cx| {
                                    this.move_field(table, i, true, cx)
                                }))
                            }),
                    )
                    .child(
                        ui::button_if(
                            t,
                            "f-down",
                            tr!("inspector.move_down"),
                            Kind::Quiet,
                            i + 1 < n,
                        )
                        .when(i + 1 < n, |d| {
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                this.move_field(table, i, false, cx)
                            }))
                        }),
                    )
                    .child(div().flex_1())
                    .child(
                        ui::button(t, "f-del", tr!("inspector.delete_field"), Kind::Danger)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(doc) = this.doc_mut() {
                                    doc.edit(tr!("inspector.delete_field"), |d| {
                                        edit::remove_field(d, table, i)
                                    });
                                    doc.field = None;
                                }
                                this.inspector.invalidate();
                                cx.notify();
                            })),
                    ),
            );
            col = col.child(ui::section_label(t, tr!("inspector.data_dictionary")));
            col = col.child(self.area(Area::Dict));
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
        if doc.diagram.kind == cardinal_core::DiagramKind::Document {
            let mut moved = None;
            doc.edit(tr!("inspector.edit.move_field"), |d| {
                moved = edit::move_field_block(d, table, i, up)
            });
            if let Some(n) = moved {
                doc.field = Some((table, n));
            }
            self.inspector.invalidate();
            cx.notify();
            return;
        }
        let n = doc
            .diagram
            .get(table)
            .and_then(|e| e.table())
            .map(|t| t.fields.len())
            .unwrap_or(0);
        if (up && i == 0) || (!up && i + 1 >= n) {
            return;
        }
        doc.edit(tr!("inspector.edit.move_field"), |d| {
            edit::move_field(d, table, i, up)
        });
        doc.field = Some((table, if up { i - 1 } else { i + 1 }));
        self.inspector.invalidate();
        cx.notify();
    }
}
