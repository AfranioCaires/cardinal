//! Middle column of the review: decisions the user can change and the conversion steps that explain the result.
use super::*;
use crate::theme::tokens::{inset, space};
use crate::ui;
use gpui::{list, AnyElement};
use gpui_component::scroll::Scrollbar;
use gpui_component::Disableable;

/// A row of the middle column, which builds only the rows in view.
#[derive(Clone, Copy)]
enum ReviewRow {
    Errors,
    SyncHeading,
    SyncNote,
    Change(usize),
    DecisionsHeading,
    SingleTranslation,
    Decision(usize),
    StepsHeading,
    Step(usize),
}

/// How tall an unmeasured row is assumed to be, so the scrollbar is sized before every row has been seen.
const ROW_HINT_H: f32 = 48.0;

impl Workspace {
    /// The middle column of the review, as a list that builds the rows in view.
    pub(super) fn review_list(&self, review: &Review, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        if !review.conv.errors.is_empty() {
            rows.push(ReviewRow::Errors);
        }
        if let Some(sync) = &review.sync {
            rows.push(ReviewRow::SyncHeading);
            rows.push(ReviewRow::SyncNote);
            rows.extend((0..sync.plan.changes.len()).map(ReviewRow::Change));
        }
        rows.push(ReviewRow::DecisionsHeading);
        if review.conv.decisions.is_empty() {
            rows.push(ReviewRow::SingleTranslation);
        }
        rows.extend((0..review.conv.decisions.len()).map(ReviewRow::Decision));
        rows.push(ReviewRow::StepsHeading);
        rows.extend((0..review.conv.steps.len()).map(ReviewRow::Step));
        let state = self.panes.review_list.clone();
        let old = state.item_count();
        if old == 0 {
            state.reset_with_uniform_height(rows.len(), px(ROW_HINT_H));
        } else if old != rows.len() {
            state.splice(0..old, rows.len());
        }
        let rows = Rc::new(rows);
        let workspace = cx.entity();
        let tokens = self.tokens();
        div()
            .size_full()
            .relative()
            .child(
                list(state.clone(), move |ix, _, cx| {
                    let Some(row) = rows.get(ix).copied() else {
                        return div().into_any_element();
                    };
                    ui::list_row(workspace.update(cx, |this, cx| this.review_row(row, &tokens, cx)))
                })
                .size_full(),
            )
            .child(Scrollbar::new(&state))
            .into_any_element()
    }

    fn review_row(
        &mut self,
        row: ReviewRow,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(review) = &self.review else {
            return div().into_any_element();
        };
        match row {
            ReviewRow::Errors => {
                let mut errors = div()
                    .flex()
                    .flex_col()
                    .gap(px(space::LABEL))
                    .p(px(inset::PANEL))
                    .bg(tokens.danger_wash)
                    .border_b_1()
                    .border_color(tokens.hairline);
                for msg in &review.conv.errors {
                    errors = errors.child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .text_color(tokens.danger)
                            .child(SharedString::from(msg.clone())),
                    );
                }
                errors.into_any_element()
            }
            ReviewRow::SyncHeading => {
                let count = review
                    .sync
                    .as_ref()
                    .map_or(0, |sync| sync.plan.changes.len());
                div()
                    .px(px(inset::PANEL))
                    .pt(px(space::ROWS))
                    .pb(px(space::LABEL))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(if count == 0 {
                        tr!("review.nothing_changed").to_string()
                    } else {
                        tr!("review.changes_heading", count = count)
                    }))
                    .into_any_element()
            }
            ReviewRow::SyncNote => div()
                .px(px(inset::PANEL))
                .pb(px(space::RELATED))
                .text_size(ui::text_size(ui::TextRole::Label))
                .text_color(tokens.text_muted)
                .child(tr!("review.keep_edits"))
                .into_any_element(),
            ReviewRow::Change(ci) => {
                let Some(sync_change) = review
                    .sync
                    .as_ref()
                    .and_then(|sync| sync.plan.changes.get(ci))
                else {
                    return div().into_any_element();
                };
                let (mark, color) = match sync_change.kind {
                    ChangeKind::Added => ("+", tokens.success),
                    ChangeKind::Removed => ("−", tokens.danger),
                    ChangeKind::Changed => ("~", tokens.accent_text),
                    ChangeKind::Conflict => ("!", tokens.warning),
                };
                div()
                    .id(SharedString::from(format!("chg-{ci}")))
                    .px(px(inset::PANEL))
                    .py(px(inset::POPOVER))
                    .flex()
                    .gap(px(space::RELATED))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .when(sync_change.kind == ChangeKind::Conflict, |d| {
                        d.bg(tokens.hover)
                    })
                    .child(
                        div()
                            .w(px(16.0))
                            .flex_none()
                            .font_family(MONO_FONT)
                            .text_color(color)
                            .child(mark),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(SharedString::from(sync_change.message.clone())),
                    )
                    .into_any_element()
            }
            ReviewRow::DecisionsHeading => {
                let ndec = review.conv.decisions.len();
                div()
                    .px(px(inset::PANEL))
                    .pt(px(space::ROWS))
                    .pb(px(space::LABEL))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(if ndec == 0 {
                        tr!("review.no_decisions").to_string()
                    } else {
                        tr!("review.decisions_heading", count = ndec)
                    }))
                    .into_any_element()
            }
            ReviewRow::SingleTranslation => div()
                .px(px(inset::PANEL))
                .pb(px(space::ROWS))
                .text_size(ui::text_size(ui::TextRole::Control))
                .text_color(tokens.text_muted)
                .child(tr!("review.single_translation"))
                .into_any_element(),
            ReviewRow::Decision(i) => {
                let Some(dec) = review.conv.decisions.get(i) else {
                    return div().into_any_element();
                };
                let focused = review.focus == Some(Focus::Decision(i));
                let mut item = div()
                    .id(SharedString::from(format!("dec-{i}")))
                    .px(px(inset::PANEL))
                    .py(px(inset::PANEL))
                    .flex()
                    .flex_col()
                    .gap(px(space::RELATED))
                    .border_t_1()
                    .border_color(tokens.hairline)
                    .when(focused, |d| d.bg(tokens.accent_wash))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        this.hover_focus(Focus::Decision(i), *hovered, cx)
                    }))
                    .child(
                        div()
                            .flex()
                            .gap(px(space::RELATED))
                            .child(
                                div()
                                    .w(px(16.0))
                                    .flex_none()
                                    .font_family(MONO_FONT)
                                    .text_size(ui::text_size(ui::TextRole::Label))
                                    .text_color(tokens.text_muted)
                                    .child(SharedString::from(format!("{}", i + 1))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(space::TIGHT))
                                    .min_w(px(0.0))
                                    .child(
                                        div()
                                            .text_size(ui::text_size(ui::TextRole::Control))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(SharedString::from(dec.title.clone())),
                                    )
                                    .when(!dec.detail.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_size(ui::text_size(ui::TextRole::Label))
                                                .text_color(tokens.text_muted)
                                                .child(SharedString::from(dec.detail.clone())),
                                        )
                                    }),
                            ),
                    );
                for (oi, opt) in dec.options.iter().enumerate() {
                    let chosen = dec.chosen == oi;
                    let key = dec.key;
                    item = item.child(
                        ui::plain_button(SharedString::from(format!("dec-{i}-{oi}")))
                            .disabled(!opt.enabled)
                            .ml(px(space::SECTIONS))
                            .min_h(ui::height(ui::Control::Button))
                            .px(px(inset::CONTROL))
                            .py(px(inset::ICON))
                            .rounded(ui::radius(ui::Component::Chip))
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .when(!opt.enabled, |d| d.text_color(tokens.text_faint))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(review) = &mut this.review {
                                    review.opts.choices.insert(key, oi);
                                    review.rerun();
                                    cx.notify();
                                }
                            }))
                            // The button centres its content, so the mark and the label share one row of their own,
                            // where the mark sits on the label's first line however many lines it wraps to.
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_start()
                                    .gap(px(space::RELATED))
                                    .child(
                                        div()
                                            .h(ui::line_height(ui::TextRole::Control))
                                            .flex()
                                            .items_center()
                                            .child(ui::radio_mark(tokens, chosen)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_x(px(space::LABEL))
                                            .whitespace_normal()
                                            .text_left()
                                            .child(
                                                div()
                                                    .min_w(px(0.0))
                                                    .child(SharedString::from(opt.label.clone())),
                                            )
                                            .when(oi == dec.recommended, |d| {
                                                d.child(
                                                    div()
                                                        .flex_none()
                                                        .text_size(ui::text_size(
                                                            ui::TextRole::Chip,
                                                        ))
                                                        .text_color(tokens.text_muted)
                                                        .child(tr!("review.recommended")),
                                                )
                                            }),
                                    ),
                            ),
                    );
                }
                item.into_any_element()
            }
            ReviewRow::StepsHeading => div()
                .px(px(inset::PANEL))
                .pt(px(space::GROUPS))
                .pb(px(space::RELATED))
                .border_t_1()
                .border_color(tokens.hairline)
                .text_size(ui::text_size(ui::TextRole::Control))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(tr!(
                    "review.rules_applied",
                    count = review.conv.steps.len()
                )))
                .into_any_element(),
            ReviewRow::Step(i) => {
                let Some(step) = review.conv.steps.get(i) else {
                    return div().into_any_element();
                };
                let focused = review.focus == Some(Focus::Step(i));
                let linked = match review.focus {
                    Some(Focus::Concept(id)) => step.sources.contains(&id),
                    Some(Focus::Logic(id)) => step.results.contains(&id),
                    _ => false,
                };
                div()
                    .id(SharedString::from(format!("step-{i}")))
                    .px(px(inset::PANEL))
                    .py(px(inset::POPOVER))
                    .flex()
                    .gap(px(space::RELATED))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .when(focused || linked, |d| d.bg(tokens.accent_wash))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        this.hover_focus(Focus::Step(i), *hovered, cx)
                    }))
                    .child(
                        div()
                            .w(px(16.0))
                            .flex_none()
                            .font_family(MONO_FONT)
                            .text_size(ui::text_size(ui::TextRole::Chip))
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(format!("{}", i + 1))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_color(if step.decision.is_some() {
                                tokens.text
                            } else {
                                tokens.text_muted
                            })
                            .child(SharedString::from(step.rule.clone())),
                    )
                    .into_any_element()
            }
        }
    }
}
