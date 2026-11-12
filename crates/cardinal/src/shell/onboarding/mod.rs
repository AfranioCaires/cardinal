use std::time::Duration;

use cardinal_i18n::tr;
use gpui::{
    div, ease_out_quint, prelude::*, px, relative, Animation, AnimationExt, AnyElement, Context,
    Div, Focusable, FontWeight, IntoElement, KeyDownEvent, SharedString, SpringAnimation, Stateful,
    Styled, Window,
};
use gpui_component::input::{Enter, Escape, MoveDown, MoveUp};

use crate::io::Background;
use crate::panels::palette::Cmd;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::{Tone, Workspace};

/// The choices of each preference screen: mode and accent, background and rail.
mod choices;
/// The live window, the miniatures and the mark drawn by the setup.
mod preview;
/// The first screen: the mark drawing itself and one button.
mod welcome;

/// A screen of the first-run setup: a greeting, then one preference each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Welcome,
    Language,
    Look,
    Canvas,
}

impl Step {
    const ALL: [Step; 4] = [Step::Welcome, Step::Language, Step::Look, Step::Canvas];

    fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    fn next(self) -> Option<Step> {
        Self::ALL.get(self.index() + 1).copied()
    }

    fn back(self) -> Option<Step> {
        self.index().checked_sub(1).map(|i| Self::ALL[i])
    }

    fn title(self) -> &'static str {
        match self {
            Step::Welcome => tr!("onboarding.welcome.tagline"),
            Step::Language => tr!("onboarding.language.title"),
            Step::Look => tr!("onboarding.look.title"),
            Step::Canvas => tr!("onboarding.canvas.title"),
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Step::Welcome => tr!("onboarding.welcome.hint"),
            Step::Language => tr!("onboarding.language.subtitle"),
            Step::Look => tr!("onboarding.look.subtitle"),
            Step::Canvas => tr!("onboarding.canvas.subtitle"),
        }
    }
}

/// How long a screen takes to fade in.
const ENTER: Duration = Duration::from_millis(300);

/// A selectable card: a preview with a caption, outlined in the accent when chosen. Used by the settings dialog.
fn card(
    t: &Tokens,
    id: SharedString,
    on: bool,
    preview: Div,
    label: &'static str,
) -> Stateful<Div> {
    let ring = if on { t.accent } else { t.hairline_strong };
    div()
        .id(id)
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .child(
            div()
                .rounded(px(9.0))
                .p(px(2.0))
                .border_2()
                .border_color(if on {
                    t.accent
                } else {
                    gpui::transparent_black().into()
                })
                .child(
                    div()
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(ring)
                        .overflow_hidden()
                        .child(preview),
                ),
        )
        .child(
            div()
                .text_size(px(12.5))
                .when(on, |d| {
                    d.text_color(t.accent_text)
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!on, |d| d.text_color(t.text_muted))
                .child(label),
        )
}

/// A key cap, for the keyboard hints of the setup.
fn kbd(t: &Tokens, key: &'static str) -> Div {
    div()
        .px(px(5.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(t.hairline_strong)
        .font_family(MONO_FONT)
        .text_size(px(10.5))
        .text_color(t.text_muted)
        .child(key)
}

impl Workspace {
    /// Starts the first-run setup from its greeting.
    pub(crate) fn open_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_open = false;
        self.app_menu = None;
        self.onboarding_go(Step::Welcome, window, cx);
    }

    /// Shows `step`, with the language search focused on the language screen so typing filters at once.
    fn onboarding_go(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        self.onboarding = Some(step);
        if step == Step::Language {
            let search = self.panes.lang_search.read(cx).focus_handle(cx);
            search.focus(window, cx);
        } else {
            self.confirm_focus.focus(window, cx);
        }
        cx.notify();
    }

    fn onboarding_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.onboarding.and_then(Step::next) {
            Some(step) => self.onboarding_go(step, window, cx),
            None => self.finish_onboarding(window, cx),
        }
    }

    fn onboarding_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(step) = self.onboarding.and_then(Step::back) {
            self.onboarding_go(step, window, cx);
        }
    }

    /// Closes the setup on the start screen and remembers that it ran; every choice was already applied as it was made.
    fn finish_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.onboarding = None;
        self.settings.onboarded = true;
        self.settings.save();
        self.canvas_focus.focus(window, cx);
        self.say(tr!("onboarding.ready"), Tone::Ok);
        cx.notify();
    }

    /// Handles the setup's keys: Enter goes on, Escape goes back, and on the language screen the arrows switch the
    /// language, Enter first picks the top match when the search hides the current one, and Escape first clears the
    /// search. Returns whether the key was used.
    fn onboarding_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(step) = self.onboarding else {
            return false;
        };
        let language = step == Step::Language;
        match key {
            "up" if language => self.step_language(-1, window, cx),
            "down" if language => self.step_language(1, window, cx),
            "enter" if language && !self.language_listed(cx) => self.step_language(0, window, cx),
            "enter" => self.onboarding_next(window, cx),
            "escape" if language && self.clear_language_search(window, cx) => {}
            "escape" => self.onboarding_back(window, cx),
            _ => return false,
        }
        true
    }

    /// Renders the setup in place of the window body: a thin progress bar over the greeting, or over a preference
    /// screen with its choices on the left and the live window on the right.
    ///
    /// Choices run the same [`Cmd`] as the settings dialog, so the whole app changes behind the setup as the user picks.
    pub(crate) fn render_onboarding(
        &self,
        step: Step,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let body = match step {
            Step::Welcome => self.onboarding_welcome(t, cx),
            Step::Language => self.onboarding_screen(step, self.onboarding_language(t, cx), t, cx),
            Step::Look => self.onboarding_screen(step, self.onboarding_look(t, cx), t, cx),
            Step::Canvas => self.onboarding_screen(step, self.onboarding_canvas(t, cx), t, cx),
        };
        let done = step.index() as f32 / Step::ALL.len() as f32;
        let progress =
            div()
                .h(px(2.0))
                .w_full()
                .flex_none()
                .child(div().h_full().bg(t.accent).with_spring(
                    "onboarding-progress",
                    SpringAnimation::new(preview::SPRING).to(done),
                    |d, f| d.w(relative(f.clamp(0.0, 1.0))),
                ));
        let key = |name: &'static str| {
            cx.listener(move |this: &mut Self, _: &(), window, cx| {
                if !this.onboarding_key(name, window, cx) {
                    cx.propagate();
                }
            })
        };
        let (up, down, enter, escape) = (key("up"), key("down"), key("enter"), key("escape"));
        div()
            .id("onboarding")
            .track_focus(&self.confirm_focus)
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .flex()
            .flex_col()
            .bg(t.chrome)
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if this.onboarding_key(ev.keystroke.key.as_str(), window, cx) {
                    cx.stop_propagation();
                }
            }))
            // The search box binds these keys to its own actions, which run before key listeners do.
            .capture_action(move |_: &MoveUp, window, cx| up(&(), window, cx))
            .capture_action(move |_: &MoveDown, window, cx| down(&(), window, cx))
            .capture_action(move |_: &Enter, window, cx| enter(&(), window, cx))
            .capture_action(move |_: &Escape, window, cx| escape(&(), window, cx))
            .child(progress)
            .child(body)
    }

    /// A preference screen: the step number, question and `options` with the step buttons on the left, the live
    /// window on the right.
    fn onboarding_screen(
        &self,
        step: Step,
        options: AnyElement,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let last = step.next().is_none();
        let next_label = [tr!("onboarding.next"), tr!("onboarding.done")][last as usize];
        let back = ui::button(t, "onboarding-back", tr!("onboarding.back"), Kind::Quiet)
            .h(px(32.0))
            .px(px(14.0))
            .on_click(cx.listener(|this, _, window, cx| this.onboarding_back(window, cx)));
        let next = ui::button_with(t, "onboarding-next", Kind::Primary, |d| {
            d.gap(px(8.0))
                .child(next_label)
                .child(div().text_size(px(11.0)).opacity(0.7).child("↵"))
        })
        .h(px(32.0))
        .px(px(16.0))
        .on_click(cx.listener(|this, _, window, cx| this.onboarding_next(window, cx)));
        let question = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .font_family(MONO_FONT)
                    .text_size(px(11.0))
                    .text_color(t.text_faint)
                    .child(tr!("onboarding.step", n = step.index())),
            )
            .child(
                div()
                    .text_size(px(22.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(step.title()),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(t.text_muted)
                    .child(step.subtitle()),
            )
            .child(div().pt(px(18.0)).child(options))
            .with_animation(
                SharedString::from(format!("onboarding-enter-{step:?}")),
                Animation::new(ENTER).with_easing(ease_out_quint()),
                |d, p| d.opacity(p).relative().top(px((1.0 - p) * 8.0)),
            );
        let side = div()
            .w(px(360.0))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .px(px(32.0))
            .pt(px(36.0))
            .pb(px(28.0))
            .bg(t.chrome)
            .border_r_1()
            .border_color(t.hairline)
            .child(question)
            .child(div().flex_1().min_h(px(16.0)))
            .child(div().flex().justify_between().child(back).child(next));
        let stage = div()
            .flex_1()
            .h_full()
            .min_w(px(0.0))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .bg(t.panel)
            .child(preview::live(
                t,
                self.settings.tool_rail,
                self.settings.background(),
            ));
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .child(side)
            .child(stage)
            .into_any_element()
    }

    /// The searchable language list shared with the settings dialog, with its keyboard hints.
    fn onboarding_language(&self, t: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let hint = |key: &'static str, what: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(kbd(t, key))
                .child(what)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.language_picker(t, 296.0, 280.0, cx))
            .child(
                div()
                    .flex()
                    .gap(px(16.0))
                    .text_size(px(11.5))
                    .text_color(t.text_faint)
                    .child(hint("↑↓", tr!("onboarding.language.switch")))
                    .child(hint("↵", tr!("onboarding.next"))),
            )
            .into_any_element()
    }

    /// One card per sheet background, each with a miniature of the pattern; used by the settings dialog.
    pub(crate) fn background_picker(
        &self,
        t: &Tokens,
        id: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = self.settings.background();
        let cards: Vec<_> = Background::ALL
            .iter()
            .map(|b| {
                let b = *b;
                card(
                    t,
                    SharedString::from(format!("{id}-{b:?}")),
                    b == current,
                    preview::sheet(t, b),
                    b.label(),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run_cmd(Cmd::Background(b), window, cx);
                    cx.notify();
                }))
            })
            .collect();
        div()
            .flex()
            .gap(px(16.0))
            .children(cards)
            .into_any_element()
    }
}
