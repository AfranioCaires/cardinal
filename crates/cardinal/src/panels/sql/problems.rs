//! Problem list of the SQL panel.
//!
//! Shows the errors and warnings that `cardinal_sql` reported while generating the DDL, with a collapsible
//! summary line. The list starts open when there is at least one error. Every row has a Show button for the offending
//! element and, when `fixable`, offers the one-click fixes from [`super::actions`].

use super::*;
use crate::theme::tokens::{inset, space};
use crate::ui;
use gpui::{list, AnyElement};
use gpui_component::scroll::{ScrollableElement as _, Scrollbar};

/// How tall an unmeasured row is assumed to be, so the scrollbar is sized before every row has been seen.
const ROW_HINT_H: f32 = 44.0;

/// Tallest the problem panel grows before it scrolls.
const PANEL_H: f32 = 220.0;

/// Up to this many rows are all built; more fill the panel for certain, so they are listed by what is in view.
const FEW_ROWS: usize = 6;

impl Workspace {
    pub(super) fn sql_problems(
        &self,
        tokens: &Tokens,
        ddl: &std::rc::Rc<cardinal_sql::Ddl>,
        fixable: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let count = ddl.problems.len();
        let errors = ddl
            .problems
            .iter()
            .filter(|p| p.severity == cardinal_sql::Severity::Error)
            .count();
        let open = self.sql_problems_open.unwrap_or(errors > 0);
        let summary = (count > 0).then(|| {
            let col = if errors > 0 {
                tokens.danger
            } else {
                tokens.warning
            };
            let text = match (errors, count) {
                (0, count) => tr_n!("sql_panel.warnings", count),
                (e, count) if e == count => tr!("sql_panel.to_fix", n = count),
                (e, count) => tr!(
                    "sql_panel.to_fix_and_warnings",
                    errors = e,
                    warnings = count - e
                ),
            };
            ui::plain_button("sql-problems-toggle")
                .flex_none()
                .h(ui::height(ui::Control::Button))
                .px(px(inset::BUTTON))
                .flex()
                .items_center()
                .gap(px(space::RELATED))
                .border_b_1()
                .border_color(tokens.hairline)
                .child(div().size(px(7.0)).rounded_full().bg(col))
                .child(
                    div()
                        .flex_1()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(tokens.text)
                        .child(SharedString::from(text)),
                )
                .child(ui::icon_sized(
                    if open {
                        gpui_kit_assets::IconName::ChevronUp
                    } else {
                        gpui_kit_assets::IconName::ChevronDown
                    },
                    tokens.text_muted,
                    ui::Region::Indicator,
                ))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.sql_problems_open = Some(!open);
                    cx.notify();
                }))
        });
        let panel = (open && count > 0).then(|| {
            let rows = count + usize::from(!fixable);
            let shell = div()
                .flex_none()
                .id("sql-problems")
                .border_b_1()
                .border_color(tokens.hairline);
            if rows <= FEW_ROWS {
                let mut all = div().flex().flex_col().py(px(inset::POPOVER));
                for ix in 0..rows {
                    all = all.child(Self::problem_row(tokens, ddl, ix, fixable, cx));
                }
                return shell
                    .max_h(px(PANEL_H))
                    .overflow_y_scrollbar()
                    .child(all)
                    .into_any_element();
            }
            let state = self.panes.sql_problems.clone();
            let old = state.item_count();
            if old == 0 {
                state.reset_with_uniform_height(rows, px(ROW_HINT_H));
            } else if old != rows {
                state.splice(0..old, rows);
            }
            let workspace = cx.entity();
            let tokens = *tokens;
            let ddl = ddl.clone();
            shell
                .relative()
                .h(px(PANEL_H))
                .child(
                    list(state.clone(), move |ix, _, cx| {
                        ui::list_row(workspace.update(cx, |_, cx| {
                            Self::problem_row(&tokens, &ddl, ix, fixable, cx)
                        }))
                    })
                    .size_full()
                    .py(px(inset::POPOVER)),
                )
                .child(Scrollbar::new(&state))
                .into_any_element()
        });
        summary
            .map(IntoElement::into_any_element)
            .into_iter()
            .chain(panel)
            .collect()
    }

    /// Row `ix` of the problem list: one problem with its fixes, then the note that fixes are for logical models.
    fn problem_row(
        tokens: &Tokens,
        ddl: &cardinal_sql::Ddl,
        ix: usize,
        fixable: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(problem) = ddl.problems.get(ix) else {
            return div()
                .px(px(inset::PANEL))
                .py(px(inset::CONTROL))
                .text_size(ui::text_size(ui::TextRole::Label))
                .text_color(tokens.text_muted)
                .child(tr!("sql_panel.logical_only_hint"))
                .into_any_element();
        };
        let i = ix;
        let id = problem.element;
        let col = match problem.severity {
            cardinal_sql::Severity::Error => tokens.danger,
            cardinal_sql::Severity::Warning => tokens.warning,
            cardinal_sql::Severity::Info => tokens.text_faint,
        };
        let mut fixes = div()
            .flex()
            .flex_wrap()
            .gap(px(space::TIGHT))
            .pt(px(space::LABEL));
        let small = |label: &'static str, key: String| {
            ui::button(tokens, SharedString::from(key), label, Kind::Quiet)
                .h(ui::height(ui::Control::Chip))
                .px(px(inset::CONTROL))
                .text_size(ui::text_size(ui::TextRole::Label))
        };
        fixes = fixes.child(
            small(tr!("sql_panel.show"), format!("fix-{i}-show"))
                .on_click(cx.listener(move |this, _, _, cx| this.select_only(id, cx))),
        );
        match problem.fix.clone().filter(|_| fixable) {
            Some(cardinal_sql::Fix::SetType { field }) => {
                for ty in ["INTEGER", "VARCHAR(100)", "DATE", "DECIMAL(10,2)"] {
                    let field_name = field.clone();
                    fixes = fixes.child(small(ty, format!("fix-{i}-{ty}")).on_click(cx.listener(
                        move |this, _, _, cx| this.fix_field_type(id, &field_name, ty, cx),
                    )));
                }
                let text = field;
                fixes = fixes.child(
                    small(tr!("sql_panel.other"), format!("fix-{i}-other")).on_click(cx.listener(
                        move |this, _, window, cx| this.show_field(id, &text, window, cx),
                    )),
                );
            }
            Some(cardinal_sql::Fix::AddPrimaryKey) => {
                fixes = fixes.child(
                    small(tr!("sql_panel.create_id_key"), format!("fix-{i}-pk")).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.edit_doc(tr!("sql_panel.edit_create_pk"), cx, |diagram| {
                                cardinal_core::edit::add_field(diagram, id, true, false);
                            })
                        }),
                    ),
                );
            }
            Some(cardinal_sql::Fix::AddField) => {
                fixes = fixes.child(
                    small(tr!("sql_panel.add_field"), format!("fix-{i}-field")).on_click(
                        cx.listener(move |this, _, window, cx| {
                            let mut at = None;
                            this.edit_doc(tr!("sql_panel.add_field"), cx, |diagram| {
                                at = cardinal_core::edit::add_field(diagram, id, false, false);
                            });
                            if let (Some(doc), Some(i)) = (this.doc_mut(), at) {
                                doc.select(vec![id]);
                                doc.field = Some((id, i));
                            }
                            this.reveal_properties(cx);
                            this.inspector.focus_name_next(window, cx);
                        }),
                    ),
                );
            }
            None => {}
        }
        div()
            .px(px(inset::PANEL))
            .py(px(inset::POPOVER))
            .flex()
            .gap(px(space::RELATED))
            .child(
                div()
                    .pt(px(space::LABEL))
                    .child(div().size(px(6.0)).rounded_full().bg(col)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text)
                    .child(SharedString::from(problem.message.clone()))
                    .child(fixes),
            )
            .into_any_element()
    }
}
