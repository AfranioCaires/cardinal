use cardinal_core::Style;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, SharedString, Styled,
};
use gpui_kit_assets::IconName;

use crate::inspector::colors::{rgba, swatch, to_hex, Slot};
use crate::inspector::Key;
use crate::theme::Tokens;
use crate::workspace::Workspace;

/// The small square at the start of a color row: the fill itself, an outline in the border color, or an `A` in the
/// text color.
fn chip(tokens: &Tokens, slot: Slot, style: &Style) -> impl IntoElement {
    let color = slot.get(style).map(rgba);
    let base = div()
        .size(px(18.0))
        .flex_none()
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center();
    match slot {
        Slot::Fill => base
            .border_1()
            .border_color(tokens.hairline_strong)
            .bg(color.unwrap_or(tokens.shape_fill)),
        Slot::Border => base.border_2().border_color(color.unwrap_or(tokens.ink)),
        Slot::Text => base
            .border_1()
            .border_color(tokens.hairline_strong)
            .bg(tokens.sheet)
            .text_size(px(11.0))
            .font_weight(FontWeight::BOLD)
            .text_color(color.unwrap_or(tokens.ink))
            .child("A"),
    }
}

impl Workspace {
    /// The appearance section: one row per color showing its value, which opens a palette and a hex box beneath it.
    ///
    /// Changes apply to the whole selection; the rows show the colors of its first element.
    pub(super) fn section_colors(
        &self,
        tokens: &Tokens,
        style: &Style,
        line: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out =
            vec![crate::ui::section_label(tokens, tr!("inspector.colors")).into_any_element()];
        let hov = tokens.hover;
        let open_slot = self.inspector.color_slot;
        for &slot in Slot::of(line) {
            let open = open_slot == Some(slot);
            let value = slot
                .get(style)
                .map_or_else(|| tr!("inspector.color_theme").to_string(), to_hex);
            out.push(
                div()
                    .id(SharedString::from(format!("color-row-{slot:?}")))
                    .h(px(30.0))
                    .px(px(6.0))
                    .mx(px(-6.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hov))
                    .when(open, |d| d.bg(hov))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.inspector.color_slot = (!open).then_some(slot);
                        this.show_hex(window, cx);
                        cx.notify();
                    }))
                    .child(chip(tokens, slot, style))
                    .child(div().flex_1().text_size(px(12.5)).child(slot.label(line)))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_family(crate::theme::MONO_FONT)
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(value)),
                    )
                    .child(crate::ui::icon(
                        if open {
                            IconName::ChevronUp
                        } else {
                            IconName::ChevronDown
                        },
                        tokens.text_muted,
                        12.0,
                    ))
                    .into_any_element(),
            );
            if open {
                out.push(
                    self.color_palette(tokens, slot, style, cx)
                        .into_any_element(),
                );
            }
        }
        out.push(
            div()
                .id("color-reset")
                .mt(px(4.0))
                .text_size(px(12.0))
                .text_color(tokens.accent_text)
                .cursor_pointer()
                .hover(|s| s.underline())
                .on_click(cx.listener(|this, _, window, cx| {
                    this.set_look(None, cx);
                    this.show_hex(window, cx);
                }))
                .child(tr!("inspector.color_reset"))
                .into_any_element(),
        );
        out
    }

    /// The palette under an open color row: the theme default, the slot's colors and a box for any hex color.
    fn color_palette(
        &self,
        tokens: &Tokens,
        slot: Slot,
        style: &Style,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let current = slot.get(style);
        let swatches: Vec<_> = std::iter::once(None)
            .chain(slot.palette().iter().copied().map(Some))
            .enumerate()
            .map(|(i, c)| {
                let tip = c.map_or(tr!("inspector.color_default"), |_| slot.label(false));
                swatch(
                    tokens,
                    format!("color-{slot:?}-{i}"),
                    c,
                    None,
                    c == current,
                    20.0,
                    false,
                )
                .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip).build(w, cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_color(slot, c, cx);
                    this.show_hex(window, cx);
                }))
            })
            .collect();
        div()
            .mt(px(2.0))
            .mb(px(8.0))
            .p(px(8.0))
            .rounded(px(7.0))
            .border_1()
            .border_color(tokens.hairline)
            .bg(tokens.raised)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(div().flex().flex_wrap().gap(px(2.0)).children(swatches))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(tokens.text_muted)
                            .child(tr!("inspector.color_custom")),
                    )
                    .child(div().flex_1().child(self.mono_input(Key::Hex))),
            )
    }

    /// Fills the hex box with the color of the open row, or empties it for the theme default.
    pub(crate) fn show_hex(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let value = self
            .inspector
            .color_slot
            .zip(self.selection_style())
            .and_then(|(slot, (style, _))| slot.get(&style))
            .map(to_hex)
            .unwrap_or_default();
        self.inspector.set_hex(&value, window, cx);
    }
}
