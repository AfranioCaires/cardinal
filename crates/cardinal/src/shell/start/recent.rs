use crate::theme::tokens::{inset, space};
use crate::ui::Face as _;
use std::path::Path;
use std::time::{Duration, SystemTime};

use cardinal_i18n::{tr, tr_n};
use gpui::{
    div, prelude::*, px, AnyElement, App, Context, FontWeight, IntoElement, ParentElement,
    SharedString, Styled, WeakEntity, Window,
};
use gpui_component::list::{List, ListDelegate, ListItem, ListState};
use gpui_component::IndexPath;
use gpui_kit_assets::IconName;
use std::path::PathBuf;

use super::parts;
use crate::io::Recent;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// Width of the tag column; longer kind names are cut with an ellipsis.
const TAG_W: f32 = 132.0;
/// Room left above a card's sketch for the format tag in its corner.
const TAG_ROOM: f32 = space::GROUPS;

/// The tag shown before a recent file: its format when it is not a Cardinal file, its diagram kind otherwise.
fn tag(recent: &Recent) -> String {
    let ext = recent
        .path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    // Other tools' files are named after the format that reads them, so a new format gets its tag for free.
    if let Some(tool) = crate::formats::tool_for_extension(&ext) {
        return tool;
    }
    if ext == "brm3" || recent.imported {
        return tr!("start.brmodelo").into();
    }
    recent
        .kind
        .map(|k| k.label().to_string())
        .unwrap_or_default()
}

/// `dir` as the platform writes folders, so a path saved with `/` on Windows reads like the workspace's own.
fn folder(dir: &Path) -> String {
    let text = dir.display().to_string();
    if std::path::MAIN_SEPARATOR == '/' {
        return text;
    }
    text.replace('/', std::path::MAIN_SEPARATOR_STR)
}

/// How long a recent file's existence and time of change are trusted before the disk is asked again. The start
/// screen lists them on every frame it draws, a scroll's included, and asking the disk each time cost a stat per file
/// per frame.
const FACTS_FRESH: Duration = Duration::from_secs(2);

thread_local! {
    /// Each recent file's existence and time of change, with when they were read.
    static FACTS: std::cell::RefCell<std::collections::HashMap<PathBuf, (std::time::Instant, bool, Option<SystemTime>)>> =
        std::cell::RefCell::default();
}

/// Whether `path` exists and when it last changed, read from the disk at most every [`FACTS_FRESH`].
fn facts(path: &Path) -> (bool, Option<SystemTime>) {
    FACTS.with(|facts| {
        let mut facts = facts.borrow_mut();
        if let Some((read, exists, at)) = facts.get(path) {
            if read.elapsed() < FACTS_FRESH {
                return (*exists, *at);
            }
        }
        let metadata = std::fs::metadata(path).ok();
        let exists = metadata.is_some();
        let at = metadata.and_then(|m| m.modified().ok());
        facts.insert(path.to_path_buf(), (std::time::Instant::now(), exists, at));
        (exists, at)
    })
}

/// How long ago a file changed `at`, such as `2 h ago`, or an empty string when that could not be read.
fn modified(at: Option<SystemTime>, now: SystemTime) -> String {
    let Some(at) = at else {
        return String::new();
    };
    ago(now.duration_since(at).unwrap_or_default(), at)
}

/// A short relative time for `age`, falling back to the date of `at` after a week.
fn ago(age: Duration, at: SystemTime) -> String {
    let mins = age.as_secs() / 60;
    match (mins, mins / 60, mins / 1440) {
        (0, _, _) => tr!("start.ago.now").into(),
        (m, 0, _) => tr!("start.ago.minutes", n = m),
        (_, h, 0) => tr!("start.ago.hours", n = h),
        (_, _, d) if d < 7 => tr!("start.ago.days", n = d),
        _ => date(at),
    }
}

/// `at` as a day-month-year date in UTC.
fn date(at: SystemTime) -> String {
    let days = at
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400) as i64;
    let (year, month, day) = civil(days);
    format!("{day:02}/{month:02}/{year}")
}

/// Gregorian year, month and day of a day count since 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let doe = shifted - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// One recent file as the list draws it.
pub(super) struct RecentRow {
    pub(super) path: PathBuf,
    pub(super) name: String,
    pub(super) dir: String,
    pub(super) tag: String,
    pub(super) modified: String,
    kind: Option<cardinal_core::DiagramKind>,
    pub(super) missing: bool,
}

impl RecentRow {
    /// A sketch of the file's diagram kind, in the muted ink of `tokens`.
    pub(super) fn picture(&self, tokens: &Tokens) -> gpui::AnyElement {
        match self.kind {
            Some(kind) => {
                super::thumb::thumbnail(kind, tokens.text_muted, tokens.panel).into_any_element()
            }
            None => div().into_any_element(),
        }
    }
}

/// Feeds the kit's list with the recent files. The workspace refreshes `rows` on every render.
pub struct RecentDelegate {
    workspace: WeakEntity<Workspace>,
    tokens: Tokens,
    rows: Vec<RecentRow>,
    selected: Option<IndexPath>,
}

impl RecentDelegate {
    pub fn new(workspace: WeakEntity<Workspace>, tokens: Tokens) -> Self {
        Self {
            workspace,
            tokens,
            rows: Vec::new(),
            selected: None,
        }
    }
}

impl ListDelegate for RecentDelegate {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.rows.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let row = self.rows.get(ix.row)?;
        let tokens = self.tokens;
        let last = ix.row + 1 == self.rows.len();
        let path = row.path.clone();
        let workspace = self.workspace.clone();
        Some(
            ListItem::new(SharedString::from(format!("recent-{}", ix.row)))
                .h(px(34.0))
                .px(px(inset::PANEL))
                .when(!last, |item| {
                    item.border_b_1().border_color(tokens.hairline)
                })
                .accessibility_label(SharedString::from(row.name.clone()))
                .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
                    let Some(workspace) = workspace.upgrade() else {
                        return;
                    };
                    workspace.update(cx, |this, cx| {
                        this.open_recent_menu(path.clone(), event.position, window, cx)
                    });
                })
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(space::ROWS))
                        .child(
                            div()
                                .w(px(TAG_W))
                                .flex_none()
                                .flex()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .max_w(px(TAG_W))
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .px(px(inset::CONTROL))
                                        .h(px(17.0))
                                        .flex()
                                        .items_center()
                                        .rounded(ui::radius(ui::Component::Chip))
                                        .bg(tokens.raised)
                                        .text_color(tokens.text_muted)
                                        .text_size(ui::text_size(ui::TextRole::Chip))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .whitespace_nowrap()
                                        .child(SharedString::from(row.tag.clone())),
                                ),
                        )
                        .child(
                            div()
                                .min_w(px(0.0))
                                .max_w(px(320.0))
                                .text_size(ui::text_size(ui::TextRole::Body))
                                .truncate()
                                .child(SharedString::from(row.name.clone())),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_size(ui::text_size(ui::TextRole::Label))
                                .text_color(if row.missing {
                                    tokens.danger
                                } else {
                                    tokens.text_muted
                                })
                                .child(if row.missing {
                                    SharedString::from(tr!("start.missing"))
                                } else {
                                    SharedString::from(row.dir.clone())
                                }),
                        )
                        .child(
                            div()
                                .w(px(84.0))
                                .flex_none()
                                .flex()
                                .justify_end()
                                .text_size(ui::text_size(ui::TextRole::Label))
                                .text_color(tokens.text_muted)
                                .child(SharedString::from(row.modified.clone())),
                        ),
                ),
        )
    }

    fn set_selected_index(
        &mut self,
        ix: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
        self.selected = ix;
    }

    fn confirm(&mut self, _: bool, _: &mut Window, cx: &mut Context<ListState<Self>>) {
        let Some(selected) = self.selected else {
            return;
        };
        let workspace = self.workspace.clone();
        let Some(path) = self.rows.get(selected.row).map(|r| r.path.clone()) else {
            return;
        };
        cx.defer(move |cx| {
            if let Some(workspace) = workspace.upgrade() {
                workspace.update(cx, |this, cx| this.open_path(&path, cx));
            }
        });
    }
}

impl Workspace {
    /// The recent files of the current workspace, newest first.
    pub(super) fn recent_rows(&self) -> Vec<RecentRow> {
        let now = SystemTime::now();
        self.settings
            .recent
            .iter()
            .map(|recent| {
                let (exists, at) = facts(&recent.path);
                RecentRow {
                    path: recent.path.clone(),
                    name: recent
                        .path
                        .file_name()
                        .map(|f| f.to_string_lossy().to_string())
                        .unwrap_or_default(),
                    dir: recent.path.parent().map(folder).unwrap_or_default(),
                    tag: tag(recent),
                    modified: modified(at, now),
                    kind: recent.kind,
                    missing: !exists,
                }
            })
            .collect()
    }

    /// The recent files whose name, folder or format match `query`.
    pub(super) fn recent_matching(&self, query: &str) -> Vec<RecentRow> {
        self.recent_rows()
            .into_iter()
            .filter(|r| super::catalog::matches(query, &[&r.name, &r.dir, &r.tag]))
            .collect()
    }

    /// One recent file as a card: its sketch with the format on it, the name, and the folder with the age.
    pub(super) fn recent_card(
        &self,
        tokens: &Tokens,
        row: &RecentRow,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = row.path.clone();
        if row.missing {
            return self.missing_card(tokens, row, index, cx);
        }
        let menu = path.clone();
        let id = format!("recent-card-{index}");
        let art = div()
            .relative()
            .size_full()
            .pt(px(TAG_ROOM))
            .child(row.picture(tokens))
            .child(
                div()
                    .absolute()
                    .top(px(-6.0))
                    .left(px(-6.0))
                    .child(parts::tag(tokens, row.tag.clone())),
            );
        let body = parts::stack(space::RELATED)
            .child(parts::thumb(
                tokens,
                1.6,
                inset::CARD,
                art.into_any_element(),
            ))
            .child(
                div()
                    .w_full()
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(SharedString::from(parts::middle(&row.name, 34))),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .gap(px(space::RELATED))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .child(SharedString::from(parts::middle(&row.dir, 30))),
                    )
                    .child(
                        div()
                            .flex_none()
                            .child(SharedString::from(row.modified.clone())),
                    ),
            );
        let card = ui::card_button(SharedString::from(id.clone()), tokens, cx)
            .group(parts::CARD)
            .w_full()
            .p_0()
            .on_click({
                let path = path.clone();
                cx.listener(move |this, _, _, cx| this.open_path(&path, cx))
            })
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    this.open_recent_menu(menu.clone(), event.position, window, cx)
                }),
            )
            .child(body);
        self.peekable(&id, super::peek::PeekKey::Recent(path), card, cx)
    }

    /// The card of a recent file that is no longer there: the way to find it or to drop it.
    fn missing_card(
        &self,
        tokens: &Tokens,
        row: &RecentRow,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = row.path.clone();
        let art = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(space::RELATED))
            .text_size(ui::text_size(ui::TextRole::Control))
            .text_color(tokens.danger)
            .child(ui::icon_sized(
                IconName::TriangleAlert,
                tokens.danger,
                ui::Region::Placeholder,
            ))
            .child(tr!("start.missing"));
        let body = parts::stack(space::RELATED)
            .child(parts::thumb(
                tokens,
                1.6,
                inset::CARD,
                art.into_any_element(),
            ))
            .child(
                div()
                    .w_full()
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(tokens.text_muted)
                    .truncate()
                    .child(SharedString::from(parts::middle(&row.name, 30))),
            )
            .child(
                div()
                    .flex()
                    .gap(px(space::TIGHT))
                    .ml(px(-inset::CONTROL))
                    .child(
                        ui::face_button(
                            tokens,
                            SharedString::from(format!("recent-locate-{index}")),
                            tr!("start.locate"),
                            false,
                        )
                        .icon_caption(IconName::Folder, tr!("start.locate"))
                        .on_click(cx.listener(|this, _, _, cx| this.open_dialog(cx))),
                    )
                    .child(
                        ui::face_button(
                            tokens,
                            SharedString::from(format!("recent-forget-{index}")),
                            tr!("start.forget"),
                            false,
                        )
                        .caption(tr!("start.forget"))
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.run_cmd(
                                    crate::commands::Cmd::ForgetRecent(path.clone()),
                                    window,
                                    cx,
                                )
                            },
                        )),
                    ),
            );
        ui::card_button(
            SharedString::from(format!("recent-missing-{index}")),
            tokens,
            cx,
        )
        .group(parts::CARD)
        .w_full()
        .p_0()
        .child(body)
        .into_any_element()
    }

    /// The recent files in the kit's list, one row each.
    fn recent_list(
        &self,
        tokens: &Tokens,
        rows: Vec<RecentRow>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let height = rows.len() as f32 * 34.0;
        let list = self.panes.recent.clone();
        list.update(cx, |state, cx| {
            let delegate = state.delegate_mut();
            delegate.tokens = *tokens;
            delegate.rows = rows;
            cx.notify();
        });
        div()
            .id("recent-files")
            .h(px(height + 2.0))
            .rounded(ui::radius(ui::Component::ListRow))
            .border_1()
            .border_color(tokens.hairline)
            .overflow_hidden()
            .on_key_down(crate::ui::list_keys(&list))
            .child(List::new(&list).scrollbar_visible(false))
            .into_any_element()
    }

    /// The Recent destination: the count and the grid or list switch over the files that match `query`, or an
    /// illustration when there are none.
    pub(super) fn render_recent(
        &mut self,
        tokens: &Tokens,
        query: &str,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.settings.recent.is_empty() {
            return vec![parts::empty(
                tokens,
                parts::Illustration::Recents,
                tr!("start.no_recent"),
                Some(
                    ui::button_with(tokens, "recent-open", ui::Kind::Primary, |button| {
                        button.icon_caption(IconName::Folder, tr!("start.open_file"))
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.open_dialog(cx)))
                    .into_any_element(),
                ),
            )];
        }
        let rows = self.recent_matching(query);
        if rows.is_empty() {
            return vec![self.no_results(tokens, query, cx)];
        }
        let list = self.start.recent_list;
        let switch = div().w(px(150.0)).child(ui::segmented(
            tokens,
            "recent-view",
            &[tr!("start.grid"), tr!("start.list")],
            usize::from(list),
            {
                let workspace = cx.weak_entity();
                move |index, _, cx| {
                    if let Some(workspace) = workspace.upgrade() {
                        workspace.update(cx, |this, cx| {
                            this.start.recent_list = index == 1;
                            cx.notify();
                        });
                    }
                }
            },
        ));
        let toolbar = div()
            .mb(px(space::ROWS))
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(tr_n!("start.files", rows.len()))),
            )
            .child(switch);
        let body = if list {
            self.recent_list(tokens, rows, cx)
        } else {
            let columns = if self.narrow.get() { 3 } else { 4 };
            let cards = rows
                .iter()
                .enumerate()
                .map(|(i, row)| self.recent_card(tokens, row, i, cx))
                .collect();
            parts::grid(columns, space::GROUPS, space::GROUPS, cards).into_any_element()
        };
        vec![toolbar.into_any_element(), body]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_match_known_days() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(civil(20_767), (2026, 11, 10));
    }
}
