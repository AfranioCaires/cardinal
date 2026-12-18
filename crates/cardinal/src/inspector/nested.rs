use crate::theme::tokens::{inset, space};
use cardinal_core::edit::{self, DOCUMENT_TYPES};
use cardinal_core::{ElementId, ElementKind, Field};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, IntoElement, SharedString, Styled};

use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

impl Workspace {
    /// The editor pieces a field of a collection has on top of a table field's: one click per BSON type, and
    /// nesting the field under the one above, back out, or a new field inside it.
    pub(crate) fn nested_field_tools(
        &self,
        tokens: &Tokens,
        table: ElementId,
        i: usize,
        field: &Field,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let types = DOCUMENT_TYPES.into_iter().map(|ty| {
            let on = field.data_type == ty;
            ui::plain_button(SharedString::from(format!("f-type-{ty}")))
                .px(px(inset::CONTROL))
                .py(px(inset::ICON))
                .rounded(ui::radius(ui::Component::Chip))
                .border_1()
                .border_color([tokens.hairline_strong, tokens.accent][on as usize])
                .text_color([tokens.text_muted, tokens.accent_text][on as usize])
                .font_family(MONO_FONT)
                .text_size(ui::text_size(ui::TextRole::Chip))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_doc(tr!("sql_panel.edit_set_type"), cx, |diagram| {
                        if let Some(ElementKind::Table(tb)) =
                            diagram.get_mut(table).map(|e| &mut e.kind)
                        {
                            if let Some(field) = tb.fields.get_mut(i) {
                                field.data_type = ty.into();
                            }
                        }
                    })
                }))
                .child(ty)
        });
        let nests = edit::nests(&field.data_type);
        let small = |id: &'static str, label: &'static str, enabled: bool| {
            ui::button_if(tokens, id, label, Kind::Quiet, enabled)
                .h(ui::height(ui::Control::Button))
                .px(px(inset::CONTROL))
                .text_size(ui::text_size(ui::TextRole::Label))
        };
        let nesting = div()
            .flex()
            .flex_wrap()
            .gap(px(space::TIGHT))
            .pt(px(space::LABEL))
            .child(
                small(
                    "f-outdent",
                    tr!("inspector.nested.outdent"),
                    field.depth > 0,
                )
                .when(field.depth > 0, |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_doc(tr!("inspector.nested.outdent"), cx, |diagram| {
                            edit::indent_field(diagram, table, i, false)
                        })
                    }))
                }),
            )
            .child(
                small("f-indent", tr!("inspector.nested.indent"), i > 0).when(i > 0, |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_doc(tr!("inspector.nested.indent"), cx, |diagram| {
                            edit::indent_field(diagram, table, i, true)
                        })
                    }))
                }),
            )
            .child(
                small("f-child", tr!("inspector.nested.add_inside"), true)
                    .when(!nests, |d| d.opacity(0.7))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let mut made = None;
                        this.edit_doc(tr!("inspector.nested.add_inside"), cx, |diagram| {
                            made = edit::add_nested_field(diagram, table, i)
                        });
                        if let (Some(doc), Some(field)) = (this.doc_mut(), made) {
                            doc.field = Some((table, field));
                        }
                        this.inspector.invalidate();
                        this.inspector.focus_name_next(window, cx);
                    })),
            );
        div()
            .flex()
            .flex_col()
            .pb(px(space::ROWS))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(space::TIGHT))
                    .children(types),
            )
            .child(nesting)
            .into_any_element()
    }
}
