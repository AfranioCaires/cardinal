//! Problem list of the SQL panel.
//!
//! Shows the errors and warnings that `cardinal_sql` reported while generating the DDL, with a collapsible
//! summary line. The list starts open when there is at least one error. Every row has a Show button for the offending
//! element and, when `fixable`, offers the one-click fixes from [`super::actions`].

use super::*;
use crate::theme::tokens::{SPACE_12, SPACE_4, SPACE_6, SPACE_8};
use crate::ui;
use gpui::AnyElement;

impl Workspace {
    pub(super) fn sql_problems(
        &self,
        tokens: &Tokens,
        ddl: &cardinal_sql::Ddl,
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
                .px(px(SPACE_12))
                .flex()
                .items_center()
                .gap(px(SPACE_8))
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
        let mut problems = div().flex().flex_col().py(px(SPACE_4));
        for (i, problem) in ddl.problems.iter().enumerate().filter(|_| open) {
            let id = problem.element;
            let col = match problem.severity {
                cardinal_sql::Severity::Error => tokens.danger,
                cardinal_sql::Severity::Warning => tokens.warning,
                cardinal_sql::Severity::Info => tokens.text_faint,
            };
            let mut fixes = div().flex().flex_wrap().gap(px(SPACE_4)).pt(px(SPACE_4));
            let small = |label: &'static str, key: String| {
                ui::button(tokens, SharedString::from(key), label, Kind::Quiet)
                    .h(ui::height(ui::Control::Chip))
                    .px(px(SPACE_6))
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
                        fixes =
                            fixes.child(small(ty, format!("fix-{i}-{ty}")).on_click(cx.listener(
                                move |this, _, _, cx| this.fix_field_type(id, &field_name, ty, cx),
                            )));
                    }
                    let text = field;
                    fixes = fixes.child(
                        small(tr!("sql_panel.other"), format!("fix-{i}-other")).on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.show_field(id, &text, window, cx)
                            }),
                        ),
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
            problems = problems.child(
                div()
                    .px(px(SPACE_12))
                    .py(px(SPACE_4))
                    .flex()
                    .gap(px(SPACE_8))
                    .child(
                        div()
                            .pt(px(SPACE_4))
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
                    ),
            );
        }
        if open && count > 0 && !fixable {
            problems = problems.child(
                div()
                    .px(px(SPACE_12))
                    .py(px(SPACE_6))
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .text_color(tokens.text_muted)
                    .child(tr!("sql_panel.logical_only_hint")),
            );
        }

        let panel = (open && count > 0).then(|| {
            div()
                .flex_none()
                .max_h(px(220.0))
                .id("sql-problems")
                .overflow_y_scrollbar()
                .border_b_1()
                .border_color(tokens.hairline)
                .child(problems)
                .into_any_element()
        });
        summary
            .map(IntoElement::into_any_element)
            .into_iter()
            .chain(panel)
            .collect()
    }
}
