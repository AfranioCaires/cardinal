use crate::theme::tokens::{inset, space};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, Context, IntoElement, ParentElement, Styled};
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

impl Workspace {
    /// The foot of the start screen sidebar: the theme switch and the settings shortcut, as rows of the sidebar.
    pub(super) fn render_start_footer(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (theme_icon, theme_label) = if self.theme.tokens.dark {
            (IconName::Sun, tr!("start.theme_light"))
        } else {
            (IconName::Moon, tr!("start.theme_dark"))
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(space::TIGHT))
            .child(
                self.start_footer_row(tokens, "start-theme", theme_icon, theme_label)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_theme(window, cx))),
            )
            .child(
                self.start_footer_row(
                    tokens,
                    "start-settings",
                    IconName::Settings,
                    tr!("start.settings"),
                )
                .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx))),
            )
    }

    /// One row at the foot of the start sidebar; narrow, only its icon with the label as a tooltip.
    fn start_footer_row(
        &self,
        tokens: &Tokens,
        id: &'static str,
        icon: IconName,
        label: &'static str,
    ) -> gpui_component::button::Button {
        let narrow = self.narrow.get();
        ui::plain_button(id)
            .h(ui::height(ui::Control::ListRow))
            .rounded(ui::radius(ui::Component::ListRow))
            .when(narrow, |d| d.w(px(36.0)).tooltip(label))
            .when(!narrow, |d| d.w_full().px(px(inset::CONTROL)))
            .text_size(ui::text_size(ui::TextRole::Body))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(tokens.text_muted)
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(space::INSIDE))
                    .child(ui::icon_sized(icon, tokens.text_muted, ui::Region::Card))
                    .when(!narrow, |d| d.child(label)),
            )
    }
}
