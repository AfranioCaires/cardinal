use super::*;
use cardinal_i18n::tr;

use cardinal_core::{layout, Element};
use gpui::{div, px, AnyElement, Context, ParentElement, SharedString, Styled};
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

impl Workspace {
    /// The turn of a shape that can turn: its angle, quarter turns either way and straightening.
    pub(super) fn section_rotation(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !layout::turns(element) {
            return Vec::new();
        }
        let upright = element.rotation == 0.0;
        let tool = |id: &'static str, icon: IconName, tip: &'static str, enabled: bool| {
            ui::icon_button_if(tokens, id, icon, false, enabled)
                .size(px(26.0))
                .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip).build(w, cx))
        };
        let controls = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(
                div()
                    .min_w(px(48.0))
                    .text_size(px(13.0))
                    .text_color(tokens.text)
                    .child(SharedString::from(format!(
                        "{}°",
                        element.rotation.round() as i32
                    ))),
            )
            .child(
                tool(
                    "turn-left",
                    IconName::RotateCcw,
                    tr!("inspector.rotation_tip_left"),
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| this.rotate_selection(Some(-90.0), cx))),
            )
            .child(
                tool(
                    "turn-right",
                    IconName::RotateCw,
                    tr!("inspector.rotation_tip_right"),
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| this.rotate_selection(Some(90.0), cx))),
            )
            .child(
                tool(
                    "turn-reset",
                    IconName::RotateCcwSquare,
                    tr!("inspector.rotation_reset"),
                    !upright,
                )
                .when(!upright, |b| {
                    b.on_click(cx.listener(|this, _, _, cx| this.rotate_selection(None, cx)))
                }),
            );
        vec![row(tokens, tr!("inspector.rotation"), controls)]
    }
}
