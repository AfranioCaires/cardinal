use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, ClipboardItem, Context, FontWeight, IntoElement, SharedString, Styled,
    Window,
};
use gpui_kit_assets::IconName;

use crate::shell::modal::Modal;
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// The update panel: checking, downloading and installing a new release.
mod updates;

/// Product name shown in the title bar, the about dialog and [`version_line`].
pub const NAME: &str = "Cardinal";
/// The version of this build: the one CI stamps on releases, else the workspace's.
pub const VERSION: &str = match option_env!("CARDINAL_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

#[cfg(target_family = "wasm")]
const PLATFORM: &str = "Web";
#[cfg(target_os = "windows")]
const PLATFORM: &str = "Windows";
#[cfg(target_os = "macos")]
const PLATFORM: &str = "macOS";
#[cfg(not(any(target_family = "wasm", target_os = "windows", target_os = "macos")))]
const PLATFORM: &str = "Linux";

/// One-line build description, such as `Cardinal 0.3.0 · Windows · x86_64`, for bug reports.
/// The platform label is chosen at compile time and the architecture comes from `std::env::consts::ARCH`.
pub fn version_line() -> String {
    format!("{NAME} {VERSION} · {PLATFORM} · {}", std::env::consts::ARCH)
}

impl Workspace {
    /// Shows the about dialog, closes the rail menu and moves focus into the dialog.
    /// The first time it opens in a session it also looks for a new release.
    pub(crate) fn open_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.about = true;
        self.close_app_menu(window, cx);
        self.open_modal(Modal::About, window, cx);
        if matches!(self.update, crate::update::State::Idle) {
            self.check_updates(false, cx);
        }
        cx.notify();
    }

    /// Hides the about dialog.
    pub(crate) fn close_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_modal(Modal::About, window, cx);
    }

    /// The app mark, name, version and tagline.
    pub(crate) fn about_header(&self, tokens: &Tokens) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(px(16.0))
            .child(
                div()
                    .size(px(56.0))
                    .flex_none()
                    .rounded(px(12.0))
                    .bg(tokens.panel)
                    .border_1()
                    .border_color(tokens.hairline)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::shell::titlebar::brand_mark_sized(tokens, 30.0)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(28.0))
                                    .font_family(crate::theme::DISPLAY_FONT)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(NAME),
                            )
                            .child(
                                div()
                                    .px(px(7.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .bg(tokens.recessed)
                                    .text_color(tokens.text_muted)
                                    .text_size(px(11.5))
                                    .font_family(crate::theme::MONO_FONT)
                                    .child(SharedString::from(VERSION)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(tokens.text_muted)
                            .child(tr!("about.tagline")),
                    ),
            )
    }

    /// Platform and license, one labelled row each.
    pub(crate) fn about_details(&self, tokens: &Tokens) -> gpui::Div {
        let row = |label: &'static str, value: String| {
            div()
                .py(px(8.0))
                .flex()
                .gap(px(12.0))
                .text_size(px(12.5))
                .border_t_1()
                .border_color(tokens.hairline)
                .child(
                    div()
                        .w(px(96.0))
                        .flex_none()
                        .text_color(tokens.text_muted)
                        .child(label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_color(tokens.text)
                        .child(SharedString::from(value)),
                )
        };
        div()
            .flex()
            .flex_col()
            .child(row(
                tr!("about.platform"),
                format!("{PLATFORM} · {}", std::env::consts::ARCH),
            ))
            .child(row(tr!("about.license"), tr!("about.license_value").into()))
    }

    /// The update card, left out on the web where there is nothing to install.
    pub(crate) fn about_updates(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if cfg!(target_family = "wasm") {
            return None;
        }
        Some(self.render_update_panel(tokens, cx).into_any_element())
    }

    /// Buttons to copy the version line and to open the project page.
    pub(crate) fn about_links(&self, tokens: &Tokens, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                ui::button(tokens, "about-copy", tr!("about.copy_version"), Kind::Quiet)
                    .h(px(30.0))
                    .px(px(12.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(version_line()));
                        this.say(tr!("about.version_copied"), crate::workspace::Tone::Ok);
                        cx.notify();
                    })),
            )
            .child(
                ui::button(tokens, "about-site", tr!("about.project_page"), Kind::Quiet)
                    .h(px(30.0))
                    .px(px(12.0))
                    .gap(px(6.0))
                    .child(ui::icon_sized(
                        IconName::ExternalLink,
                        tokens.text_muted,
                        ui::IconSize::Inline,
                    ))
                    .on_click(|_, _, cx| cx.open_url(env!("CARGO_PKG_REPOSITORY"))),
            )
    }

    /// The content of the about dialog: header, update card, details and the links with the close button.
    pub(crate) fn about_body(&self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let footer = self
            .about_links(tokens, cx)
            .px(px(24.0))
            .pt(px(10.0))
            .pb(px(20.0))
            .child(div().flex_1())
            .child(
                ui::dialog_button(tokens, "about-close", tr!("about.close"), Kind::Primary)
                    .on_click(cx.listener(|this, _, window, cx| this.close_about(window, cx))),
            );
        div()
            .flex()
            .flex_col()
            .child(
                self.about_header(tokens)
                    .px(px(24.0))
                    .pt(px(24.0))
                    .pb(px(18.0)),
            )
            .children(self.about_updates(tokens, cx))
            .child(self.about_details(tokens).mx(px(24.0)).mt(px(14.0)))
            .child(footer)
    }
}
