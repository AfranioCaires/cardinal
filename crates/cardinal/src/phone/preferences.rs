//! The phone's settings: only what a phone needs, the theme, the language, the space the files take, and where the app
//! comes from.

use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, ClickEvent, Context, SharedString, Window};
use gpui_component::tab::{Tab, TabBar};
use gpui_kit_assets::IconName;

use super::home::MARGIN;
use super::look::{self, PhoneText as _, Text};
use super::{Phone, Screen, BAR, TAP};
use crate::theme::tokens::{space, BORDER};
use crate::theme::Tokens;
use crate::themes::{Appearance, Mode};
use crate::ui::{self, ButtonSize, ButtonVariant};

/// What `localStorage` holds for one site in Chrome, Firefox and Safari, in characters of names and text (measured in
/// Chrome 5,242,880); browsers do not say it.
pub(super) const BROWSER_ROOM: f64 = 5.0 * 1024.0 * 1024.0;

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
        self.follow_appearance(window, cx);
    }

    /// Picks the interface language `code`, or the system's when `None`, and saves it.
    fn set_language(
        &mut self,
        code: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings.language = code.map(str::to_string);
        self.settings.save();
        ui::set_language(code.unwrap_or_else(|| cardinal_i18n::system_language()));
        self.search.update(cx, |search, cx| {
            search.set_placeholder(tr!("phone.search"), window, cx);
        });
        self.show(Screen::Settings(Page::Main), false, cx);
    }

    pub(super) fn render_settings(
        &mut self,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = self.tokens;
        let insets = super::insets(window);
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
        .pl(px(space::RELATED))
        .accessibility_label(back_label)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(look::ACTION_GAP))
                .phone_text(Text::Row)
                .child(look::icon(
                    IconName::ChevronLeft,
                    tokens.text,
                    look::Icon::Back,
                ))
                .child(back_label),
        )
        .on_click(
            cx.listener(move |this, _: &ClickEvent, _, cx| this.show(back_to.clone(), false, cx)),
        );
        let body = match page {
            Page::Main => self.render_main(&tokens, cx),
            Page::Language => self.render_languages(&tokens, cx),
            Page::Credits => render_credits(&tokens),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .pt(insets.top)
            .bg(tokens.panel)
            .child(
                div()
                    .h(px(BAR))
                    .flex_none()
                    .px(px(space::INSIDE))
                    .flex()
                    .items_center()
                    .child(back),
            )
            .child(
                div()
                    .id("phone-settings")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .px(px(MARGIN))
                    .pt(px(space::LABEL))
                    .pb(insets.bottom + px(MARGIN))
                    .child(
                        div()
                            .px(px(space::LABEL))
                            .phone_text(Text::Screen)
                            .child(title),
                    )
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
                    Mode::System => "icons/contrast.svg".into(),
                    Mode::Light => IconName::Sun.path(),
                    Mode::Dark => IconName::Moon.path(),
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
                        .gap(px(look::OPTION_GAP))
                        .phone_text(Text::Support)
                        .text_color(color)
                        .child(look::icon_at(&icon, color, look::Icon::Segment))
                        .child(mode.name()),
                )
            }));
        let theme = card(
            tokens,
            vec![div()
                .py(px(space::ROWS))
                .pl(px(MARGIN))
                .pr(px(space::ROWS))
                .flex()
                .flex_col()
                .gap(px(space::ROWS))
                .child(
                    div()
                        .h(px(20.0))
                        .flex()
                        .items_center()
                        .phone_text(Text::Row)
                        .child(tr!("phone.theme")),
                )
                .child(modes)
                .into_any_element()],
        );
        let language = self
            .settings
            .language
            .as_deref()
            .unwrap_or_else(|| cardinal_i18n::system_language());
        let language = card(
            tokens,
            vec![
                row(tokens, "phone-settings-language", tr!("settings.language"))
                    .child(value(tokens, cardinal_i18n::language_name(language)))
                    .child(sign(tokens, IconName::ChevronRight))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.show(Screen::Settings(Page::Language), true, cx)
                    }))
                    .into_any_element(),
            ],
        );
        let used = self.used as f64;
        let (used_label, room) = (megabytes(used), megabytes(BROWSER_ROOM));
        let usage = div()
            .px(px(MARGIN))
            .py(px(look::ACTION_GAP))
            .flex()
            .flex_col()
            .gap(px(space::RELATED + space::ROWS))
            .child(
                div()
                    .h(px(20.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .phone_text(Text::Row)
                    .child(tr!("phone.in_this_browser"))
                    .child(
                        div()
                            .phone_text(Text::Value)
                            .text_color(tokens.text_muted)
                            .child(look::with_values(
                                tr!("phone.storage_used", used = used_label, room = room),
                                &[&used_label, &room],
                            )),
                    ),
            )
            .child(look::meter(
                (used / BROWSER_ROOM) as f32,
                tokens.text,
                tokens.hairline_strong,
            ));
        let count = line(tr!("phone.files")).child(number(tokens, self.docs.len().to_string()));
        let version =
            line(tr!("phone.version")).child(number(tokens, crate::panels::about::VERSION));
        let credits = row(tokens, "phone-settings-credits", tr!("phone.credits"))
            .child(sign(tokens, IconName::ChevronRight))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.show(Screen::Settings(Page::Credits), true, cx)
            }));
        let source = row(tokens, "phone-settings-source", tr!("phone.source_code"))
            .child(sign(tokens, IconName::ExternalLink))
            .on_click(|_, _, cx| cx.open_url(env!("CARGO_PKG_REPOSITORY")));
        vec![
            section(
                tokens,
                tr!("settings.page.appearance"),
                vec![theme, language],
            ),
            section(
                tokens,
                tr!("phone.storage"),
                vec![card(
                    tokens,
                    vec![usage.into_any_element(), count.into_any_element()],
                )],
            ),
            section(
                tokens,
                tr!("settings.page.about"),
                vec![card(
                    tokens,
                    vec![
                        version.into_any_element(),
                        credits.into_any_element(),
                        source.into_any_element(),
                    ],
                )],
            ),
        ]
    }

    fn render_languages(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let chosen = self.settings.language.as_deref();
        let choice = |id: SharedString, label: &str, picked: bool| {
            row(tokens, id, label).when(picked, |row| {
                row.child(look::icon(
                    IconName::Check,
                    tokens.text,
                    look::Icon::Control,
                ))
            })
        };
        let mut rows = vec![choice(
            "phone-language-system".into(),
            tr!("phone.language_system"),
            chosen.is_none(),
        )
        .on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| this.set_language(None, window, cx)),
        )
        .into_any_element()];
        rows.extend(cardinal_i18n::languages().iter().map(|code| {
            let code: &'static str = code;
            choice(
                SharedString::from(format!("phone-language-{code}")),
                cardinal_i18n::language_name(code),
                chosen == Some(code),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.set_language(Some(code), window, cx)
            }))
            .into_any_element()
        }));
        vec![section(tokens, "", vec![card(tokens, rows)])]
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
                    .child(sign(tokens, IconName::ExternalLink))
                    .on_click(move |_, _, cx| cx.open_url(&format!("https://{link}")))
                    .into_any_element()
                })
                .collect();
            section(tokens, title, vec![card(tokens, rows)])
        })
        .collect()
}

/// A group of cards under `title`, when it has one.
fn section(tokens: &Tokens, title: &str, cards: Vec<AnyElement>) -> AnyElement {
    div()
        .mt(px(space::SECTIONS))
        .when(!title.is_empty(), |section| {
            section.child(
                div()
                    .px(px(space::LABEL))
                    .mb(px(space::RELATED))
                    .phone_text(Text::Label)
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(title.to_string())),
            )
        })
        .child(div().flex().flex_col().gap(px(space::ROWS)).children(cards))
        .into_any_element()
}

/// Rows on one raised surface, with a line between them.
fn card(tokens: &Tokens, rows: Vec<AnyElement>) -> AnyElement {
    div()
        .relative()
        .rounded(ui::radius(ui::Component::Menu))
        .bg(tokens.raised)
        .overflow_hidden()
        .children(rows.into_iter().enumerate().map(|(i, row)| {
            div().relative().child(row).when(i > 0, |row| {
                row.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(BORDER))
                        .bg(tokens.hairline),
                )
            })
        }))
        // The edge and the lines are drawn over the rows, so they take no room from them.
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(ui::radius(ui::Component::Menu))
                .border_1()
                .border_color(tokens.hairline),
        )
        .into_any_element()
}

/// The layout of a row with `label` on the left; its value and sign go after it.
fn line(label: &str) -> gpui::Div {
    div()
        .h(px(look::ROW))
        .pl(px(MARGIN))
        .pr(px(space::ROWS))
        .flex()
        .items_center()
        .gap(px(space::RELATED))
        .phone_text(Text::Row)
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .child(SharedString::from(label.to_string())),
        )
}

/// A [`line`] that can be tapped.
fn row(tokens: &Tokens, id: impl Into<gpui::ElementId>, label: &str) -> gpui::Stateful<gpui::Div> {
    let pressed = tokens.hover;
    line(label).id(id).active(move |row| row.bg(pressed))
}

/// The value a row shows, muted.
fn value(tokens: &Tokens, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .flex_none()
        .phone_text(Text::Value)
        .text_color(tokens.text_muted)
        .child(text.into())
}

/// A [`value`] that is a number.
fn number(tokens: &Tokens, text: impl Into<SharedString>) -> gpui::Div {
    value(tokens, text).font_family(crate::theme::MONO_FONT)
}

/// The sign at the end of a row of what a tap on it does.
fn sign(tokens: &Tokens, name: IconName) -> impl IntoElement {
    look::icon(name, tokens.text_faint, look::Icon::Control)
}

/// `size`, in characters as the browser counts its room, in kilobytes below a megabyte and in megabytes with one
/// decimal above, with the language's decimal mark.
pub(super) fn megabytes(size: f64) -> String {
    const MEGABYTE: f64 = 1024.0 * 1024.0;
    if size < MEGABYTE {
        return format!("{} KB", (size / 1024.0).ceil());
    }
    format!("{:.1} MB", size / MEGABYTE).replace('.', tr!("phone.decimal_mark"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_in_megabytes() {
        let _language = crate::shell::modal::tests::english();
        assert_eq!(megabytes(0.0), "0 KB");
        assert_eq!(megabytes(20_000.0), "20 KB");
        assert_eq!(megabytes(5.0 * 1024.0 * 1024.0), "5.0 MB");
    }
}
