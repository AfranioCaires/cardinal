//! The "About Cardinal" dialog and the version string it copies.
//!
//! The dialog is a modal overlay driven by `Workspace::about`; it takes keyboard focus through `confirm_focus` and returns it to the canvas on close.
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, ClipboardItem, Context, FontWeight, IntoElement, KeyDownEvent,
    SharedString, Styled, Window,
};

use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// Product name shown in the title bar, the about dialog and [`version_line`].
pub const NAME: &str = "Cardinal";
/// Crate version from `Cargo.toml`, resolved at compile time.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(target_family = "wasm")]
const PLATFORM: &str = "Web";
#[cfg(target_os = "windows")]
const PLATFORM: &str = "Windows";
#[cfg(target_os = "macos")]
const PLATFORM: &str = "macOS";
#[cfg(not(any(target_family = "wasm", target_os = "windows", target_os = "macos")))]
const PLATFORM: &str = "Linux";

fn platform() -> &'static str {
    PLATFORM
}

/// One-line build description, such as `Cardinal 0.3.0 · Windows · x86_64`, for bug reports.
/// The platform label is chosen at compile time and the architecture comes from `std::env::consts::ARCH`.
pub fn version_line() -> String {
    format!(
        "{NAME} {VERSION} · {} · {}",
        platform(),
        std::env::consts::ARCH
    )
}

impl Workspace {
    /// Shows the about dialog, closes the rail menu and moves focus into the dialog.
    pub(crate) fn open_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.about = true;
        self.rail_menu = None;
        self.confirm_focus.focus(window, cx);
        cx.notify();
    }

    /// Hides the about dialog and returns focus to the canvas.
    pub(crate) fn close_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.about = false;
        self.canvas_focus.focus(window, cx);
        cx.notify();
    }

    /// Renders the about dialog inside a full-window backdrop that swallows clicks and scrolling, so nothing underneath reacts while it is open.
    pub(crate) fn render_about(&self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |label: &'static str, value: String| {
            div()
                .flex()
                .gap(px(12.0))
                .text_size(px(12.5))
                .child(
                    div()
                        .w(px(84.0))
                        .flex_none()
                        .text_color(t.text_muted)
                        .child(label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_color(t.text)
                        .child(SharedString::from(value)),
                )
        };
        let dialog = div()
            .id("about")
            .track_focus(&self.confirm_focus)
            .w(px(400.0))
            .flex()
            .flex_col()
            .bg(t.raised)
            .rounded(px(10.0))
            .border_1()
            .border_color(t.hairline_strong)
            .shadow(vec![gpui::BoxShadow {
                color: t.shadow,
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
                div()
                    .px(px(24.0))
                    .pt(px(28.0))
                    .pb(px(20.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.0))
                    .child(crate::shell::titlebar::brand_mark_sized(t, 34.0))
                    .child(
                        div()
                            .pt(px(6.0))
                            .text_size(px(20.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text)
                            .child(NAME),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .bg(t.accent_wash)
                            .text_color(t.accent_text)
                            .text_size(px(12.0))
                            .font_family(crate::theme::MONO_FONT)
                            .child(SharedString::from(tr!("about.version", version = VERSION))),
                    )
                    .child(
                        div()
                            .pt(px(4.0))
                            .text_center()
                            .text_size(px(13.0))
                            .text_color(t.text_muted)
                            .child(tr!("about.tagline")),
                    ),
            )
            .child(
                div()
                    .mx(px(24.0))
                    .py(px(14.0))
                    .border_t_1()
                    .border_color(t.hairline)
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(row(
                        tr!("about.platform"),
                        format!("{} · {}", platform(), std::env::consts::ARCH),
                    ))
                    .child(row(tr!("about.opens"), tr!("about.opens_value").into()))
                    .child(row(tr!("about.license"), tr!("about.license_value").into())),
            )
            .child(
                div()
                    .px(px(24.0))
                    .pb(px(20.0))
                    .pt(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        ui::button(t, "about-copy", tr!("about.copy_version"), Kind::Quiet)
                            .h(px(30.0))
                            .px(px(12.0))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(version_line()));
                                this.say(tr!("about.version_copied"), crate::workspace::Tone::Ok);
                                cx.notify();
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        ui::button(t, "about-close", tr!("about.close"), Kind::Primary)
                            .h(px(30.0))
                            .px(px(14.0))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.close_about(window, cx)),
                            ),
                    ),
            );
        div()
            .id("about-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(if t.dark {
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

#[cfg(test)]
mod tests {
    #[test]
    fn version_line_names_the_app_and_version() {
        let v = super::version_line();
        assert!(v.starts_with("Cardinal "));
        assert!(v.contains(super::VERSION));
    }
}
