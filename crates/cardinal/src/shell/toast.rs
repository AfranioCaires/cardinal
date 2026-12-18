//! A short message over the canvas with an optional undo, for something that changed the drawing in one go.
use crate::theme::tokens::{inset, space};
use std::time::Duration;

use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, IntoElement, SharedString, Styled, Window};
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui::motion::{self, Presence};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// How long a toast stays.
const SHOWN: Duration = Duration::from_secs(8);

/// The toast that is showing, or leaving.
pub struct Toast {
    id: u64,
    /// What happened.
    pub text: String,
    /// Whether it offers to undo what happened.
    pub undoable: bool,
    /// Its arrival through the bottom edge and its departure through the same edge.
    presence: Presence,
}

impl Toast {
    /// Whether the toast is on its way out.
    pub fn closing(&self) -> bool {
        self.presence.closing()
    }
}

impl Workspace {
    /// Shows `text` over the canvas for a few seconds, with an undo button when `undoable`.
    pub(crate) fn toast(&mut self, text: String, undoable: bool, cx: &mut Context<Self>) {
        self.toast_count += 1;
        let id = self.toast_count;
        self.toast = Some(Toast {
            id,
            text,
            undoable,
            presence: Presence::new(motion::now(cx)),
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SHOWN).await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    if this.toast.as_ref().is_some_and(|toast| toast.id == id) {
                        this.dismiss_toast(cx);
                    }
                });
            }
        })
        .detach();
        cx.notify();
    }

    /// Sends the toast out through the edge it came in by and drops it once it is gone. Returns whether it was
    /// showing, so a second click on a leaving toast does nothing.
    pub(crate) fn dismiss_toast(&mut self, cx: &mut Context<Self>) -> bool {
        let motion = motion::tokens(cx);
        let now = motion::now(cx);
        let Some(toast) = self.toast.as_mut().filter(|toast| !toast.closing()) else {
            return false;
        };
        toast.presence.close(now, motion.normal, &motion);
        let id = toast.id;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(motion.fast).await;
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
        true
    }

    pub(crate) fn render_toast(
        &self,
        tokens: &Tokens,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let toast = self.toast.as_ref()?;
        let motion = motion::tokens(cx);
        let frame = toast
            .presence
            .sample(motion::now(cx), motion.normal, &motion);
        frame.request(window);
        let card = div()
            .id("toast")
            .relative()
            .top(px(frame.offset))
            .opacity(frame.shown)
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .pl(px(inset::PANEL))
            .pr(px(inset::CONTROL))
            .py(px(inset::CONTROL))
            .rounded(ui::radius(ui::Component::Control))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline)
            .shadow(motion::fade_shadows(
                ui::shadow(tokens, ui::Elevation::Floating),
                frame.shown,
            ))
            .occlude()
            .text_size(ui::text_size(ui::TextRole::Control))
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
                        if this.dismiss_toast(cx) {
                            this.undo(false, cx);
                        }
                    })),
                )
            })
            .child(
                ui::icon_button(tokens, "toast-close", IconName::Close, false)
                    .tooltip(tr!("workspace.toast_close"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dismiss_toast(cx);
                    })),
            );
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(space::REGION))
                .flex()
                .justify_center()
                .child(card)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::SHOWN;
    use crate::shell::modal::tests::{settle, window};
    use crate::ui::motion;

    #[gpui::test]
    fn a_dismissed_toast_stays_while_it_leaves_and_is_then_dropped(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        workspace.update(cx, |this, cx| this.toast("Pasted".into(), true, cx));
        settle(cx);
        let started = workspace.update(cx, |this, cx| this.dismiss_toast(cx));
        assert!(started);
        let again = workspace.update(cx, |this, cx| this.dismiss_toast(cx));
        assert!(!again, "a leaving toast is not dismissed twice");
        settle(cx);
        workspace.read_with(cx, |this, _| {
            assert!(this.toast.as_ref().is_some_and(|toast| toast.closing()));
        });
        let fast = cx.update(|_, cx| motion::tokens(cx).fast);
        cx.executor().advance_clock(fast);
        settle(cx);
        workspace.read_with(cx, |this, _| assert!(this.toast.is_none()));
    }

    #[gpui::test]
    fn a_toast_leaves_by_itself_and_a_newer_one_is_not_cut_short(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        workspace.update(cx, |this, cx| this.toast("First".into(), false, cx));
        settle(cx);
        cx.executor().advance_clock(SHOWN);
        settle(cx);
        workspace.read_with(cx, |this, _| {
            assert!(this.toast.as_ref().is_some_and(|toast| toast.closing()));
        });
        workspace.update(cx, |this, cx| this.toast("Second".into(), false, cx));
        let fast = cx.update(|_, cx| motion::tokens(cx).fast);
        cx.executor().advance_clock(fast);
        settle(cx);
        workspace.read_with(cx, |this, _| {
            let toast = this.toast.as_ref().expect("the newer toast stays");
            assert_eq!(toast.text, "Second");
            assert!(!toast.closing());
        });
    }
}
