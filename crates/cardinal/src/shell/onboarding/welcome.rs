use std::time::Duration;

use cardinal_i18n::tr;
use gpui::{
    div, ease_in_out, prelude::*, px, Animation, AnimationExt, AnyElement, Context, FontWeight,
    IntoElement, Styled,
};

use super::preview;
use crate::io::Background;
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// Size of the mark on the greeting.
const MARK: f32 = 88.0;
/// Size of the mark when the window is too short for the full greeting.
const MARK_SHORT: f32 = 44.0;
/// How long the mark takes to draw itself; the words fade in over its second half.
const DRAW: Duration = Duration::from_millis(1200);

impl Workspace {
    /// The greeting: the dotted sheet, the mark drawing itself stroke by stroke, the name, one line on what Cardinal
    /// is, the button that starts the setup and how long it takes.
    pub(super) fn onboarding_welcome(
        &self,
        tokens: &Tokens,
        short: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (ink, accent) = (tokens.text, tokens.accent);
        let reduce_motion = self.settings.accessibility.reduces_motion();
        let mark_size = if short { MARK_SHORT } else { MARK };
        let mark = div().size(px(mark_size)).with_animation(
            "onboarding-mark",
            Animation::new(DRAW).with_easing(ease_in_out),
            move |d, p| {
                d.child(preview::mark(
                    mark_size,
                    ink,
                    accent,
                    if reduce_motion { 1.0 } else { p },
                ))
            },
        );
        let start = ui::button_with(tokens, "onboarding-start", Kind::Primary, |d| {
            d.gap(px(8.0))
                .child(tr!("onboarding.welcome.start"))
                .child(div().text_size(px(11.0)).opacity(0.7).child("↵"))
        })
        .h(px(34.0))
        .px(px(18.0))
        .on_click(cx.listener(|this, _, window, cx| this.onboarding_next(window, cx)));
        let words = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(30.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("cardinal"),
            )
            .child(
                div()
                    .text_size(px(15.0))
                    .text_color(tokens.text_muted)
                    .child(tr!("onboarding.welcome.tagline")),
            )
            .child(div().pt(px(if short { 4.0 } else { 14.0 })).child(start))
            .when(!short, |d| {
                d.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(tokens.text_faint)
                        .child(tr!("onboarding.welcome.hint")),
                )
            })
            .with_animation("onboarding-words", Animation::new(DRAW), move |d, p| {
                d.opacity(if reduce_motion {
                    1.0
                } else {
                    ((p - 0.45) / 0.55).clamp(0.0, 1.0)
                })
            });
        div()
            .relative()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(if short { 8.0 } else { 22.0 }))
            .overflow_hidden()
            .bg(tokens.sheet)
            .child(preview::pattern(tokens, Background::Dots, 20.0))
            .child(mark)
            .child(words)
            .into_any_element()
    }
}
