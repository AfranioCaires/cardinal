use crate::theme::tokens::space;
use crate::ui;
use cardinal_analysis::{repair, Fix, FIELD_TYPES as TYPES};
use cardinal_core::ElementId;

use super::*;

impl Workspace {
    /// Applies `fix` to `target` as one undoable step; `ty` is the type chosen for a field without one.
    fn apply_fix(&mut self, target: ElementId, fix: Fix, ty: &'static str, cx: &mut Context<Self>) {
        self.edit_doc(fix.label(), cx, |d| repair(d, target, fix, ty));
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
        };
        let row = div().flex().flex_wrap().gap(px(space::RELATED));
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
            small(format!("check-fix-{i}"), fix.label()).on_click(cx.listener(
                move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.apply_fix(target, fix, TYPES[0], cx)
                },
            )),
        )
        .into_any_element()
    }
}
