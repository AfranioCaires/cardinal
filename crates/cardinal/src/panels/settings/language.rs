use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, SharedString, Styled,
};
use gpui_component::input::Input;
use gpui_kit_assets::IconName;

use crate::panels::palette::Cmd;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// True when `query` is empty or found, ignoring case, in the language's own name or its code.
fn matches(query: &str, code: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty()
        || code.to_lowercase().contains(&q)
        || cardinal_i18n::language_name(code)
            .to_lowercase()
            .contains(&q)
}

impl Workspace {
    /// A search box over every compiled-in language, each listed under its own name; picking one applies it at once.
    ///
    /// Used by the settings dialog and the first-run setup, so both offer the same list as languages are added.
    pub(crate) fn language_picker(
        &self,
        t: &Tokens,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query = self.panes.lang_search.read(cx).value().to_string();
        let current = cardinal_i18n::language();
        let hov = t.hover;
        let rows: Vec<_> = cardinal_i18n::languages()
            .iter()
            .copied()
            .filter(|code| matches(&query, code))
            .map(|code| {
                let on = code == current;
                div()
                    .id(SharedString::from(format!("lang-{code}")))
                    .h(px(38.0))
                    .px(px(12.0))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .border_b_1()
                    .border_color(t.hairline)
                    .when(on, |d| d.bg(t.accent_wash))
                    .when(!on, |d| d.hover(move |s| s.bg(hov)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run_cmd(Cmd::Language(code), window, cx)
                    }))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.0))
                            .when(on, |d| {
                                d.text_color(t.accent_text)
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .child(cardinal_i18n::language_name(code)),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(t.text_faint)
                            .child(code),
                    )
                    .when(on, |d| {
                        d.child(ui::icon(IconName::Check, t.accent_text, 15.0))
                    })
            })
            .collect();
        let empty = rows.is_empty();
        div()
            .w(px(width))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(Input::new(&self.panes.lang_search).prefix(ui::icon(
                IconName::Search,
                t.text_muted,
                13.0,
            )))
            .child(
                div()
                    .id("lang-list")
                    .h(px(height))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(t.hairline_strong)
                    .bg(t.raised)
                    .children(rows)
                    .when(empty, |d| {
                        d.items_center().justify_center().child(
                            div()
                                .text_size(px(12.5))
                                .text_color(t.text_muted)
                                .child(cardinal_i18n::tr!("settings.language_none")),
                        )
                    }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn search_finds_languages_by_name_or_code() {
        assert!(super::matches("", "pt-BR"));
        assert!(super::matches("PORT", "pt-BR"));
        assert!(super::matches("br", "pt-BR"));
        assert!(!super::matches("deutsch", "pt-BR"));
    }
}
