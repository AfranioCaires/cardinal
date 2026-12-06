//! A short message over the canvas with an optional undo, for something that changed the drawing in one go.
use std::time::Duration;

use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, IntoElement, SharedString, Styled};
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// How long a toast stays.
const SHOWN: Duration = Duration::from_secs(8);

/// The toast that is showing.
pub struct Toast {
    id: u64,
    /// What happened.
    pub text: String,
    /// Whether it offers to undo what happened.
    pub undoable: bool,
}

impl Workspace {
    /// Shows `text` over the canvas for a few seconds, with an undo button when `undoable`.
    pub(crate) fn toast(&mut self, text: String, undoable: bool, cx: &mut Context<Self>) {
        self.toast_count += 1;
        let id = self.toast_count;
        self.toast = Some(Toast { id, text, undoable });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SHOWN).await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    if this.toast.as_ref().is_some_and(|toast| toast.id == id) {
                        this.toast = None;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn render_toast(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let toast = self.toast.as_ref()?;
        let card = div()
            .id("toast")
            .flex()
            .items_center()
            .gap(px(10.0))
            .pl(px(14.0))
            .pr(px(6.0))
            .py(px(6.0))
            .rounded(px(10.0))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline)
            .shadow_md()
            .occlude()
            .text_size(px(12.5))
            .text_color(tokens.text)
            .child(SharedString::from(toast.text.clone()))
            .when(toast.undoable, |card| {
                card.child(
                    ui::button(
                        tokens,
                        "toast-undo",
                        tr!("workspace.toast_undo"),
                        Kind::Quiet,
                    )
                    .debug_selector(|| "toast-undo".into())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast = None;
                        this.undo(false, cx);
                    })),
                )
            })
            .child(
                ui::icon_button(tokens, "toast-close", IconName::Close, false)
                    .tooltip(tr!("workspace.toast_close"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast = None;
                        cx.notify();
                    })),
            );
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(48.0))
                .flex()
                .justify_center()
                .child(card)
                .into_any_element(),
        )
    }
}
