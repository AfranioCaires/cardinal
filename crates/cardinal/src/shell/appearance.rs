//! The appearance button of the tool bar and the popover of preset cards it opens.
use crate::theme::tokens::{inset, space};
use cardinal_core::extra::{set_style_preset, style_preset, StylePreset};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, Rgba, SharedString, Styled};
use gpui_component::popover::Popover;

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// Width of a card's sample.
const SAMPLE_W: f32 = 64.0;
/// Height of a card's sample.
const SAMPLE_H: f32 = 34.0;

fn name(preset: StylePreset) -> &'static str {
    match preset {
        StylePreset::Standard => tr!("tools.appearance_standard"),
        StylePreset::Pastel => tr!("tools.appearance_pastel"),
        StylePreset::Bold => tr!("tools.appearance_bold"),
        StylePreset::Outline => tr!("tools.appearance_outline"),
        StylePreset::Shadow => tr!("tools.appearance_shadow"),
        StylePreset::Watercolor => tr!("tools.appearance_watercolor"),
    }
}

fn mix(from: Rgba, to: Rgba, amount: f32) -> Rgba {
    Rgba {
        r: from.r + (to.r - from.r) * amount,
        g: from.g + (to.g - from.g) * amount,
        b: from.b + (to.b - from.b) * amount,
        a: from.a + (to.a - from.a) * amount,
    }
}

/// A small box drawn the way `preset` draws shapes.
fn sample(tokens: &Tokens, preset: StylePreset) -> impl IntoElement {
    let base = tokens.accent;
    let (fill, border, width) = match preset {
        StylePreset::Standard | StylePreset::Shadow => (base, tokens.ink, 1.0),
        StylePreset::Pastel => (
            mix(base, tokens.sheet, 0.6),
            mix(base, tokens.sheet, 0.2),
            1.0,
        ),
        StylePreset::Bold => (mix(base, tokens.ink, 0.18), tokens.ink, 2.0),
        StylePreset::Outline => (Rgba { a: 0.0, ..base }, mix(base, tokens.ink, 0.45), 1.5),
        StylePreset::Watercolor => (
            Rgba {
                a: 0.55,
                ..mix(base, tokens.sheet, 0.25)
            },
            Rgba { a: 0.6, ..base },
            1.0,
        ),
    };
    div()
        .w(px(SAMPLE_W))
        .h(px(SAMPLE_H))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(px(SAMPLE_W - 14.0))
                .h(px(SAMPLE_H - 12.0))
                .rounded(ui::radius(ui::Component::Chip))
                .bg(fill)
                .border(px(width))
                .border_color(border)
                .when(preset == StylePreset::Shadow, |d| d.shadow_md()),
        )
}

impl Workspace {
    /// Draws the active diagram in `preset`, as one undo step.
    pub(crate) fn choose_style_preset(&mut self, preset: StylePreset, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        if style_preset(&doc.diagram.extra) == preset {
            return;
        }
        self.edit_doc(tr!("tools.edit_appearance"), cx, |diagram| {
            set_style_preset(&mut diagram.extra, preset);
        });
    }

    /// `trigger`, the appearance entry of the tools, with the cards of the six presets in a popover above it: the
    /// entry is the last of the rail and sits on the floating bar at the bottom of the canvas.
    pub(crate) fn appearance_picker(
        &self,
        trigger: gpui_component::button::Button,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let workspace = cx.entity().downgrade();
        let tokens = self.tokens();
        let current = self
            .doc()
            .map(|doc| style_preset(&doc.diagram.extra))
            .unwrap_or_default();
        Popover::new("appearance-picker")
            .anchor(gpui::Anchor::BottomLeft)
            .open(self.appearance_open)
            .on_open_change({
                let workspace = workspace.clone();
                move |open, _, cx| {
                    let open = *open;
                    if let Some(workspace) = workspace.upgrade() {
                        workspace.update(cx, |this, cx| {
                            this.appearance_open = open;
                            cx.notify();
                        });
                    }
                }
            })
            .trigger(trigger)
            .content(move |_, _, _| {
                let cards = StylePreset::ALL.into_iter().map(|preset| {
                    let workspace = workspace.clone();
                    let on = preset == current;
                    ui::plain_button(SharedString::from(format!("appearance-{}", preset.id())))
                        .debug_selector(move || format!("appearance-{}", preset.id()))
                        .p(px(inset::CONTROL))
                        .rounded(ui::radius(ui::Component::ListRow))
                        .border_1()
                        .border_color(if on { tokens.text } else { tokens.hairline })
                        .accessibility_label(name(preset))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(space::LABEL))
                                .child(sample(&tokens, preset))
                                .child(
                                    div()
                                        .text_size(ui::text_size(ui::TextRole::Label))
                                        .text_color(tokens.text)
                                        .child(name(preset)),
                                ),
                        )
                        .on_click(move |_, _, cx| {
                            if let Some(workspace) = workspace.upgrade() {
                                workspace.update(cx, |this, cx| {
                                    this.appearance_open = false;
                                    this.choose_style_preset(preset, cx);
                                });
                            }
                        })
                });
                div()
                    .p(px(inset::CONTROL))
                    .w(px((SAMPLE_W + 24.0) * 3.0 + 16.0))
                    .flex()
                    .flex_wrap()
                    .gap(px(space::RELATED))
                    .children(cards)
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
