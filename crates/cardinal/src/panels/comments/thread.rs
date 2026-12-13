//! One comment thread card: the root comment, its replies and the reply, resolve and delete buttons.
use super::*;
use crate::theme::tokens::{SPACE_10, SPACE_16, SPACE_2, SPACE_4, SPACE_6, SPACE_8};
use crate::ui;

impl Workspace {
    pub(super) fn thread(
        &self,
        tokens: &Tokens,
        comment: &Comment,
        replies: &[&Comment],
        element: Option<String>,
        show_element: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = comment.id;
        let resolved = comment.resolved;
        let el = comment.element;
        let entry = |comment: &Comment| {
            div()
                .flex()
                .flex_col()
                .gap(px(SPACE_2))
                .child(
                    div()
                        .flex()
                        .gap(px(SPACE_6))
                        .text_size(ui::text_size(ui::TextRole::Label))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(tokens.text)
                                .child(SharedString::from(if comment.author.is_empty() {
                                    tr!("comments.anonymous").to_string()
                                } else {
                                    comment.author.clone()
                                })),
                        )
                        .child(
                            div()
                                .text_color(tokens.text_faint)
                                .child(SharedString::from(when(&comment.created))),
                        ),
                )
                .child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(if resolved {
                            tokens.text_muted
                        } else {
                            tokens.text
                        })
                        .child(SharedString::from(comment.text.clone())),
                )
        };
        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_8))
            .p(px(SPACE_10))
            .rounded(ui::radius(ui::Component::ListRow))
            .border_1()
            .border_color(tokens.hairline)
            .when(!resolved, |d| d.bg(tokens.raised))
            .when_some(element.filter(|_| show_element), |d, name| {
                d.child(
                    ui::plain_button(SharedString::from(format!("comment-el-{id}")))
                        .text_size(ui::text_size(ui::TextRole::Label))
                        .text_color(tokens.accent_text)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(element_id) = el {
                                this.reveal(element_id, cx)
                            }
                            this.show_pin(id, window, cx);
                        }))
                        .child(SharedString::from(name)),
                )
            })
            .child(entry(comment));
        for reply in replies {
            card = card.child(div().pl(px(SPACE_16)).child(entry(reply)));
        }
        card.child(
            div()
                .flex()
                .gap(px(SPACE_4))
                .child(
                    ui::button(
                        tokens,
                        SharedString::from(format!("c-reply-{id}")),
                        tr!("comments.reply"),
                        Kind::Quiet,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.panes.reply_to = Some(id);
                        this.panes
                            .comment_input
                            .update(cx, |s, cx| s.focus(window, cx));
                        cx.notify();
                    })),
                )
                .child(
                    ui::button(
                        tokens,
                        SharedString::from(format!("c-resolve-{id}")),
                        if resolved {
                            tr!("comments.reopen")
                        } else {
                            tr!("comments.resolve")
                        },
                        Kind::Quiet,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_comment(id, cx, |c| c.resolved = !c.resolved)
                    })),
                )
                .child(
                    ui::button(
                        tokens,
                        SharedString::from(format!("c-del-{id}")),
                        tr!("comments.delete"),
                        Kind::Danger,
                    )
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.delete_comment(id, window, cx)),
                    ),
                ),
        )
        .into_any_element()
    }
}
