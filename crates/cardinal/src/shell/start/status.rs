use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, Context, IntoElement, ParentElement, Styled};
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

impl Workspace {
    /// The settings shortcut at the foot of the start screen sidebar.
    pub(super) fn render_start_footer(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let narrow = self.narrow.get();
        ui::plain_button("start-settings")
            .h(px(32.0))
            .rounded(px(7.0))
            .when(narrow, |d| d.w(px(36.0)).tooltip(tr!("start.settings")))
            .when(!narrow, |d| d.w_full().px(px(10.0)))
            .text_size(px(13.0))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(tokens.text_muted)
            .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx)))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(ui::icon_sized(
                        IconName::Settings,
                        tokens.text_muted,
                        ui::IconSize::Panel,
                    ))
                    .when(!narrow, |d| d.child(tr!("start.settings"))),
            )
    }
}
