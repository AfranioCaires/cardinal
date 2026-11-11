use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, Div, FontWeight, IntoElement, KeyDownEvent,
    SharedString, Stateful, Styled, Window,
};
use gpui_kit_assets::IconName;

use crate::io::Background;
use crate::panels::palette::Cmd;
use crate::theme::Tokens;
use crate::themes::{Mode, FAMILIES};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// Miniature windows and sheets shown inside the choice cards.
mod preview;

/// A screen of the first-run setup, one question each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Language,
    Look,
    Canvas,
}

impl Step {
    const ALL: [Step; 3] = [Step::Language, Step::Look, Step::Canvas];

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
            Step::Language => tr!("onboarding.language.title"),
            Step::Look => tr!("onboarding.look.title"),
            Step::Canvas => tr!("onboarding.canvas.title"),
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Step::Language => tr!("onboarding.language.subtitle"),
            Step::Look => tr!("onboarding.look.subtitle"),
            Step::Canvas => tr!("onboarding.canvas.subtitle"),
        }
    }
}

/// A selectable card: a preview with a caption, outlined in the accent when chosen.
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

/// A small heading above a group of controls.
fn heading(t: &Tokens, text: &'static str) -> Div {
    div()
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.text_faint)
        .child(text)
}

impl Workspace {
    /// Starts the first-run setup from its first screen.
    pub(crate) fn open_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.onboarding = Some(Step::Language);
        self.settings_open = false;
        self.app_menu = None;
        self.confirm_focus.focus(window, cx);
        cx.notify();
    }

    fn onboarding_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.onboarding.and_then(Step::next) {
            Some(step) => self.onboarding = Some(step),
            None => self.finish_onboarding(window, cx),
        }
        cx.notify();
    }

    fn onboarding_back(&mut self, cx: &mut Context<Self>) {
        if let Some(step) = self.onboarding.and_then(Step::back) {
            self.onboarding = Some(step);
            cx.notify();
        }
    }

    /// Closes the setup and remembers that it ran; every choice was already applied as it was made.
    fn finish_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.onboarding = None;
        self.settings.onboarded = true;
        self.settings.save();
        self.canvas_focus.focus(window, cx);
        cx.notify();
    }

    /// Renders the setup in place of the window body: an icon, the question, its choices, and the step controls.
    ///
    /// Choices run the same [`Cmd`] as the settings dialog, so the app changes behind the setup as the user picks.
    pub(crate) fn render_onboarding(
        &self,
        step: Step,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let badge = match step {
            Step::Language => preview::logo(72.0).into_any_element(),
            Step::Look => self.step_icon(t, IconName::Palette),
            Step::Canvas => self.step_icon(t, IconName::Grid3x3),
        };
        let body = match step {
            Step::Language => self.onboarding_language(t, cx),
            Step::Look => self.onboarding_look(t, cx),
            Step::Canvas => self.onboarding_canvas(t, cx),
        };
        let at = step.index();
        let dots = div()
            .flex()
            .gap(px(6.0))
            .children(Step::ALL.iter().enumerate().map(|(i, _)| {
                div()
                    .h(px(6.0))
                    .w(px(if i == at { 18.0 } else { 6.0 }))
                    .rounded_full()
                    .bg(if i == at { t.accent } else { t.hairline_strong })
            }));
        let back = match step.back() {
            Some(_) => ui::button(t, "onboarding-back", tr!("onboarding.back"), Kind::Quiet)
                .on_click(cx.listener(|this, _, _, cx| this.onboarding_back(cx))),
            None => ui::button(t, "onboarding-skip", tr!("onboarding.skip"), Kind::Quiet)
                .on_click(cx.listener(|this, _, window, cx| this.finish_onboarding(window, cx))),
        };
        let next_label = match step.next() {
            Some(_) => tr!("onboarding.next"),
            None => tr!("onboarding.done"),
        };
        let next = ui::button(t, "onboarding-next", next_label, Kind::Primary)
            .on_click(cx.listener(|this, _, window, cx| this.onboarding_next(window, cx)));
        let footer = div()
            .w(px(560.0))
            .flex()
            .items_center()
            .child(div().flex_1().flex().child(back.h(px(32.0)).px(px(14.0))))
            .child(dots)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .justify_end()
                    .child(next.h(px(32.0)).px(px(18.0))),
            );
        div()
            .id("onboarding")
            .track_focus(&self.confirm_focus)
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .bg(t.chrome)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                match ev.keystroke.key.as_str() {
                    "enter" => this.onboarding_next(window, cx),
                    "escape" => this.onboarding_back(cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(div().flex_1().min_h(px(24.0)))
            .child(badge)
            .child(
                div()
                    .pt(px(20.0))
                    .text_size(px(26.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(step.title()),
            )
            .child(
                div()
                    .pt(px(6.0))
                    .max_w(px(460.0))
                    .text_center()
                    .text_size(px(13.5))
                    .text_color(t.text_muted)
                    .child(step.subtitle()),
            )
            .child(
                div()
                    .h(px(340.0))
                    .pt(px(28.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(body),
            )
            .child(div().flex_1().min_h(px(24.0)))
            .child(div().pb(px(32.0)).child(footer))
    }

    fn step_icon(&self, t: &Tokens, icon: IconName) -> AnyElement {
        div()
            .size(px(72.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(16.0))
            .bg(t.accent_wash)
            .child(ui::icon(icon, t.accent_text, 34.0))
            .into_any_element()
    }

    /// One card per sheet background, each with a miniature of the pattern; used here and in the settings dialog.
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

    /// The searchable language list shared with the settings dialog.
    fn onboarding_language(&self, t: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        self.language_picker(t, 380.0, 240.0, cx)
    }

    /// Light, dark or system mode as window previews, then the theme family and the accent.
    fn onboarding_look(&self, t: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let look = self.theme.appearance.clone();
        let family = look.family();
        let accent = look.accent_def();
        let shown = |dark: bool| {
            let n = family.neutrals(dark);
            let a = if dark {
                accent.dark.accent
            } else {
                accent.light.accent
            };
            preview::window(&n, gpui::rgb(a))
        };
        let modes = Mode::ALL.iter().map(|m| {
            let m = *m;
            let picture = match m {
                Mode::Light => shown(false),
                Mode::Dark => shown(true),
                Mode::System => div()
                    .relative()
                    .w(px(preview::W))
                    .h(px(preview::H))
                    .child(shown(false))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left(px(preview::W / 2.0))
                            .w(px(preview::W / 2.0))
                            .h_full()
                            .overflow_hidden()
                            .child(shown(true)),
                    ),
            };
            card(
                t,
                SharedString::from(format!("onboarding-mode-{m:?}")),
                m == look.mode,
                picture,
                m.name(),
            )
            .on_click(
                cx.listener(move |this, _, window, cx| this.run_cmd(Cmd::Mode(m), window, cx)),
            )
        });
        let families =
            FAMILIES.iter().map(|f| {
                let id = f.id;
                let on = id == look.family;
                let hov = t.hover;
                div()
                    .id(SharedString::from(format!("onboarding-family-{id}")))
                    .h(px(28.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .border_1()
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .when(on, |d| {
                        d.border_color(t.accent)
                            .bg(t.accent_wash)
                            .text_color(t.accent_text)
                    })
                    .when(!on, |d| {
                        d.border_color(t.hairline_strong).hover(move |s| s.bg(hov))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run_cmd(Cmd::Family(id), window, cx)
                    }))
                    .child(f.name)
            });
        let accents =
            family.accents.iter().map(|a| {
                let id = a.id;
                let c = gpui::rgb(if t.dark {
                    a.dark.accent
                } else {
                    a.light.accent
                });
                let on = id == accent.id;
                let name = a.label();
                div()
                    .id(SharedString::from(format!("onboarding-accent-{id}")))
                    .size(px(28.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_2()
                    .border_color(if on {
                        c
                    } else {
                        gpui::transparent_black().into()
                    })
                    .cursor_pointer()
                    .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(name).build(w, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run_cmd(Cmd::Accent(id), window, cx)
                    }))
                    .child(div().size(px(20.0)).rounded_full().bg(c))
            });
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(26.0))
            .child(div().flex().gap(px(20.0)).children(modes))
            .child(
                div()
                    .flex()
                    .gap(px(40.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(heading(t, tr!("settings.family")))
                            .child(div().flex().gap(px(6.0)).children(families)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(heading(t, tr!("settings.accent")))
                            .child(div().flex().gap(px(4.0)).children(accents)),
                    ),
            )
            .into_any_element()
    }

    /// The sheet background pattern, then how much the tool rail shows.
    fn onboarding_canvas(&self, t: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let patterns = self.background_picker(t, "onboarding-bg", cx);
        let rail = self.rail_mode_picker(t, "onboarding-rail", cx);
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(26.0))
            .child(patterns)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.0))
                    .child(heading(t, tr!("onboarding.canvas.rail")))
                    .child(rail)
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(t.text_faint)
                            .child(tr!("onboarding.canvas.rail_hint")),
                    ),
            )
            .into_any_element()
    }
}
