//! Middle column of the review: decisions the user can change and the conversion steps that explain the result.
use super::*;
use gpui::Div;

impl Workspace {
    pub(super) fn review_list(tokens: &Tokens, review: &Review, cx: &mut Context<Self>) -> Div {
        let ndec = review.conv.decisions.len();
        let mut list = div().flex().flex_col();
        if !review.conv.errors.is_empty() {
            let mut errors = div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(12.0))
                .bg(tokens.danger_wash)
                .border_b_1()
                .border_color(tokens.hairline);
            for msg in &review.conv.errors {
                errors = errors.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(tokens.danger)
                        .child(SharedString::from(msg.clone())),
                );
            }
            list = list.child(errors);
        }
        if let Some(st) = &review.sync {
            let ch = &st.plan.changes;
            list = list.child(
                div()
                    .px(px(14.0))
                    .pt(px(14.0))
                    .pb(px(4.0))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(if ch.is_empty() {
                        tr!("review.nothing_changed").to_string()
                    } else {
                        tr!("review.changes_heading", count = ch.len())
                    })),
            );
            list = list.child(
                div()
                    .px(px(14.0))
                    .pb(px(8.0))
                    .text_size(px(11.5))
                    .text_color(tokens.text_muted)
                    .child(tr!("review.keep_edits")),
            );
            for (ci, sync_change) in ch.iter().enumerate() {
                let (mark, color) = match sync_change.kind {
                    ChangeKind::Added => ("+", tokens.success),
                    ChangeKind::Removed => ("−", tokens.danger),
                    ChangeKind::Changed => ("~", tokens.accent_text),
                    ChangeKind::Conflict => ("!", tokens.warning),
                };
                list = list.child(
                    div()
                        .id(SharedString::from(format!("chg-{ci}")))
                        .px(px(14.0))
                        .py(px(4.0))
                        .flex()
                        .gap(px(8.0))
                        .text_size(px(12.0))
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
                        ),
                );
            }
        }
        list = list.child(
            div()
                .px(px(14.0))
                .pt(px(14.0))
                .pb(px(4.0))
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(if ndec == 0 {
                    tr!("review.no_decisions").to_string()
                } else {
                    tr!("review.decisions_heading", count = ndec)
                })),
        );
        if ndec == 0 {
            list = list.child(
                div()
                    .px(px(14.0))
                    .pb(px(10.0))
                    .text_size(px(12.0))
                    .text_color(tokens.text_muted)
                    .child(tr!("review.single_translation")),
            );
        }
        for (i, dec) in review.conv.decisions.iter().enumerate() {
            let focused = review.focus == Some(Focus::Decision(i));
            let mut item = div()
                .id(SharedString::from(format!("dec-{i}")))
                .px(px(14.0))
                .py(px(10.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .border_t_1()
                .border_color(tokens.hairline)
                .when(focused, |d| d.bg(tokens.accent_wash))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    this.hover_focus(Focus::Decision(i), *hovered, cx)
                }))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(16.0))
                                .flex_none()
                                .font_family(MONO_FONT)
                                .text_size(px(11.5))
                                .text_color(tokens.text_muted)
                                .child(SharedString::from(format!("{}", i + 1))),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .min_w(px(0.0))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(SharedString::from(dec.title.clone())),
                                )
                                .when(!dec.detail.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(tokens.text_muted)
                                            .child(SharedString::from(dec.detail.clone())),
                                    )
                                }),
                        ),
                );
            for (oi, opt) in dec.options.iter().enumerate() {
                let chosen = dec.chosen == oi;
                let key = dec.key;
                let hov = tokens.hover;
                item = item.child(
                    div()
                        .id(SharedString::from(format!("dec-{i}-{oi}")))
                        .ml(px(24.0))
                        .min_h(px(26.0))
                        .px(px(6.0))
                        .rounded(px(4.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(12.0))
                        .when(!opt.enabled, |d| d.text_color(tokens.text_faint))
                        .when(opt.enabled, |d| {
                            d.cursor_pointer()
                                .hover(move |s| s.bg(hov))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(review) = &mut this.review {
                                        review.opts.choices.insert(key, oi);
                                        review.rerun();
                                        cx.notify();
                                    }
                                }))
                        })
                        .child(
                            div()
                                .size(px(13.0))
                                .flex_none()
                                .rounded(px(7.0))
                                .border_1()
                                .border_color(if chosen {
                                    tokens.accent
                                } else {
                                    tokens.hairline_strong
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(chosen, |d| {
                                    d.child(div().size(px(7.0)).rounded(px(4.0)).bg(tokens.accent))
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(SharedString::from(opt.label.clone())),
                        )
                        .when(oi == dec.recommended, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .text_size(px(10.5))
                                    .text_color(tokens.accent_text)
                                    .child(tr!("review.recommended")),
                            )
                        }),
                );
            }
            list = list.child(item);
        }
        list = list.child(
            div()
                .px(px(14.0))
                .pt(px(18.0))
                .pb(px(6.0))
                .border_t_1()
                .border_color(tokens.hairline)
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(tr!(
                    "review.rules_applied",
                    count = review.conv.steps.len()
                ))),
        );
        for (i, step) in review.conv.steps.iter().enumerate() {
            let focused = review.focus == Some(Focus::Step(i));
            let linked = match review.focus {
                Some(Focus::Concept(id)) => step.sources.contains(&id),
                Some(Focus::Logic(id)) => step.results.contains(&id),
                _ => false,
            };
            list = list.child(
                div()
                    .id(SharedString::from(format!("step-{i}")))
                    .px(px(14.0))
                    .py(px(5.0))
                    .flex()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .when(focused || linked, |d| d.bg(tokens.accent_wash))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        this.hover_focus(Focus::Step(i), *hovered, cx)
                    }))
                    .child(
                        div()
                            .w(px(16.0))
                            .flex_none()
                            .font_family(MONO_FONT)
                            .text_size(px(11.0))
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
                    ),
            );
        }
        list
    }
}
