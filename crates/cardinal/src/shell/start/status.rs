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
        let hov = tokens.hover;
        div()
            .id("start-settings")
            .h(px(30.0))
            .px(px(10.0))
            .rounded(px(4.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .cursor_pointer()
            .text_size(px(13.0))
            .hover(move |s| s.bg(hov))
            .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx)))
            .child(ui::icon(IconName::Settings, tokens.text_muted, 15.0))
            .child(div().flex_1().child(tr!("start.settings")))
            .child(ui::kbd(tokens, "Ctrl ,"))
    }
}
