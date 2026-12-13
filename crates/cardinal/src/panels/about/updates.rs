use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, IntoElement, SharedString, Styled};
use gpui_kit_assets::IconName;

use crate::theme::tokens::{SPACE_10, SPACE_12, SPACE_24};
use crate::theme::Tokens;
use crate::ui::{self, Component, Control, IconSize, Kind, TextRole, TextRoleExt as _};
use crate::update::State;
use crate::workspace::Workspace;

/// Height of the download progress bar, in pixels.
const PROGRESS_HEIGHT: f32 = 4.0;

/// Bytes as megabytes with one decimal, such as `14.2`.
fn mb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1_048_576.0)
}

impl Workspace {
    /// The update card of the about dialog: an icon, what is going on and the next step.
    pub(super) fn render_update_panel(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (icon, color, title, detail): (IconName, _, String, Option<String>) = match &self.update
        {
            State::Idle => (
                IconName::RefreshCw,
                tokens.text_muted,
                tr!("about.update.idle").into(),
                None,
            ),
            State::Checking => (
                IconName::RefreshCw,
                tokens.text_muted,
                tr!("about.update.checking").into(),
                None,
            ),
            State::Current => (
                IconName::CircleCheck,
                tokens.success,
                tr!("about.update.current").into(),
                None,
            ),
            State::Available(release) => (
                IconName::Download,
                tokens.accent_text,
                tr!("about.update.available", version = release.version),
                Some(tr!("about.update.size", size = mb(release.size))),
            ),
            State::Downloading { release, done } => (
                IconName::Download,
                tokens.accent_text,
                tr!("about.update.downloading", version = release.version),
                Some(tr!(
                    "about.update.progress",
                    done = mb(*done),
                    total = mb(release.size)
                )),
            ),
            State::Ready { release, .. } => (
                IconName::CircleCheck,
                tokens.accent_text,
                tr!("about.update.ready", version = release.version),
                Some(tr!("about.update.ready_detail").into()),
            ),
            State::Failed(error) => (
                IconName::Info,
                tokens.danger,
                tr!("about.update.failed").into(),
                Some(error.clone()),
            ),
        };
        let action: Option<AnyElement> = match &self.update {
            State::Idle | State::Current | State::Failed(_) => Some(
                ui::button(
                    tokens,
                    "update-check",
                    tr!("about.update.check"),
                    Kind::Quiet,
                )
                .h(ui::height(Control::Button))
                .px(px(SPACE_12))
                .on_click(cx.listener(|this, _, _, cx| this.check_updates(true, cx)))
                .into_any_element(),
            ),
            State::Available(_) => Some(
                ui::button(
                    tokens,
                    "update-download",
                    tr!("about.update.download"),
                    Kind::Primary,
                )
                .h(ui::height(Control::Button))
                .px(px(SPACE_12))
                .on_click(cx.listener(|this, _, _, cx| this.download_update(cx)))
                .into_any_element(),
            ),
            State::Ready { .. } => Some(
                ui::button(
                    tokens,
                    "update-install",
                    tr!("about.update.install"),
                    Kind::Primary,
                )
                .h(ui::height(Control::Button))
                .px(px(SPACE_12))
                .on_click(cx.listener(|this, _, window, cx| this.install_update(window, cx)))
                .into_any_element(),
            ),
            State::Checking | State::Downloading { .. } => None,
        };
        let progress = match &self.update {
            State::Downloading { release, done } => {
                Some((*done as f32 / release.size.max(1) as f32).clamp(0.0, 1.0))
            }
            _ => None,
        };
        div()
            .mx(px(SPACE_24))
            .p(px(SPACE_12))
            .rounded(ui::radius(Component::Control))
            .bg(tokens.panel)
            .border_1()
            .border_color(tokens.hairline)
            .flex()
            .flex_col()
            .gap(px(SPACE_10))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_10))
                    .child(ui::icon_sized(icon, color, IconSize::Panel))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_role(TextRole::Body)
                                    .child(SharedString::from(title)),
                            )
                            .children(detail.map(|d| {
                                div()
                                    .text_role(TextRole::Label)
                                    .text_color(tokens.text_muted)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(SharedString::from(d))
                            })),
                    )
                    .children(action),
            )
            .children(progress.map(|f| {
                div()
                    .h(px(PROGRESS_HEIGHT))
                    .w_full()
                    .rounded(px(PROGRESS_HEIGHT / 2.0))
                    .bg(tokens.hairline)
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(f))
                            .rounded(px(PROGRESS_HEIGHT / 2.0))
                            .bg(tokens.accent),
                    )
            }))
    }
}
