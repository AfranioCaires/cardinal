use crate::theme::tokens::{inset, space};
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
            .h(ui::height(ui::Control::ListRow))
            .rounded(ui::radius(ui::Component::ListRow))
            .when(narrow, |d| d.w(px(36.0)).tooltip(tr!("start.settings")))
            .when(!narrow, |d| d.w_full().px(px(inset::CONTROL)))
            .text_size(ui::text_size(ui::TextRole::Body))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(tokens.text_muted)
            .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx)))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(space::INSIDE))
                    .child(ui::icon_sized(
                        IconName::Settings,
                        tokens.text_muted,
                        ui::Region::Card,
                    ))
                    .when(!narrow, |d| d.child(tr!("start.settings"))),
            )
    }
}
