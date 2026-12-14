use crate::theme::tokens::{SPACE_4, SPACE_6};
use crate::ui;
use cardinal_analysis::Fix;
use cardinal_core::{edit, extra, ElementId};

use super::*;

/// Data types offered for a field that has none, the same ones the SQL panel offers.
const TYPES: [&str; 4] = ["INTEGER", "VARCHAR(100)", "DATE", "DECIMAL(10,2)"];

/// What the undo history calls applying `fix`.
fn label(fix: Fix) -> &'static str {
    match fix {
        Fix::AddPrimaryKey => tr!("check.fix_add_pk"),
        Fix::AddField => tr!("check.fix_add_field"),
        Fix::AddIdentifier => tr!("check.fix_add_identifier"),
        Fix::IndexForeignKeys => tr!("check.fix_index_fks"),
        Fix::SetFieldType { .. } => tr!("sql_panel.edit_set_type"),
    }
}

/// Applies `fix` to `target`, the main element of its finding; a field without a type gets `ty`.
pub(super) fn repair(diagram: &mut Diagram, target: ElementId, fix: Fix, ty: &str) {
    match fix {
        Fix::AddPrimaryKey => {
            edit::add_field(diagram, target, true, false);
        }
        Fix::AddField => {
            edit::add_field(diagram, target, false, false);
        }
        Fix::AddIdentifier => {
            edit::add_attribute(diagram, target, "*id");
        }
        Fix::IndexForeignKeys => {
            extra::set_indexes_foreign_keys(&mut diagram.extra, true);
        }
        Fix::SetFieldType { field } => {
            let column = diagram.get_mut(target).and_then(|e| match &mut e.kind {
                ElementKind::Table(table) => table.fields.get_mut(field),
                _ => None,
            });
            if let Some(field) = column {
                field.data_type = ty.into();
            }
        }
    }
}

impl Workspace {
    /// Applies `fix` to `target` as one undoable step; `ty` is the type chosen for a field without one.
    fn apply_fix(&mut self, target: ElementId, fix: Fix, ty: &'static str, cx: &mut Context<Self>) {
        self.edit_doc(label(fix), cx, |d| repair(d, target, fix, ty));
    }

    /// The buttons that repair finding number `i` in one click: a choice of types for a field without one, a single
    /// button otherwise.
    pub(super) fn fix_buttons(
        tokens: &Tokens,
        i: usize,
        target: ElementId,
        fix: Fix,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let small = |key: String, label: &'static str| {
            ui::button(tokens, SharedString::from(key), label, Kind::Quiet)
                .h(ui::height(ui::Control::Chip))
                .px(px(SPACE_6))
                .text_size(ui::text_size(ui::TextRole::Label))
        };
        let row = div().flex().flex_wrap().gap(px(SPACE_4)).pt(px(SPACE_4));
        if matches!(fix, Fix::SetFieldType { .. }) {
            let types = TYPES.into_iter().map(|ty| {
                small(format!("check-fix-{i}-{ty}"), ty).on_click(cx.listener(
                    move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.apply_fix(target, fix, ty, cx)
                    },
                ))
            });
            return row.children(types).into_any_element();
        }
        row.child(
            small(format!("check-fix-{i}"), label(fix)).on_click(cx.listener(
                move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.apply_fix(target, fix, TYPES[0], cx)
                },
            )),
        )
        .into_any_element()
    }
}
