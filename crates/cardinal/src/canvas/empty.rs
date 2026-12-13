//! The empty state of a blank diagram: its title and the shortcuts that get a person started.
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, SharedString, Styled,
};
use gpui_kit_assets::IconName;

use crate::commands::Cmd;
use crate::shell::onboarding::art::{picture, Art};
use crate::theme::{Tokens, MONO_FONT};
use crate::ui;
use crate::workspace::{actions, Workspace};

impl Workspace {
    /// Centered title and shortcut row shown while the active diagram has no elements; nothing otherwise. The diagram
    /// the first-run setup just opened also gets its drawing and the way back to the setup.
    pub(crate) fn render_canvas_empty_state(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(doc) = self.doc().filter(|d| d.diagram.elements.is_empty()) else {
            return div().into_any_element();
        };
        let arrival = self.arrival == Some(doc.id);
        let title = (crate::kinds::ui(doc.diagram.kind).empty_title)();
        let shortcuts = [
            (Cmd::Palette, tr!("canvas.empty_commands")),
            (Cmd::Open, tr!("canvas.empty_open")),
            (Cmd::Settings, tr!("canvas.empty_settings")),
        ];
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(14.0))
            .children(
                arrival
                    .then(|| {
                        picture(
                            Art::Arrival,
                            tokens,
                            !self.settings.accessibility.color_vision.is_standard(),
                            230.0,
                            170.0,
                        )
                    })
                    .flatten(),
            )
            .child(
                div()
                    .text_size(px(18.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(tokens.text)
                    .child(title),
            )
            .child(
                div().flex().gap(px(20.0)).children(
                    shortcuts
                        .into_iter()
                        .map(|(cmd, label)| shortcut(tokens, &actions::hint(&cmd), label)),
                ),
            )
            .when(arrival, |d| {
                d.child(
                    ui::plain_button("arrival-back")
                        .h(px(30.0))
                        .px(px(8.0))
                        .gap(px(6.0))
                        .accessibility_label(tr!("canvas.empty_back"))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.open_onboarding(window, cx)),
                        )
                        .child(ui::icon_sized(
                            IconName::ArrowLeft,
                            tokens.text_muted,
                            ui::IconSize::Inline,
                        ))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(tokens.text_muted)
                                .child(tr!("canvas.empty_back")),
                        ),
                )
            })
            .into_any_element()
    }
}

fn shortcut(tokens: &Tokens, keys: &str, label: &'static str) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .gap(px(3.0))
                .children(keys.split(' ').map(|key| {
                    div()
                        .px(px(6.0))
                        .min_w(px(20.0))
                        .h(px(20.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(tokens.hairline_strong)
                        .bg(tokens.panel)
                        .font_family(MONO_FONT)
                        .text_size(px(11.0))
                        .text_color(tokens.text_muted)
                        .child(SharedString::from(key.to_string()))
                })),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(tokens.text_muted)
                .child(label),
        )
}
