//! Modal confirmation dialog.
//!
//! Callers build a [`Confirm`] and hand it to `Workspace::ask`; the chosen button index (or the cancel index for Escape or a backdrop click) is passed to the stored action, which runs once after the dialog closes.
//! Enter picks the last choice, so the primary button is listed last and [`Kind::Danger`] buttons sit on the left.
use gpui::{
    div, prelude::*, px, Context, FontWeight, IntoElement, KeyDownEvent, SharedString, Styled,
    Window,
};

use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

type Action = Box<dyn FnOnce(&mut Workspace, usize, &mut Window, &mut Context<Workspace>)>;

/// A pending confirmation: title, detail text, the buttons and the closure that runs with the answer.
pub struct Confirm {
    title: String,
    detail: String,
    choices: Vec<(&'static str, Kind)>,
    cancel: usize,
    action: Action,
}

impl Confirm {
    /// Builds a confirmation.
    /// `choices` are button labels with their style, `cancel` is the index reported for Escape or a click outside the dialog, and `action` receives the chosen index.
    pub fn new(
        title: impl Into<String>,
        detail: impl Into<String>,
        choices: Vec<(&'static str, Kind)>,
        cancel: usize,
        action: impl FnOnce(&mut Workspace, usize, &mut Window, &mut Context<Workspace>) + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            choices,
            cancel,
            action: Box::new(action),
        }
    }
}

impl Workspace {
    /// Opens `confirm` as the active dialog and moves keyboard focus into it, replacing any dialog already open.
    pub(crate) fn ask(&mut self, confirm: Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm = Some(confirm);
        self.confirm_focus.focus(window, cx);
        cx.notify();
    }

    /// Closes the dialog, returns focus to the canvas and runs its action with `choice`, or with the cancel index when `choice` is `None`.
    pub(crate) fn answer(
        &mut self,
        choice: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(confirm) = self.confirm.take() else {
            return;
        };
        self.canvas_focus.focus(window, cx);
        (confirm.action)(self, choice.unwrap_or(confirm.cancel), window, cx);
        cx.notify();
    }

    /// Renders the dialog over a click-blocking backdrop, or an empty element when none is open.
    pub(crate) fn render_confirm(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(confirm) = self.confirm.as_ref() else {
            return div().into_any_element();
        };
        let main = confirm.choices.len().saturating_sub(1);
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for (i, &(label, kind)) in confirm.choices.iter().enumerate() {
            let stateful = ui::button(
                tokens,
                SharedString::from(format!("confirm-{i}")),
                label,
                kind,
            )
            .h(px(30.0))
            .px(px(14.0))
            .on_click(cx.listener(move |this, _, window, cx| this.answer(Some(i), window, cx)));
            match kind {
                Kind::Danger => left.push(stateful),
                _ => right.push(stateful),
            }
        }
        let dialog = div()
            .id("confirm")
            .track_focus(&self.confirm_focus)
            .w(px(420.0))
            .max_w_full()
            .max_h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .p(px(20.0))
            .bg(tokens.raised)
            .rounded(px(10.0))
            .border_1()
            .border_color(tokens.hairline_strong)
            .shadow(vec![gpui::BoxShadow {
                color: tokens.shadow,
                offset: gpui::point(px(0.0), px(12.0)),
                blur_radius: px(32.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                cx.stop_propagation();
                match ev.keystroke.key.as_str() {
                    "escape" => this.answer(None, window, cx),
                    "enter" => this.answer(Some(main), window, cx),
                    _ => {}
                }
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.text)
                            .child(SharedString::from(confirm.title.clone())),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(confirm.detail.clone())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .children(left)
                    .child(div().flex_1())
                    .children(right),
            );
        div()
            .id("confirm-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(if tokens.dark {
                gpui::hsla(0.0, 0.0, 0.0, 0.45)
            } else {
                gpui::hsla(220.0 / 360.0, 0.2, 0.2, 0.18)
            })
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| this.answer(None, window, cx)))
            .child(dialog)
            .into_any_element()
    }
}
