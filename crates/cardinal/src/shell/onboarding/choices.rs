use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, Div, FontWeight, IntoElement, SharedString, Stateful,
    Styled,
};

use super::preview;
use crate::commands::Cmd;
use crate::io::{Background, RailMode};
use crate::theme::Tokens;
use crate::themes::Mode;
use crate::workspace::Workspace;

/// A labelled group of choices, with the current value named on the right when `value` is given.
fn field(
    tokens: &Tokens,
    label: &'static str,
    value: Option<&'static str>,
    body: impl IntoElement,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .child(label)
                .children(value.map(|v| {
                    div()
                        .font_weight(FontWeight::NORMAL)
                        .text_color(tokens.text_faint)
                        .child(v)
                })),
        )
        .child(body)
}

/// A choice shown as a picture over its name, filled with the accent wash when chosen.
fn option(
    tokens: &Tokens,
    id: SharedString,
    on: bool,
    picture: impl IntoElement,
    label: &'static str,
) -> Stateful<Div> {
    let hov = tokens.hover;
    div()
        .id(id)
        .flex_1()
        .p(px(6.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.0))
        .rounded(px(8.0))
        .border_1()
        .cursor_pointer()
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .when(on, |d| {
            d.border_color(tokens.accent)
                .bg(tokens.accent_wash)
                .text_color(tokens.text)
        })
        .when(!on, |d| {
            d.border_color(tokens.hairline)
                .bg(tokens.panel)
                .text_color(tokens.text_muted)
                .hover(move |s| s.bg(hov))
        })
        .child(
            div()
                .rounded(px(4.0))
                .overflow_hidden()
                .border_1()
                .border_color(tokens.hairline)
                .child(picture),
        )
        .child(label)
}

impl Workspace {
    /// Light, dark or system mode as tiny windows, then the accent colors of the current theme family.
    pub(super) fn onboarding_look(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let look = self.theme.appearance.clone();
        let family = look.family();
        let accent = look.accent_def();
        let light = family.neutrals(false);
        let dark = family.neutrals(true);
        let modes = Mode::ALL.iter().map(|m| {
            let mode = *m;
            let picture = match mode {
                Mode::Light => preview::mini(&light, 84.0),
                Mode::Dark => preview::mini(&dark, 84.0),
                Mode::System => div()
                    .flex()
                    .child(preview::mini(&light, 42.0))
                    .child(preview::mini(&dark, 42.0)),
            };
            option(
                tokens,
                SharedString::from(format!("onboarding-mode-{mode:?}")),
                mode == look.mode,
                picture,
                mode.name(),
            )
            .on_click(
                cx.listener(move |this, _, window, cx| this.run_cmd(Cmd::Mode(mode), window, cx)),
            )
        });
        let accents =
            family.accents.iter().map(|a| {
                let id = a.id;
                let color = gpui::rgb([a.light.accent, a.dark.accent][tokens.dark as usize]);
                let on = id == accent.id;
                let name = a.label();
                div()
                    .id(SharedString::from(format!("onboarding-accent-{id}")))
                    .size(px(30.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_2()
                    .border_color(if on {
                        tokens.text
                    } else {
                        gpui::transparent_black().into()
                    })
                    .cursor_pointer()
                    .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(name).build(w, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run_cmd(Cmd::Accent(id), window, cx)
                    }))
                    .child(div().size(px(22.0)).rounded_full().bg(color))
            });
        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(field(
                tokens,
                tr!("onboarding.look.mode"),
                None,
                div().flex().gap(px(8.0)).children(modes),
            ))
            .child(field(
                tokens,
                tr!("onboarding.look.accent"),
                Some(accent.label()),
                div().flex().flex_wrap().gap(px(6.0)).children(accents),
            ))
            .into_any_element()
    }

    /// The sheet background as swatches, then the rail mode as a two-way switch.
    pub(super) fn onboarding_canvas(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let current = self.settings.background();
        let patterns = Background::ALL.iter().map(|b| {
            let background = *b;
            option(
                tokens,
                SharedString::from(format!("onboarding-bg-{background:?}")),
                background == current,
                preview::swatch(tokens, background),
                background.label(),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.run_cmd(Cmd::Background(background), window, cx);
                cx.notify();
            }))
        });
        let rail = self.settings.tool_rail;
        let hov = tokens.hover;
        let modes = RailMode::ALL.iter().map(|m| {
            let rail_mode = *m;
            let on = rail_mode == rail;
            div()
                .id(SharedString::from(format!("onboarding-rail-{rail_mode:?}")))
                .flex_1()
                .h(px(30.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .cursor_pointer()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .when(on, |d| {
                    d.bg(tokens.raised).text_color(tokens.text).shadow_sm()
                })
                .when(!on, |d| {
                    d.text_color(tokens.text_muted).hover(move |s| s.bg(hov))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.set_rail_mode(rail_mode, cx)))
                .child(rail_mode.label())
        });
        let switch = div()
            .flex()
            .p(px(2.0))
            .gap(px(2.0))
            .rounded(px(6.0))
            .bg(tokens.panel)
            .border_1()
            .border_color(tokens.hairline)
            .children(modes);
        let hint = div()
            .text_size(px(11.5))
            .text_color(tokens.text_faint)
            .child(tr!("onboarding.canvas.rail_hint"));
        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(field(
                tokens,
                tr!("onboarding.canvas.background"),
                None,
                div().flex().gap(px(8.0)).children(patterns),
            ))
            .child(field(
                tokens,
                tr!("onboarding.canvas.rail"),
                None,
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(switch)
                    .child(hint),
            ))
            .into_any_element()
    }
}
