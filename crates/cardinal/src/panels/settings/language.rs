use crate::theme::tokens::{SPACE_10, SPACE_4, SPACE_8};
use cardinal_core::text::fold;
use cardinal_i18n::{language, language_label, language_name, tr};
use gpui::{
    div, prelude::*, px, AnyElement, Context, Div, FontWeight, IntoElement, SharedString, Styled,
};
use gpui_component::scroll::Scrollbar;
use gpui_kit_assets::IconName;

use crate::commands::Cmd;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui;
use crate::workspace::Workspace;

/// True when `query` is empty or found, ignoring case and accents, in the language's own name, its name in the
/// active language, its English name or its code.
fn matches(query: &str, code: &str) -> bool {
    let text = fold(query.trim());
    text.is_empty()
        || [
            code,
            language_name(code),
            language_label(code),
            cardinal_i18n::english_language_name(code),
        ]
        .iter()
        .any(|s| fold(s).contains(&text))
}

/// The languages listed for `query`: the system's on its own when it matches, then the others by their own names.
fn listed(query: &str) -> (Option<&'static str>, Vec<&'static str>) {
    let system = cardinal_i18n::system_language();
    let mut rest: Vec<_> = cardinal_i18n::languages()
        .iter()
        .copied()
        .filter(|c| *c != system && matches(query, c))
        .collect();
    rest.sort_by_cached_key(|c| fold(language_name(c)));
    (Some(system).filter(|c| matches(query, c)), rest)
}

/// The small heading over a group of the list, with how many languages it holds when `count` is given.
fn group(tokens: &Tokens, text: &'static str, count: Option<usize>) -> Div {
    div()
        .flex_none()
        .flex()
        .justify_between()
        .px(px(SPACE_10))
        .pt(px(SPACE_10))
        .pb(px(SPACE_4))
        .text_size(ui::text_size(ui::TextRole::Chip))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tokens.text_faint)
        .child(text)
        .children(count.map(|n| div().font_family(MONO_FONT).child(n.to_string())))
}

impl Workspace {
    /// The search query of the language list.
    fn language_query(&self, cx: &gpui::App) -> String {
        self.panes.lang_search.read(cx).value().to_string()
    }

    /// One language: a check when active, its own name with its name in the active language below.
    fn language_row(
        &self,
        tokens: &Tokens,
        code: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let on = code == language();
        let own = language_name(code);
        let label = language_label(code);
        ui::plain_button(SharedString::from(format!("lang-{code}")))
            .h(px(if label == own { 34.0 } else { 44.0 }))
            .flex_none()
            .px(px(SPACE_10))
            .flex()
            .items_center()
            .gap(px(SPACE_10))
            .rounded(ui::radius(ui::Component::ListRow))
            .when(on, |d| d.bg(tokens.accent_wash))
            .on_click(
                cx.listener(move |this, _, window, cx| {
                    this.run_cmd(Cmd::Language(code), window, cx)
                }),
            )
            .child(div().w(px(14.0)).flex_none().when(on, |d| {
                d.child(ui::icon_sized(
                    IconName::Check,
                    tokens.accent_text,
                    ui::IconSize::Inline,
                ))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Body))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if on { tokens.accent_text } else { tokens.text })
                            .child(own),
                    )
                    .when(label != own, |d| {
                        d.child(
                            div()
                                .text_size(ui::text_size(ui::TextRole::Label))
                                .text_color(tokens.text_faint)
                                .child(label),
                        )
                    }),
            )
    }

    /// A search box over every compiled-in language, the system's pinned on top and the rest by their own names;
    /// picking one applies it at once.
    ///
    /// The search finds a language by its own name, its name in the active language, its English name or its code,
    /// without accents. Used by the settings dialog and the first-run setup, so both offer the same list as
    /// languages are added.
    pub(crate) fn language_picker(
        &self,
        tokens: &Tokens,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (system, rest) = listed(&self.language_query(cx));
        let empty = system.is_none() && rest.is_empty();
        let mut rows: Vec<AnyElement> = Vec::new();
        if let Some(code) = system {
            rows.push(group(tokens, tr!("settings.language_system"), None).into_any_element());
            rows.push(self.language_row(tokens, code, cx).into_any_element());
        }
        if !rest.is_empty() {
            rows.push(
                group(tokens, tr!("settings.language_all"), Some(rest.len())).into_any_element(),
            );
            rows.extend(
                rest.iter()
                    .map(|c| self.language_row(tokens, c, cx).into_any_element()),
            );
        }
        let total = cardinal_i18n::languages().len();
        div()
            .w(px(width))
            .flex()
            .flex_col()
            .gap(px(SPACE_8))
            .child(
                ui::input(&self.panes.lang_search)
                    .prefix(ui::icon_sized(
                        IconName::Search,
                        tokens.text_muted,
                        ui::IconSize::Inline,
                    ))
                    .suffix(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Chip))
                            .font_family(MONO_FONT)
                            .text_color(tokens.text_faint)
                            .child(total.to_string()),
                    ),
            )
            .child(
                div()
                    .relative()
                    .h(px(height))
                    .rounded(ui::radius(ui::Component::Control))
                    .border_1()
                    .border_color(tokens.hairline_strong)
                    .bg(tokens.raised)
                    .overflow_hidden()
                    .child(
                        div()
                            .id("lang-list")
                            .track_scroll(&self.panes.lang_scroll)
                            .size_full()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .p(px(SPACE_4))
                            .children(rows)
                            .when(empty, |d| {
                                d.items_center().justify_center().child(
                                    div()
                                        .text_size(ui::text_size(ui::TextRole::Control))
                                        .text_color(tokens.text_muted)
                                        .child(tr!("settings.language_none")),
                                )
                            }),
                    )
                    .child(Scrollbar::new(&self.panes.lang_scroll)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_languages_by_any_of_their_names() {
        let _language = crate::shell::modal::tests::english();
        assert!(matches("", "pt-BR"));
        assert!(matches("PORT", "pt-BR"));
        assert!(matches("br", "pt-BR"));
        assert!(matches("portugues", "pt-BR"));
        assert!(matches("brazil", "pt-BR"));
        assert!(!matches("deutsch", "pt-BR"));
    }

    #[test]
    fn the_system_language_is_listed_once_and_first() {
        let (system, rest) = listed("");
        let system = system.unwrap();
        assert!(!rest.contains(&system));
        assert_eq!(rest.len() + 1, cardinal_i18n::languages().len());
    }
}
