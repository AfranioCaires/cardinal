//! Top bar of the review: title, conversion options and the apply and cancel buttons.
use super::*;
use crate::theme::tokens::{inset, space};
use crate::ui;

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
            .px(px(inset::PANEL))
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
                    .gap(px(space::ROWS))
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Title))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if syncing {
                                tr!("review.title_sync")
                            } else {
                                tr!("review.title_review")
                            }),
                    )
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(tr!(
                                "review.summary",
                                decisions = tr_n!("review.decisions", ndec),
                                tables = tr_n!("review.tables", tables),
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
                    .gap(px(space::RELATED))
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
