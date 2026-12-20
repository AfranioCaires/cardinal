use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, ClipboardItem, Context, IntoElement, SharedString, Styled, Window,
};
use gpui_kit_assets::IconName;

use crate::theme::tokens::{inset, space};
use crate::theme::Tokens;
use crate::ui::{self, Component, Control, Kind, Region, TextRole, TextRoleExt as _};
use crate::workspace::Workspace;

/// The release notes: the status bar notice, its popover and the history.
pub mod notes;
/// The update panel: checking, downloading and installing a new release.
mod updates;

/// Side of the square that holds the app mark, in pixels.
const MARK_BOX: f32 = 56.0;
/// Size of the app mark inside its square, in pixels.
const MARK_SIZE: f32 = 30.0;
/// Width of the label column of the details, in pixels.
const LABEL_WIDTH: f32 = 96.0;

/// Product name shown in the title bar, the About page of the settings and [`version_line`].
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
    /// Opens the settings on the About page. The first time it opens in a session it also looks for a new release.
    pub(crate) fn open_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_settings_page(crate::panels::settings::Page::About, cx);
        self.open_settings(window, cx);
        if matches!(self.update, crate::update::State::Idle) {
            self.check_updates(false, cx);
        }
    }

    /// The app mark, name, version and tagline.
    pub(crate) fn about_header(&self, tokens: &Tokens) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(px(space::GROUPS))
            .child(
                div()
                    .size(px(MARK_BOX))
                    .flex_none()
                    .rounded(ui::radius(Component::Control))
                    .bg(tokens.panel)
                    .border_1()
                    .border_color(tokens.hairline)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::shell::titlebar::brand_mark_sized(tokens, MARK_SIZE)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(space::TIGHT))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::RELATED))
                            .child(div().text_role(TextRole::Heading).child(NAME))
                            .child(
                                div()
                                    .h(ui::height(Control::Chip))
                                    .flex()
                                    .items_center()
                                    .px(px(inset::CONTROL))
                                    .rounded(ui::radius(Component::Chip))
                                    .bg(tokens.recessed)
                                    .text_color(tokens.text_muted)
                                    .text_role(TextRole::Chip)
                                    .child(SharedString::from(VERSION)),
                            ),
                    )
                    .child(
                        div()
                            .text_role(TextRole::Body)
                            .text_color(tokens.text_muted)
                            .child(tr!("about.tagline")),
                    ),
            )
    }

    /// Platform and license, one labelled row each.
    pub(crate) fn about_details(&self, tokens: &Tokens) -> gpui::Div {
        let row = |label: &'static str, value: String| {
            div()
                .py(px(inset::CONTROL))
                .flex()
                .gap(px(space::ROWS))
                .text_role(TextRole::Body)
                .border_t_1()
                .border_color(tokens.hairline)
                .child(
                    div()
                        .w(px(LABEL_WIDTH))
                        .flex_none()
                        .text_color(tokens.text_muted)
                        .child(label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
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
            .gap(px(space::RELATED))
            .child(
                ui::dialog::action(tokens, "about-copy", tr!("about.copy_version"), Kind::Quiet)
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(version_line()));
                        this.say(
                            crate::workspace::said!(tr!("about.version_copied")),
                            crate::workspace::Tone::Ok,
                        );
                        cx.notify();
                    })),
            )
            .child(
                ui::dialog::action(tokens, "about-site", tr!("about.project_page"), Kind::Quiet)
                    .child(ui::glyph(IconName::ExternalLink, Region::Indicator))
                    .on_click(|_, _, cx| cx.open_url(env!("CARGO_PKG_REPOSITORY"))),
            )
    }
}
