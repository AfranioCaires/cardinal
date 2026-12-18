use crate::theme::tokens::space;
use cardinal_core::Style;
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, IntoElement, Styled};
use gpui_component::color_picker::ColorSelect;
use gpui_component::Sizable;
use gpui_kit_assets::IconName;

use super::row;
use crate::inspector::colors::{hsla, Slot};
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

impl Workspace {
    /// The appearance section: one color picker per color, showing its value and offering the slot's palette as
    /// presets. A cross beside a set color returns it to the theme default.
    ///
    /// Changes apply to the whole selection; the pickers show the colors of its first element.
    pub(super) fn section_colors(
        &self,
        tokens: &Tokens,
        style: &Style,
        line: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out =
            vec![crate::ui::section_label(tokens, tr!("inspector.colors")).into_any_element()];
        for &slot in Slot::of(line) {
            let Some(state) = self.inspector.colors.get(&slot) else {
                continue;
            };
            let label = slot.label(line);
            let picker = ColorSelect::new(state)
                .small()
                .placeholder(tr!("inspector.color_theme"))
                .accessibility_label(label)
                .featured_colors(slot.palette().iter().copied().map(hsla).collect());
            let clear = slot.get(style).map(|_| {
                ui::icon_button(tokens, format!("color-clear-{slot:?}"), IconName::X, false)
                    .tooltip(tr!("inspector.color_default"))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_color(slot, None, cx)))
            });
            out.push(row(
                tokens,
                label,
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::TIGHT))
                    .child(div().flex_1().min_w(px(0.0)).child(picker))
                    .children(clear),
            ));
        }
        out.push(
            ui::button(
                tokens,
                "color-reset",
                tr!("inspector.color_reset"),
                Kind::Quiet,
            )
            .on_click(cx.listener(|this, _, _, cx| this.set_look(None, cx)))
            .into_any_element(),
        );
        out
    }
}
