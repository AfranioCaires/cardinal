use cardinal_core::text::fold;
use cardinal_i18n::{completeness, language, language_label, language_name, tr};
use gpui::{
    div, prelude::*, px, AnyElement, Context, Div, FontWeight, IntoElement, SharedString, Stateful,
    Styled, Window,
};
use gpui_component::input::Input;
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

/// Position of the row of `code` among the list's children, counting the group headings.
fn child_index(system: Option<&str>, rest: &[&str], code: &str) -> Option<usize> {
    if system == Some(code) {
        return Some(1);
    }
    let headings = 1 + 2 * system.is_some() as usize;
    rest.iter().position(|c| *c == code).map(|i| i + headings)
}

/// The small heading over a group of the list, with how many languages it holds when `count` is given.
fn group(tokens: &Tokens, text: &'static str, count: Option<usize>) -> Div {
    div()
        .flex_none()
        .flex()
        .justify_between()
        .px(px(10.0))
        .pt(px(10.0))
        .pb(px(4.0))
        .text_size(px(11.0))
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

    /// The languages the list shows now, in order.
    fn languages_shown(&self, cx: &gpui::App) -> Vec<&'static str> {
        let (system, rest) = listed(&self.language_query(cx));
        system.into_iter().chain(rest).collect()
    }

    /// Whether the active language is among the ones the search leaves in the list.
    pub(crate) fn language_listed(&self, cx: &gpui::App) -> bool {
        self.languages_shown(cx).contains(&language())
    }

    /// Picks the language `delta` rows away from the active one in the list as the search leaves it, or the first
    /// row when the active one is filtered out, applies it at once and scrolls it into view.
    pub(crate) fn step_language(
        &mut self,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.language_query(cx);
        let (system, rest) = listed(&query);
        let shown: Vec<_> = system.into_iter().chain(rest.iter().copied()).collect();
        let Some(last) = shown.len().checked_sub(1) else {
            return;
        };
        let code = match shown.iter().position(|c| *c == language()) {
            Some(i) => shown[(i as isize + delta).clamp(0, last as isize) as usize],
            None => shown[0],
        };
        if let Some(ix) = child_index(system, &rest, code) {
            self.panes.lang_scroll.scroll_to_item(ix);
        }
        self.run_cmd(Cmd::Language(code), window, cx);
    }

    /// Empties the language search; false when it was already empty.
    pub(crate) fn clear_language_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.language_query(cx).is_empty() {
            return false;
        }
        self.panes
            .lang_search
            .update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
        true
    }

    /// One language: a check when active, its own name with its name in the active language below, and how much
    /// of the interface it translates when that is not all of it.
    fn language_row(
        &self,
        tokens: &Tokens,
        code: &'static str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let on = code == language();
        let own = language_name(code);
        let label = language_label(code);
        let share = completeness(code);
        let hov = tokens.hover;
        div()
            .id(SharedString::from(format!("lang-{code}")))
            .h(px(if label == own { 34.0 } else { 44.0 }))
            .flex_none()
            .px(px(10.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .when(on, |d| d.bg(tokens.accent_wash))
            .when(!on, |d| d.hover(move |s| s.bg(hov)))
            .on_click(
                cx.listener(move |this, _, window, cx| {
                    this.run_cmd(Cmd::Language(code), window, cx)
                }),
            )
            .child(div().w(px(14.0)).flex_none().when(on, |d| {
                d.child(ui::icon(IconName::Check, tokens.accent_text, 14.0))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if on { tokens.accent_text } else { tokens.text })
                            .child(own),
                    )
                    .when(label != own, |d| {
                        d.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(tokens.text_faint)
                                .child(label),
                        )
                    }),
            )
            .when(share < 100, |d| {
                let tip = SharedString::from(tr!("settings.language_partial", n = share));
                d.child(
                    div()
                        .id(SharedString::from(format!("lang-{code}-share")))
                        .text_size(px(11.0))
                        .font_family(MONO_FONT)
                        .text_color(tokens.text_faint)
                        .tooltip(move |w, cx| {
                            gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                        })
                        .child(format!("{share}%")),
                )
            })
    }

    /// The settings page's language choice: one card per language, two to a row, applied as soon as it is picked.
    /// Each card shows the language in its own words, its name in the active language, whether it is the system's
    /// and how much of the interface it translates when that is not all of it.
    pub(crate) fn language_cards(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let system = cardinal_i18n::system_language();
        let mut codes: Vec<&'static str> = cardinal_i18n::languages().to_vec();
        codes.sort_by_cached_key(|c| (*c != system, fold(language_name(c))));
        let cards = codes.into_iter().map(|code| {
            let on = code == language();
            let own = language_name(code);
            let label = language_label(code);
            let share = completeness(code);
            let hov = tokens.hover;
            let mono: String = code.split('-').next().unwrap_or(code).to_uppercase();
            div()
                .id(SharedString::from(format!("lang-card-{code}")))
                .w(px(250.0))
                .h(px(64.0))
                .px(px(14.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .rounded(px(10.0))
                .border_1()
                .cursor_pointer()
                .when(on, |d| d.bg(tokens.accent_wash).border_color(tokens.accent))
                .when(!on, |d| {
                    d.bg(tokens.raised)
                        .border_color(tokens.hairline)
                        .hover(move |s| s.bg(hov))
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run_cmd(Cmd::Language(code), window, cx)
                }))
                .child(
                    div()
                        .size(px(34.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(17.0))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::BOLD)
                        .font_family(MONO_FONT)
                        .when(on, |d| d.bg(tokens.accent).text_color(tokens.on_accent))
                        .when(!on, |d| d.bg(tokens.hover).text_color(tokens.text_muted))
                        .child(mono),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if on {
                                            tokens.accent_text
                                        } else {
                                            tokens.text
                                        })
                                        .whitespace_nowrap()
                                        .child(own),
                                )
                                .when(code == system, |d| {
                                    d.child(
                                        div()
                                            .px(px(6.0))
                                            .rounded(px(4.0))
                                            .bg(tokens.hover)
                                            .text_size(px(10.5))
                                            .text_color(tokens.text_muted)
                                            .child(tr!("settings.language_system")),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(tokens.text_faint)
                                .whitespace_nowrap()
                                .child(if share < 100 {
                                    SharedString::from(format!(
                                        "{label} · {}",
                                        tr!("settings.language_partial", n = share)
                                    ))
                                } else {
                                    SharedString::from(label)
                                }),
                        ),
                )
                .when(on, |d| {
                    d.child(ui::icon(IconName::CircleCheck, tokens.accent_text, 18.0))
                })
                .into_any_element()
        });
        div()
            .flex()
            .flex_wrap()
            .gap(px(10.0))
            .max_w(px(520.0))
            .children(cards)
            .into_any_element()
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
            .gap(px(8.0))
            .child(
                Input::new(&self.panes.lang_search)
                    .prefix(ui::icon(IconName::Search, tokens.text_muted, 13.0))
                    .suffix(
                        div()
                            .text_size(px(11.0))
                            .font_family(MONO_FONT)
                            .text_color(tokens.text_faint)
                            .child(total.to_string()),
                    ),
            )
            .child(
                div()
                    .id("lang-list")
                    .track_scroll(&self.panes.lang_scroll)
                    .h(px(height))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .p(px(4.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(tokens.hairline_strong)
                    .bg(tokens.raised)
                    .children(rows)
                    .when(empty, |d| {
                        d.items_center().justify_center().child(
                            div()
                                .text_size(px(12.5))
                                .text_color(tokens.text_muted)
                                .child(tr!("settings.language_none")),
                        )
                    }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_languages_by_any_of_their_names() {
        cardinal_i18n::set_language("en");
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
        assert_eq!(child_index(Some(system), &rest, system), Some(1));
        assert_eq!(child_index(Some(system), &rest, rest[0]), Some(3));
        assert_eq!(child_index(None, &rest, rest[0]), Some(1));
    }
}
