//! Top bar of the review: title, conversion options and the apply and cancel buttons.
use super::*;

impl Workspace {
    pub(super) fn review_header(
        tokens: &Tokens,
        review: &Review,
        tables: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let syncing = review.sync.is_some();
        let ndec = review.conv.decisions.len();
        let changed = review
            .conv
            .decisions
            .iter()
            .filter(|d| d.chosen != d.recommended)
            .count();
        div()
            .h(px(44.0))
            .flex_none()
            .px(px(14.0))
            .flex()
            .items_center()
            .justify_between()
            .bg(tokens.panel)
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if syncing {
                                tr!("review.title_sync")
                            } else {
                                tr!("review.title_review")
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(tr!(
                                "review.summary",
                                decisions = tr_n!("review.decisions", ndec),
                                tables = tables,
                                changed = if changed > 0 {
                                    tr!("review.changed_suffix", n = changed)
                                } else {
                                    String::new()
                                }
                            ))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        ui::button(tokens, "rv-cancel", tr!("review.cancel"), Kind::Quiet)
                            .child(ui::kbd(tokens, "Esc"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.review = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        ui::button(
                            tokens,
                            "rv-apply",
                            if syncing {
                                tr!("review.apply_changes")
                            } else {
                                tr!("review.create_logical")
                            },
                            Kind::Primary,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.apply_review(cx))),
                    ),
            )
    }
}
