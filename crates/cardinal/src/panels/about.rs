use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, ClipboardItem, Context, FontWeight, IntoElement, KeyDownEvent,
    SharedString, Styled, Window,
};
use gpui_kit_assets::IconName;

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
        self.app_menu = None;
        self.confirm_focus.focus(window, cx);
        if matches!(self.update, crate::update::State::Idle) {
            self.check_updates(false, cx);
        }
        cx.notify();
    }

    /// Hides the about dialog and returns focus to the canvas.
    pub(crate) fn close_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.about = false;
        self.canvas_focus.focus(window, cx);
        cx.notify();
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
                                    .bg(tokens.accent_wash)
                                    .text_color(tokens.accent_text)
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
                    .child(ui::icon(IconName::ExternalLink, tokens.text_muted, 13.0))
                    .on_click(|_, _, cx| cx.open_url(env!("CARGO_PKG_REPOSITORY"))),
            )
    }

    /// Renders the about dialog inside a full-window backdrop that swallows clicks and scrolling, so nothing underneath reacts while it is open.
    pub(crate) fn render_about(&self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let footer = self
            .about_links(tokens, cx)
            .px(px(24.0))
            .pt(px(10.0))
            .pb(px(20.0))
            .child(div().flex_1())
            .child(
                ui::button(tokens, "about-close", tr!("about.close"), Kind::Primary)
                    .h(px(30.0))
                    .px(px(14.0))
                    .on_click(cx.listener(|this, _, window, cx| this.close_about(window, cx))),
            );
        let dialog = div()
            .id("about")
            .track_focus(&self.confirm_focus)
            .w(px(480.0))
            .max_w_full()
            .max_h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .bg(tokens.raised)
            .rounded(px(10.0))
            .border_1()
            .border_color(tokens.hairline_strong)
            .shadow(vec![gpui::BoxShadow {
                color: tokens.shadow,
                offset: gpui::point(px(0.0), px(12.0)),
                blur_radius: px(32.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                cx.stop_propagation();
                if matches!(ev.keystroke.key.as_str(), "escape" | "enter") {
                    this.close_about(window, cx);
                }
            }))
            .child(
                self.about_header(tokens)
                    .px(px(24.0))
                    .pt(px(24.0))
                    .pb(px(18.0)),
            )
            .children(self.about_updates(tokens, cx))
            .child(self.about_details(tokens).mx(px(24.0)).mt(px(14.0)))
            .child(footer);
        div()
            .id("about-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(if tokens.dark {
                gpui::hsla(0.0, 0.0, 0.0, 0.45)
            } else {
                gpui::hsla(220.0 / 360.0, 0.2, 0.2, 0.18)
            })
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| this.close_about(window, cx)))
            .child(dialog)
    }
}
