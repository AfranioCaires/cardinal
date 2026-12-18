use crate::theme::tokens::{inset, space};
use cardinal_core::text::fold;
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, Styled};
use gpui_component::scroll::ScrollableElement as _;
use gpui_kit_assets::IconName;

use crate::commands::Cmd;
use crate::shell::start::parts::{empty, Illustration};
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// The shortcuts the page lists, by area.
fn areas() -> Vec<(&'static str, Vec<(&'static str, Cmd)>)> {
    vec![
        (
            tr!("settings.keys.general"),
            vec![
                (tr!("settings.keys.open"), Cmd::Open),
                (tr!("settings.keys.save"), Cmd::Save),
                (tr!("settings.keys.palette"), Cmd::Palette),
                (tr!("settings.keys.menu"), Cmd::AppMenu),
                (tr!("settings.keys.export"), Cmd::ExportPng),
            ],
        ),
        (
            tr!("settings.keys.editing"),
            vec![
                (tr!("settings.keys.undo"), Cmd::Undo),
                (tr!("settings.keys.redo"), Cmd::Redo),
                (tr!("settings.keys.copy"), Cmd::Copy),
                (tr!("settings.keys.paste"), Cmd::Paste),
                (tr!("settings.keys.duplicate"), Cmd::Duplicate),
                (tr!("settings.keys.delete"), Cmd::Delete),
            ],
        ),
        (
            tr!("settings.keys.canvas"),
            vec![
                (tr!("settings.keys.zoom_in"), Cmd::ZoomIn),
                (tr!("settings.keys.zoom_out"), Cmd::ZoomOut),
                (tr!("settings.keys.fit"), Cmd::Fit),
                (tr!("settings.keys.zoom_reset"), Cmd::ZoomReset),
            ],
        ),
    ]
}

/// The areas with the shortcuts whose name or keys contain `query`, ignoring case and accents; empty areas drop out.
fn listed(query: &str) -> Vec<(&'static str, Vec<(&'static str, String)>)> {
    let query = fold(query.trim());
    areas()
        .into_iter()
        .map(|(area, entries)| {
            let entries = entries
                .into_iter()
                .map(|(label, cmd)| (label, crate::workspace::actions::hint(&cmd)))
                .filter(|(label, keys)| {
                    !keys.is_empty()
                        && (fold(label).contains(&query) || fold(keys).contains(&query))
                })
                .collect::<Vec<_>>();
            (area, entries)
        })
        .filter(|(_, entries)| !entries.is_empty())
        .collect()
}

impl Workspace {
    /// The read-only list of shortcuts, with a search box above and a note below.
    pub(super) fn settings_shortcuts(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let query = self.panes.shortcut_search.read(cx).value().to_string();
        let shown = listed(&query);
        let rows: Vec<AnyElement> =
            if shown.is_empty() {
                vec![empty(
                    tokens,
                    Illustration::NoResult,
                    tr!("settings.keys.none", query = query.trim()),
                    None,
                )]
            } else {
                shown
                    .into_iter()
                    .map(|(area, entries)| {
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .pb(px(space::LABEL))
                                    .text_size(ui::text_size(ui::TextRole::Body))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(area),
                            )
                            .children(entries.into_iter().map(|(label, keys)| {
                                div()
                                    .h(px(34.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .border_t_1()
                                    .border_color(tokens.hairline)
                                    .text_size(ui::text_size(ui::TextRole::Body))
                                    .child(label)
                                    .child(div().flex().gap(px(space::TIGHT)).children(
                                        keys.split(' ').map(|key| ui::keycap(tokens, key)),
                                    ))
                            }))
                            .into_any_element()
                    })
                    .collect()
            };
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(
                div().px(px(inset::DIALOG)).pb(px(space::ROWS)).child(
                    ui::input(&self.panes.shortcut_search)
                        .prefix(ui::icon_sized(
                            IconName::Search,
                            tokens.text_muted,
                            ui::Region::Field,
                        ))
                        .cleanable(true),
                ),
            )
            .child(
                div()
                    .id("settings-shortcuts")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scrollbar()
                    .px(px(inset::DIALOG))
                    .pb(px(space::ROWS))
                    .flex()
                    .flex_col()
                    .gap(px(space::SECTIONS))
                    .children(rows),
            )
            .child(
                div()
                    .h(px(56.0))
                    .flex_none()
                    .px(px(inset::DIALOG))
                    .flex()
                    .items_center()
                    .gap(px(space::RELATED))
                    .border_t_1()
                    .border_color(tokens.hairline)
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(ui::icon_sized(
                        IconName::Lock,
                        tokens.text_muted,
                        ui::Region::ListRow,
                    ))
                    .child(tr!("settings.keys.read_only")),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_matches_names_and_keys_and_drops_empty_areas() {
        let _language = crate::shell::modal::tests::english();
        let all: usize = listed("").iter().map(|(_, e)| e.len()).sum();
        assert_eq!(all, 15);
        let zoom = listed("zoom");
        assert_eq!(zoom.len(), 1);
        assert!(zoom[0].1.iter().all(|(label, _)| label.contains("Zoom")));
        assert!(!listed("ctrl s").is_empty());
        assert!(listed("zzzz").is_empty());
    }
}
