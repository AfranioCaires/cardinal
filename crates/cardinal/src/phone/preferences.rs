//! The phone's settings: only what a phone needs, the theme, the language, the space the files take, and where the app
//! comes from.

use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, ClickEvent, Context, FontWeight, SharedString, Window,
};
use gpui_component::tab::{Tab, TabBar};
use gpui_kit_assets::IconName;

use super::home::MARGIN;
use super::{files, Phone, Screen, TAP};
use crate::theme::tokens::{space, Control, TextRole};
use crate::theme::Tokens;
use crate::themes::{Appearance, Mode};
use crate::ui::{self, ButtonSize, ButtonVariant, Face as _};

/// What `localStorage` holds for one site in every major browser, in bytes; browsers do not say.
const BROWSER_ROOM: f64 = 5.0 * 1024.0 * 1024.0;

/// A page of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page {
    Main,
    Language,
    Credits,
}

/// The modes in the order the settings show them.
const MODES: [Mode; 3] = [Mode::System, Mode::Light, Mode::Dark];

impl Phone {
    /// Picks the colour mode `mode`, saves it and repaints the app in it.
    fn set_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        let appearance = Appearance {
            mode,
            ..Appearance::from_settings(&self.settings)
        };
        appearance.save(&mut self.settings);
        self.settings.save();
        self.tokens = appearance.resolve_with(
            crate::workspace::os_dark(window),
            &self.settings.accessibility,
        );
        crate::theme::apply(&self.tokens, &self.settings.accessibility, cx);
        cx.notify();
    }

    /// Picks the interface language `code`, or the system's when `None`, and saves it.
    fn set_language(&mut self, code: Option<&'static str>, cx: &mut Context<Self>) {
        self.settings.language = code.map(str::to_string);
        self.settings.save();
        ui::set_language(code.unwrap_or_else(|| cardinal_i18n::system_language()));
        self.show(Screen::Settings(Page::Main), false, cx);
    }

    pub(super) fn render_settings(
        &mut self,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = self.tokens;
        let insets = window.insets().effective();
        let (back_to, back_label, title) = match page {
            Page::Main => (Screen::Home, tr!("phone.files"), tr!("phone.settings")),
            Page::Language => (
                Screen::Settings(Page::Main),
                tr!("phone.settings"),
                tr!("settings.language"),
            ),
            Page::Credits => (
                Screen::Settings(Page::Main),
                tr!("phone.settings"),
                tr!("phone.credits"),
            ),
        };
        let back = ui::control(
            "phone-settings-back",
            ButtonVariant::Ghost,
            ButtonSize::Default,
        )
        .h(px(TAP))
        .icon_caption(IconName::ChevronLeft, back_label)
        .on_click(
            cx.listener(move |this, _: &ClickEvent, _, cx| this.show(back_to.clone(), false, cx)),
        );
        let body = match page {
            Page::Main => self.render_main(&tokens, cx),
            Page::Language => self.render_languages(&tokens, cx),
            Page::Credits => render_credits(&tokens),
        };
        div()
            .id("phone-settings")
            .size_full()
            .overflow_y_scroll()
            .pt(insets.top)
            .pb(insets.bottom + px(MARGIN))
            .bg(tokens.chrome)
            .child(div().px(px(MARGIN - space::INSIDE)).flex().child(back))
            .child(
                div()
                    .px(px(MARGIN))
                    .pt(px(space::RELATED))
                    .pb(px(space::GROUPS))
                    .text_size(ui::text_size(TextRole::Heading))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .px(px(MARGIN))
                    .flex()
                    .flex_col()
                    .gap(px(space::SECTIONS))
                    .children(body),
            )
            .into_any_element()
    }

    fn render_main(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mode = Appearance::from_settings(&self.settings).mode;
        let selected = MODES.iter().position(|m| *m == mode).unwrap_or(0);
        let modes = TabBar::new("phone-theme")
            .segmented()
            .w_full()
            .selected_index(selected)
            .on_click(cx.listener(|this, index: &usize, window, cx| {
                if let Some(mode) = MODES.get(*index) {
                    this.set_mode(*mode, window, cx);
                }
            }))
            .children(MODES.iter().enumerate().map(|(i, mode)| {
                let icon = match mode {
                    Mode::System => IconName::AppWindow,
                    Mode::Light => IconName::Sun,
                    Mode::Dark => IconName::Moon,
                };
                let color = if i == selected {
                    tokens.text
                } else {
                    tokens.text_muted
                };
                // The kit's segment shows either an icon or a label, so both go in as its content.
                Tab::new().flex_1().child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(space::INSIDE))
                        .text_size(ui::text_size(TextRole::Body))
                        .text_color(color)
                        .child(ui::icon_sized(icon, color, ui::Region::Rail))
                        .child(mode.name()),
                )
            }));
        let theme = div()
            .p(px(space::ROWS))
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(
                div()
                    .text_size(ui::text_size(TextRole::Body))
                    .child(tr!("phone.theme")),
            )
            .child(modes);
        let language = self
            .settings
            .language
            .as_deref()
            .map_or(tr!("phone.language_system"), cardinal_i18n::language_name);
        let language = row(tokens, "phone-settings-language", tr!("settings.language"))
            .child(value(tokens, language))
            .child(ui::icon_sized(
                IconName::ChevronRight,
                tokens.text_muted,
                ui::Region::ListRow,
            ))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.show(Screen::Settings(Page::Language), true, cx)
            }));
        let used = files::used_bytes() as f64;
        let share = (used / BROWSER_ROOM).clamp(0.0, 1.0) as f32;
        let usage = div()
            .p(px(space::ROWS))
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(ui::text_size(TextRole::Body))
                    .child(tr!("phone.in_this_browser"))
                    .child(value(
                        tokens,
                        tr!(
                            "phone.storage_used",
                            used = megabytes(used),
                            room = megabytes(BROWSER_ROOM)
                        ),
                    )),
            )
            .child(
                div()
                    .h(px(4.0))
                    .w_full()
                    .rounded_full()
                    .bg(tokens.hairline)
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(share))
                            .rounded_full()
                            .bg(tokens.text),
                    ),
            );
        let count = div()
            .h(ui::height(Control::TouchRow))
            .px(px(space::ROWS))
            .flex()
            .items_center()
            .justify_between()
            .text_size(ui::text_size(TextRole::Body))
            .child(tr!("phone.files"))
            .child(value(tokens, self.docs.len().to_string()));
        let version = div()
            .h(ui::height(Control::TouchRow))
            .px(px(space::ROWS))
            .flex()
            .items_center()
            .justify_between()
            .text_size(ui::text_size(TextRole::Body))
            .child(tr!("phone.version"))
            .child(
                div()
                    .font_family(crate::theme::MONO_FONT)
                    .text_color(tokens.text_muted)
                    .child(env!("CARGO_PKG_VERSION")),
            );
        let credits = row(tokens, "phone-settings-credits", tr!("phone.credits"))
            .child(ui::icon_sized(
                IconName::ChevronRight,
                tokens.text_muted,
                ui::Region::ListRow,
            ))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.show(Screen::Settings(Page::Credits), true, cx)
            }));
        let source = row(tokens, "phone-settings-source", tr!("phone.source_code"))
            .child(ui::icon_sized(
                IconName::ExternalLink,
                tokens.text_muted,
                ui::Region::ListRow,
            ))
            .on_click(|_, _, cx| cx.open_url(env!("CARGO_PKG_REPOSITORY")));
        vec![
            section(
                tokens,
                tr!("settings.page.appearance"),
                vec![theme.into_any_element(), language.into_any_element()],
            ),
            section(
                tokens,
                tr!("phone.storage"),
                vec![usage.into_any_element(), count.into_any_element()],
            ),
            section(
                tokens,
                tr!("settings.page.about"),
                vec![
                    version.into_any_element(),
                    credits.into_any_element(),
                    source.into_any_element(),
                ],
            ),
        ]
    }

    fn render_languages(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let chosen = self.settings.language.as_deref();
        let choice = |id: SharedString, label: &str, picked: bool| {
            row(tokens, id, label).when(picked, |row| {
                row.child(ui::icon_sized(
                    IconName::Check,
                    tokens.text,
                    ui::Region::ListRow,
                ))
            })
        };
        let mut rows = vec![choice(
            "phone-language-system".into(),
            tr!("phone.language_system"),
            chosen.is_none(),
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.set_language(None, cx)))
        .into_any_element()];
        rows.extend(cardinal_i18n::languages().iter().map(|code| {
            let code: &'static str = code;
            choice(
                SharedString::from(format!("phone-language-{code}")),
                cardinal_i18n::language_name(code),
                chosen == Some(code),
            )
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.set_language(Some(code), cx)),
            )
            .into_any_element()
        }));
        vec![section(tokens, "", rows)]
    }
}

/// The credits of the fonts, icons and libraries the app ships, each opening its home page.
fn render_credits(tokens: &Tokens) -> Vec<AnyElement> {
    crate::panels::settings::credits::groups()
        .into_iter()
        .map(|(title, credits)| {
            let rows = credits
                .iter()
                .map(|credit| {
                    let link = credit.link;
                    row(
                        tokens,
                        SharedString::from(format!("phone-credit-{}", credit.name)),
                        credit.name,
                    )
                    .child(value(tokens, credit.license))
                    .child(ui::icon_sized(
                        IconName::ExternalLink,
                        tokens.text_muted,
                        ui::Region::ListRow,
                    ))
                    .on_click(move |_, _, cx| cx.open_url(&format!("https://{link}")))
                    .into_any_element()
                })
                .collect();
            section(tokens, title, rows)
        })
        .collect()
}

/// A group of rows in one card, under `title` when it has one.
fn section(tokens: &Tokens, title: &str, rows: Vec<AnyElement>) -> AnyElement {
    let count = rows.len();
    div()
        .flex()
        .flex_col()
        .gap(px(space::INSIDE))
        .when(!title.is_empty(), |section| {
            section.child(
                div()
                    .px(px(space::LABEL))
                    .text_size(ui::text_size(TextRole::Label))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(title.to_string())),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(ui::radius(ui::Component::Dialog))
                .border_1()
                .border_color(tokens.hairline)
                .bg(tokens.sheet)
                .overflow_hidden()
                .children(rows.into_iter().enumerate().map(|(i, row)| {
                    div()
                        .when(i + 1 < count, |row| {
                            row.border_b_1().border_color(tokens.hairline)
                        })
                        .child(row)
                })),
        )
        .into_any_element()
}

/// A row that can be tapped, with `label` on the left; its value and sign go after it.
fn row(tokens: &Tokens, id: impl Into<gpui::ElementId>, label: &str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(ui::height(Control::TouchRow))
        .px(px(space::ROWS))
        .flex()
        .items_center()
        .gap(px(space::RELATED))
        .text_size(ui::text_size(TextRole::Body))
        .active(|row| row.bg(tokens.hover))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(SharedString::from(label.to_string())),
        )
}

/// The value a row shows, muted.
fn value(tokens: &Tokens, text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .flex_none()
        .text_color(tokens.text_muted)
        .child(text.into())
}

/// `bytes` in kilobytes below a megabyte and in megabytes with one decimal above, with the language's decimal mark.
fn megabytes(bytes: f64) -> String {
    const MEGABYTE: f64 = 1024.0 * 1024.0;
    if bytes < MEGABYTE {
        return format!("{} KB", (bytes / 1024.0).ceil());
    }
    format!("{:.1} MB", bytes / MEGABYTE).replace('.', tr!("phone.decimal_mark"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_in_megabytes() {
        cardinal_i18n::set_language("en");
        assert_eq!(megabytes(0.0), "0 KB");
        assert_eq!(megabytes(20_000.0), "20 KB");
        assert_eq!(megabytes(5.0 * 1024.0 * 1024.0), "5.0 MB");
    }
}
