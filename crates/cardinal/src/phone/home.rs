use std::cell::RefCell;
use std::sync::Arc;

use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{div, img, prelude::*, px, AnyElement, ClickEvent, Context, Rgba, SharedString, Window};
use gpui_kit_assets::IconName;

use super::look::{self, PhoneText as _, Text};
use super::{backdrop, preferences, sheet, Phone, BAR};
use crate::templates::Template;
use crate::theme::tokens::{space, Control, BORDER, FOCUS_RING};
use crate::theme::Tokens;
use crate::ui::{self, ButtonSize, ButtonVariant};

/// The kinds the sheet of new diagrams offers, the ones that read well on a phone first.
const KINDS: [DiagramKind; 9] = [
    DiagramKind::Flowchart,
    DiagramKind::SystemDesign,
    DiagramKind::MindMap,
    DiagramKind::Sequence,
    DiagramKind::Free,
    DiagramKind::C4,
    DiagramKind::State,
    DiagramKind::Bpmn,
    DiagramKind::OrgChart,
];

/// The name of diagram kind `kind` short enough for a tile or a list line on a phone.
pub(super) fn short_label(kind: DiagramKind) -> &'static str {
    match kind {
        DiagramKind::Flowchart => tr!("phone.kind_flowchart"),
        DiagramKind::SystemDesign => tr!("phone.kind_architecture"),
        DiagramKind::MindMap => tr!("phone.kind_mind_map"),
        DiagramKind::Sequence => tr!("phone.kind_sequence"),
        DiagramKind::Free => tr!("phone.kind_whiteboard"),
        DiagramKind::C4 => tr!("phone.kind_c4"),
        DiagramKind::State => tr!("phone.kind_states"),
        DiagramKind::Bpmn => tr!("phone.kind_bpmn"),
        DiagramKind::OrgChart => tr!("phone.kind_org_chart"),
        other => other.label(),
    }
}

/// Side margin of the phone screens.
pub(super) const MARGIN: f32 = 16.0;

/// The side of the mark beside the app's name, with the margins of its drawing.
const MARK: f32 = 24.0;
/// From the left and the top of the mark's drawing, 64 units wide, to its ink.
const MARK_LEFT: f32 = 3.5 * MARK / 64.0;
const MARK_TOP: f32 = 9.5 * MARK / 64.0;

/// The illustration of a start screen without files, drawn in the greys and the accent of the brand's book.
const EMPTY: &str = include_str!("../../assets/empty/recents.svg");
/// How [`EMPTY`] draws a line one pixel wide whatever its scale, which the rasterizer does not know.
const FIXED_LINE: &str = r#"stroke-width="1" vector-effect="non-scaling-stroke""#;
/// The same line as wide as a pixel on the top sheet, whose drawing is 4.68 times larger across its lines.
const THIN_LINE: &str = r#"stroke-width="0.214""#;
/// The size of [`EMPTY`].
const EMPTY_SIZE: (f32, f32) = (240.0, 180.0);
/// From the line under the title to the illustration.
const EMPTY_ABOVE: f32 = 80.0;
/// The widest the text under the illustration gets.
const EMPTY_TEXT: f32 = 280.0;

/// The widths of the name and of the line under it in the rows shown while the files are read.
const LOADING: [(f32, f32); 7] = [
    (210.0, 145.0),
    (170.0, 125.0),
    (240.0, 160.0),
    (150.0, 115.0),
    (200.0, 140.0),
    (180.0, 130.0),
    (220.0, 150.0),
];

/// The height of the fade that ends the list above the bar of actions.
const FADE: f32 = 24.0;

/// The share of the browser's room from which the start screen warns that it is running out.
const NEARLY_FULL: f64 = 0.9;

/// What a stored file holds, as its row names it.
fn file_kind(doc: &crate::doc::Document) -> &'static str {
    if doc.paper().is_some() {
        return tr!("phone.document");
    }
    if doc.presentation().is_some() {
        return tr!("phone.presentation");
    }
    match doc.diagram.kind {
        DiagramKind::State => tr!("phone.kind_state_machine"),
        kind => short_label(kind),
    }
}

/// How long ago a file changed at `edited`, in Unix seconds, seen at `now`, in the words of a row.
fn edited_label(edited: u64, now: chrono::DateTime<chrono::Local>) -> Option<String> {
    use chrono::Datelike as _;
    let edited = chrono::DateTime::from_timestamp(i64::try_from(edited).ok()?, 0)?
        .with_timezone(&now.timezone());
    let minutes = (now - edited).num_minutes().max(0);
    let days = (now.date_naive() - edited.date_naive()).num_days().max(0);
    Some(match (minutes, days) {
        (0, _) => tr!("phone.edited_now").to_string(),
        (1..60, _) => tr!("phone.edited_minutes", n = minutes),
        (_, 0) => tr!("phone.edited_hours", n = minutes / 60),
        (_, 1) => tr!("phone.edited_yesterday").to_string(),
        (_, 2..7) => tr!("phone.edited_days", n = days),
        _ => {
            let month = tr!("about.notes.months")
                .split(' ')
                .nth(edited.month0() as usize)
                .unwrap_or_default();
            if edited.year() == now.year() {
                tr!("phone.edited_on", day = edited.day(), month = month)
            } else {
                tr!(
                    "phone.edited_on_year",
                    day = edited.day(),
                    month = month,
                    year = edited.year()
                )
            }
        }
    })
}

/// The colors of the illustration in the theme `tokens`, for each one the book draws it with.
fn empty_colors(tokens: &Tokens) -> &'static [(&'static str, &'static str)] {
    if tokens.dark {
        &[
            ("#0A0A0A", "#EDEDED"),
            ("#FFFFFF", "#161616"),
            ("#F6F6F6", "#1A1A1A"),
            ("#ECECEC", "#222222"),
            ("#F4F4F4", "#1C1C1C"),
            ("#EAEAEA", "#242424"),
            ("#DEDEDE", "#2A2A2A"),
            ("#E6E6E6", "#262626"),
            ("#C8C8C8", "#3A3A3A"),
            ("#B5B5B5", "#555555"),
            ("#4D41D2", "#FF5C72"),
            ("#3A2FB4", "#D9485E"),
            ("#6E64E6", "#FF8A99"),
        ]
    } else {
        &[
            ("#4D41D2", "#C41E3A"),
            ("#3A2FB4", "#A81832"),
            ("#6E64E6", "#D94A62"),
        ]
    }
}

impl Phone {
    pub(super) fn render_home(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = self.tokens;
        let insets = super::insets(window);
        let header = div()
            .h(px(BAR))
            .flex_none()
            .pl(px(MARGIN))
            .pr(px(MARGIN - space::RELATED - FOCUS_RING))
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .child(
                // The mark's drawing is 64 units wide with margins; the shared mark starts at its ink.
                div()
                    .size(px(MARK))
                    .flex_none()
                    .pl(px(MARK_LEFT))
                    .pt(px(MARK_TOP))
                    .child(crate::shell::titlebar::brand_mark_sized(
                        &tokens,
                        45.0 * MARK / 64.0,
                    )),
            )
            .child(div().flex_1().phone_text(Text::Brand).child("cardinal"))
            .child(
                look::icon_button(
                    "phone-settings",
                    IconName::Settings,
                    tokens.text,
                    look::Icon::Bar,
                )
                .tooltip(tr!("phone.settings"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.show(super::Screen::Settings(preferences::Page::Main), true, cx)
                })),
            );
        let count = self.docs.len().to_string();
        let title = div()
            .flex_none()
            .px(px(MARGIN))
            .pt(px(space::RELATED))
            .flex()
            .flex_col()
            .gap(px(look::UNDER_NAME))
            .child(div().phone_text(Text::Screen).child(tr!("phone.files")))
            .child(
                div()
                    .h(px(20.0))
                    .flex()
                    .items_center()
                    .phone_text(Text::Support)
                    .text_color(tokens.text_muted)
                    .child(if self.loading {
                        look::bone(&tokens, 120.0, 10.0)
                            .relative()
                            .top(px(BORDER))
                            .into_any_element()
                    } else if self.docs.is_empty() {
                        tr!("phone.in_this_browser").into_any_element()
                    } else {
                        look::with_values(
                            tr!("phone.in_this_browser_count", count = count),
                            &[&count],
                        )
                    }),
            );
        let list = if self.loading {
            self.render_loading()
        } else if self.docs.is_empty() {
            self.render_empty(window)
        } else {
            self.render_list(cx)
        };
        let tools = (self.loading || !self.docs.is_empty()).then(|| self.render_tools(window, cx));
        let failure = self.failure.as_ref().map(|failure| {
            div()
                .flex_none()
                .mx(px(MARGIN))
                .mt(px(space::GROUPS))
                .mb(px(space::LABEL))
                .p(px(space::ROWS))
                .rounded(ui::radius(ui::Component::Menu))
                .bg(tokens.danger_wash)
                .flex()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(look::UNDER_NAME))
                        .child(div().phone_text(Text::Button).child(failure.title.clone()))
                        .child(
                            div()
                                .phone_text(Text::Label)
                                .text_color(tokens.text_muted)
                                .child(failure.detail.clone()),
                        ),
                )
                .child(
                    // The button reaches the notice's corner, so its icon lines up with the text's first line.
                    look::icon_button(
                        "phone-failure-close",
                        IconName::X,
                        tokens.text_muted,
                        look::Icon::Control,
                    )
                    .flex_none()
                    .mt(px(-space::ROWS))
                    .mr(px(-space::ROWS))
                    .tooltip(tr!("phone.close"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.failure = None;
                        cx.notify();
                    })),
                )
        });
        let actions = div()
            .flex_none()
            .px(px(MARGIN))
            .pt(px(space::ROWS))
            .pb(px(space::ROWS).max(insets.bottom + px(look::ABOVE_HOME)))
            .bg(tokens.chrome)
            .flex()
            .gap(px(space::RELATED))
            .child(
                look::button(
                    &tokens,
                    "phone-open",
                    ButtonVariant::Secondary,
                    Some(IconName::Upload),
                    tr!("phone.open_file"),
                )
                .flex_1()
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_file(cx))),
            )
            .child(
                look::button(
                    &tokens,
                    "phone-new",
                    ButtonVariant::Primary,
                    Some(IconName::Plus),
                    tr!("phone.new"),
                )
                .flex_1()
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.new_sheet = Some(sheet::Drawer::opening(
                        ui::motion::now(cx),
                        cx.reduce_motion(),
                    ));
                    cx.notify();
                })),
            );
        let clear = Rgba {
            a: 0.0,
            ..tokens.chrome
        };
        let screen = div()
            .size_full()
            .flex()
            .flex_col()
            .pt(insets.top)
            .bg(tokens.chrome)
            .child(header)
            .child(title)
            .children(tools)
            .children(failure)
            .child(
                leave_search(div().flex_1().min_h(px(0.0)).relative().child(list)).when(
                    !self.docs.is_empty() || self.loading,
                    |list| {
                        list.child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_0()
                                .right_0()
                                .h(px(FADE))
                                .bg(gpui::linear_gradient(
                                    180.0,
                                    gpui::linear_color_stop(clear, 0.0),
                                    gpui::linear_color_stop(tokens.chrome, 1.0),
                                )),
                        )
                    },
                ),
            )
            .child(div().flex_none().h(px(BORDER)).bg(tokens.hairline))
            .child(actions);
        let sheet = self
            .new_sheet
            .as_ref()
            .or(self.managing.as_ref().map(|managed| &managed.sheet));
        div()
            .size_full()
            .relative()
            .child(backdrop::behind(screen, sheet, window, cx))
            .when(self.new_sheet.is_some(), |this| {
                this.child(self.render_new_sheet(window, cx))
            })
            .children(self.render_managing(window, cx))
            .into_any_element()
    }

    /// The search field and the order of the list.
    fn render_tools(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        use gpui::Focusable as _;
        let searching = self.search.read(cx).focus_handle(cx).is_focused(window);
        let clear = (!self.search.read(cx).value().is_empty()).then(|| {
            look::icon_button(
                "phone-search-clear",
                IconName::X,
                tokens.text_muted,
                look::Icon::Segment,
            )
            // The button is as tall as the field, which leaves this much at its end.
            .mr(px(-space::ROWS))
            .tooltip(tr!("phone.search_clear"))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.search
                    .update(cx, |search, cx| search.set_value("", window, cx));
                cx.notify();
            }))
        });
        let sort = if self.by_name {
            tr!("phone.sort_name")
        } else {
            tr!("phone.sort_recent")
        };
        div()
            .flex_none()
            .px(px(MARGIN))
            .pt(px(space::GROUPS + BORDER))
            .pb(px(space::RELATED - BORDER))
            .flex()
            .gap(px(space::RELATED))
            .child(
                div().flex_1().min_w(px(0.0)).child(
                    ui::touch_input(&self.search)
                        .bordered(false)
                        .bg(tokens.recessed)
                        .phone_text(Text::Row)
                        .px(px(space::ROWS))
                        .gap(px(space::RELATED))
                        .when(searching, |field| field.shadow(look::focus_ring(&tokens)))
                        .prefix(look::icon(
                            IconName::Search,
                            tokens.text_faint,
                            look::Icon::Control,
                        ))
                        .when_some(clear, |field, clear| field.suffix(clear)),
                ),
            )
            .child(
                ui::control("phone-sort", ButtonVariant::Secondary, ButtonSize::Default)
                    .h(ui::height(Control::Touch))
                    .flex_none()
                    .bg(tokens.chrome)
                    .pl(px(space::RELATED + FOCUS_RING - BORDER))
                    .pr(px(space::ROWS - BORDER))
                    .accessibility_label(sort)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(look::OPTION_GAP))
                            .phone_text(Text::Support)
                            .child(look::icon_at(
                                "icons/sort-ascending.svg",
                                tokens.text,
                                look::Icon::Control,
                            ))
                            .child(sort),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.by_name = !this.by_name;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// The rows' placeholders, while the files are read.
    fn render_loading(&self) -> AnyElement {
        let tokens = self.tokens;
        div()
            .size_full()
            .overflow_hidden()
            .children(LOADING.iter().enumerate().map(|(i, (name, line))| {
                file_row(&tokens, i > 0)
                    .child(
                        div()
                            .ml(px(MARGIN))
                            .size(px(look::THUMB))
                            .flex_none()
                            .rounded(ui::radius(ui::Component::Chip))
                            .bg(look::placeholder(&tokens)),
                    )
                    .child(
                        div()
                            .ml(px(space::ROWS))
                            .pt(px(look::OVER_BONES))
                            .flex()
                            .flex_col()
                            .gap(px(look::BONE_GAP))
                            .child(look::bone(&tokens, *name, 12.0))
                            .child(look::bone(&tokens, *line, 10.0)),
                    )
            }))
            .into_any_element()
    }

    fn render_empty(&self, window: &Window) -> AnyElement {
        let tokens = self.tokens;
        let (w, h) = EMPTY_SIZE;
        div()
            .id("phone-empty")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(EMPTY_ABOVE))
            .child(
                div().flex_none().w(px(w)).h(px(h)).children(
                    empty_drawing(&tokens, window.scale_factor())
                        .map(|drawing| img(gpui::ImageSource::Render(drawing)).w(px(w)).h(px(h))),
                ),
            )
            .child(
                div()
                    .flex_none()
                    .mt(px(space::GROUPS))
                    .phone_text(Text::Sheet)
                    .child(tr!("phone.empty_title")),
            )
            .child(
                div()
                    .flex_none()
                    .mt(px(space::LABEL))
                    .max_w(px(EMPTY_TEXT))
                    .phone_text(Text::Body)
                    .text_color(tokens.text_muted)
                    .text_center()
                    .child(tr!("phone.empty_detail")),
            )
            .into_any_element()
    }

    /// The notice at the top of the list once the browser's room is almost used up.
    fn render_nearly_full(&self) -> Option<AnyElement> {
        let share = self.used as f64 / preferences::BROWSER_ROOM;
        if share < NEARLY_FULL {
            return None;
        }
        let tokens = self.tokens;
        let (used, room) = (
            preferences::megabytes(self.used as f64),
            preferences::megabytes(preferences::BROWSER_ROOM),
        );
        let track = Rgba {
            a: if tokens.dark { 0.18 } else { 0.16 },
            ..tokens.warning
        };
        Some(
            div()
                .mx(px(MARGIN))
                .mt(px(space::GROUPS))
                .mb(px(space::LABEL))
                .p(px(space::ROWS))
                .rounded(ui::radius(ui::Component::Menu))
                .bg(tokens.warning_wash)
                .flex()
                .gap(px(space::ROWS))
                .child(look::icon(
                    IconName::TriangleAlert,
                    tokens.warning,
                    look::Icon::Control,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .phone_text(Text::Button)
                                .child(tr!("phone.storage_low_title")),
                        )
                        .child(
                            div()
                                .mt(px(look::UNDER_NAME))
                                .phone_text(Text::Label)
                                .text_color(tokens.text_muted)
                                .child(look::with_values(
                                    tr!("phone.storage_low", used = used, room = room),
                                    &[&used, &room],
                                )),
                        )
                        .child(div().mt(px(look::OVER_METER)).child(look::meter(
                            share as f32,
                            tokens.warning,
                            track,
                        ))),
                )
                .into_any_element(),
        )
    }

    /// The picture of file `doc` in the list.
    fn picture(&self, doc: &crate::doc::Document) -> AnyElement {
        let tokens = self.tokens;
        if doc.presentation().is_some() {
            return centered(slide_sign(&tokens, 48.0));
        }
        if doc.paper().is_some() {
            return centered(page_sign(&tokens));
        }
        self.pictures
            .borrow_mut()
            .entry(doc.id)
            .or_insert_with(|| crate::starters::Thumbnail::new(&doc.diagram, &tokens, look::THUMB))
            .whole()
    }

    /// The files the list shows: those the searched words find, in the chosen order.
    fn shown(&self, cx: &Context<Self>) -> Vec<&crate::doc::Document> {
        let query = self.search.read(cx).value();
        let mut shown: Vec<_> = self
            .docs
            .iter()
            .filter(|doc| found(&query, &doc.title(), file_kind(doc)))
            .collect();
        if self.by_name {
            shown.sort_by_cached_key(|doc| cardinal_core::text::fold(&doc.title()));
        }
        shown
    }

    fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        let shown = self.shown(cx);
        if shown.is_empty() {
            return div()
                .size_full()
                .pt(px(space::SECTIONS))
                .px(px(MARGIN * 2.0))
                .text_center()
                .phone_text(Text::Body)
                .text_color(tokens.text_muted)
                .child(tr!("phone.no_results"))
                .into_any_element();
        }
        let now = chrono::Local::now();
        let rows = shown.into_iter().enumerate().map(|(i, doc)| {
            let id = doc.id;
            let kind = file_kind(doc);
            let detail = match self
                .edited
                .get(&id)
                .and_then(|edited| edited_label(*edited, now))
            {
                Some(edited) => format!("{kind} · {edited}"),
                None => kind.to_string(),
            };
            let button = ui::plain_button(SharedString::from(format!("phone-doc-{id}")))
                .w_full()
                .h(px(look::FILE_ROW))
                .pl(px(MARGIN - FOCUS_RING))
                .pr_0()
                .justify_start()
                .accessibility_label(doc.title())
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .items_center()
                        .gap(px(space::ROWS))
                        .child(thumb(&tokens, self.picture(doc)))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .items_start()
                                .gap(px(look::UNDER_NAME))
                                .child(
                                    div()
                                        .w_full()
                                        .phone_text(Text::Row)
                                        .text_color(tokens.text)
                                        .truncate()
                                        .child(doc.title()),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .phone_text(Text::Label)
                                        .text_color(tokens.text_muted)
                                        .truncate()
                                        .child(detail),
                                ),
                        ),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.reopen(id, cx)));
            let more = look::icon_button(
                SharedString::from(format!("phone-doc-more-{id}")),
                IconName::Ellipsis,
                tokens.text_muted,
                look::Icon::Control,
            )
            .tooltip(tr!("phone.more"))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.manage(id, cx)));
            file_row(&tokens, i > 0)
                .pr(px(space::INSIDE))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(button)
                        .child(held(cx.entity(), move |this, cx| this.manage(id, cx))),
                )
                .child(more)
        });
        div()
            .id("phone-docs")
            .size_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.list)
            .children(self.render_nearly_full())
            .children(rows)
            .child(div().flex_none().h(px(FADE)))
            .into_any_element()
    }

    /// One choice of the sheet of new diagrams: a picture of what it starts with, and its name under it.
    fn tile(
        &self,
        id: SharedString,
        label: &'static str,
        picture: AnyElement,
    ) -> gpui_component::button::Button {
        let tokens = self.tokens;
        ui::plain_button(id)
            .w_full()
            .px_0()
            .accessibility_label(label)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(look::OPTION_GAP))
                    .child(
                        div()
                            .w_full()
                            .h(px(look::TILE))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(ui::radius(ui::Component::Control))
                            .border_1()
                            .border_color(tokens.hairline_strong)
                            .bg(tokens.sheet)
                            .overflow_hidden()
                            .child(picture),
                    )
                    .child(
                        div()
                            .w_full()
                            .pb(px(look::OPTION_GAP))
                            .text_center()
                            .phone_text(Text::Label)
                            .text_color(tokens.text)
                            .truncate()
                            .child(label),
                    ),
            )
    }

    /// Lowers the sheet of new diagrams, and drops it once it is down.
    pub(super) fn close_new(&mut self, cx: &mut Context<Self>) {
        let reduced = cx.reduce_motion();
        let now = ui::motion::now(cx);
        let Some(drawer) = self.new_sheet.as_mut().filter(|drawer| !drawer.closing()) else {
            return;
        };
        let number = drawer.close(now, reduced);
        let duration = drawer.duration();
        self.after_new_closes(duration, number, cx);
    }

    fn after_new_closes(
        &mut self,
        duration: std::time::Duration,
        number: u64,
        cx: &mut Context<Self>,
    ) {
        sheet::after_close(
            duration,
            move |this: &Self| {
                this.new_sheet
                    .as_ref()
                    .is_some_and(|drawer| drawer.gone(number))
            },
            |this, cx| {
                this.new_sheet = None;
                this.new_all = false;
                cx.notify();
            },
            cx,
        );
        cx.notify();
    }

    fn pull_new(&mut self, phase: gpui::TouchPhase, y: f32, cx: &mut Context<Self>) {
        let reduced = cx.reduce_motion();
        let now = ui::motion::now(cx);
        let Some(drawer) = &mut self.new_sheet else {
            return;
        };
        let closed = drawer.follow(phase, y, now, reduced);
        let duration = drawer.duration();
        match closed {
            Some(number) => self.after_new_closes(duration, number, cx),
            None => cx.notify(),
        }
    }

    /// The tile that starts a blank diagram of `kind`, pictured by the cover of its first example.
    fn kind_tile(&self, kind: DiagramKind, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        let template = match kind {
            // The board of a retrospective says "whiteboard" better than the kanban that comes first.
            DiagramKind::Free => Template::named("Retro"),
            _ => Template::ALL
                .into_iter()
                .find(|template| template.kind == kind),
        };
        self.tile(
            SharedString::from(format!("phone-kind-{}", kind as usize)),
            short_label(kind),
            template.map_or_else(
                || {
                    crate::thumb::thumbnail(kind, tokens.text_muted, tokens.sheet)
                        .into_any_element()
                },
                |template| example(template, &tokens),
            ),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.start(kind, cx)))
        .into_any_element()
    }

    fn section(&self, label: &'static str, tiles: Vec<AnyElement>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(
                div()
                    .phone_text(Text::Label)
                    .text_color(self.tokens.text_muted)
                    .child(label),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(3)
                    .gap(px(space::RELATED))
                    // The button's transparent focus edge lies outside its tile.
                    .children(
                        tiles
                            .into_iter()
                            .map(|tile| div().m(px(-FOCUS_RING)).child(tile)),
                    ),
            )
    }

    /// The tiles of what is written rather than drawn, and the one that lists every kind of diagram.
    fn writing(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tokens = self.tokens;
        let document = Template::named("Document")
            .map_or_else(|| page_sign(&tokens), |template| example(template, &tokens));
        vec![
            self.tile("phone-new-paper".into(), tr!("phone.document"), document)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.start_paper(cx)))
                .into_any_element(),
            self.tile(
                "phone-new-slides".into(),
                tr!("phone.presentation"),
                slide_sign(&tokens, 64.0),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.start_presentation(cx)))
            .into_any_element(),
            self.tile(
                "phone-kind-all".into(),
                tr!("phone.all_kinds"),
                look::icon(IconName::LayoutGrid, tokens.text_muted, look::Icon::Back)
                    .into_any_element(),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.new_all = true;
                cx.notify();
            }))
            .into_any_element(),
        ]
    }

    /// The sheet that rises from the bottom with the kinds of diagram to start blank.
    fn render_new_sheet(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(drawer) = &self.new_sheet else {
            return div().into_any_element();
        };
        let tokens = self.tokens;
        let insets = super::insets(window);
        let content = if self.new_all {
            crate::kinds::Category::ALL
                .into_iter()
                .filter_map(|category| {
                    let tiles: Vec<AnyElement> =
                        crate::shell::start::catalog::kinds(Some(category))
                            .map(|kind| self.kind_tile(kind, cx))
                            .collect();
                    (!tiles.is_empty()).then(|| self.section(category.label(), tiles))
                })
                .collect::<Vec<_>>()
        } else {
            let kinds = KINDS
                .into_iter()
                .map(|kind| self.kind_tile(kind, cx))
                .collect();
            vec![
                self.section(tr!("phone.diagrams"), kinds),
                self.section(tr!("phone.writing"), self.writing(cx)),
            ]
        };
        let title = if self.new_all {
            tr!("phone.all_kinds")
        } else {
            tr!("phone.new")
        };
        let back = self.new_all.then(|| {
            look::icon_button(
                "phone-new-back",
                IconName::ChevronLeft,
                tokens.text,
                look::Icon::Back,
            )
            .tooltip(tr!("phone.back"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.new_all = false;
                cx.notify();
            }))
            .into_any_element()
        });
        let header = sheet_header(&tokens, title, back).child(
            look::icon_button(
                "phone-new-close",
                IconName::X,
                tokens.text_muted,
                look::Icon::Control,
            )
            .tooltip(tr!("phone.close"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_new(cx))),
        );
        let closing = drawer.closing();
        let (offset, scrim) = sheet::sample(drawer, window, cx);
        let sheet = div()
            .id("phone-new-sheet")
            .occlude()
            .absolute()
            .bottom(px(-offset))
            .left_0()
            .right_0()
            .max_h(window.viewport_size().height - insets.top - px(space::SECTIONS))
            .pb(insets.bottom + px(look::ABOVE_HOME))
            .bg(tokens.raised)
            .rounded_t(ui::radius(ui::Component::Dialog))
            .shadow(ui::shadow(
                &tokens,
                crate::theme::tokens::Elevation::Floating,
            ))
            .flex()
            .flex_col()
            .child(drawer.measure())
            .child(sheet::below(tokens.raised))
            .child(sheet::grip(drawer.grasp(), cx.entity(), Self::pull_new))
            .when(tokens.dark, |sheet| {
                sheet.border_t_1().border_color(tokens.hairline_strong)
            })
            .child(
                div()
                    .child(
                        div()
                            .pt(px(look::OVER_HANDLE))
                            .child(sheet::handle(look::handle(&tokens))),
                    )
                    .child(header),
            )
            .child(
                div()
                    .id("phone-kinds")
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .track_scroll(drawer.grasp().content())
                    .px(px(MARGIN))
                    .flex()
                    .flex_col()
                    .gap(px(space::ROWS))
                    .children(content),
            );
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("phone-new-scrim")
                    .absolute()
                    .inset_0()
                    .bg(gpui::black().opacity(scrim))
                    .when(!closing, |scrim| {
                        // A tap outside the sheet closes it; the sheet's own close button is the control for it.
                        scrim.occlude().on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| this.close_new(cx)),
                        )
                    }),
            )
            .child(sheet)
            .into_any_element()
    }
}

/// Whether the words of `query` are all in the `name` or the `kind` a file's row shows, whatever their case and accents.
fn found(query: &str, name: &str, kind: &str) -> bool {
    let row = cardinal_core::text::fold(&format!("{name} {kind}"));
    cardinal_core::text::fold(query)
        .split_whitespace()
        .all(|word| row.contains(word))
}

/// `list` letting go of the search field, and so of the keyboard, when it is touched.
fn leave_search(list: gpui::Div) -> gpui::Div {
    list.capture_any_mouse_down(|_, window, cx| window.blur(cx))
        .on_scroll(|_, window, cx| window.blur(cx))
}

/// A layer over a row that calls `act` when a finger rests on it, and keeps that finger's release from opening the row.
fn held(
    phone: gpui::Entity<Phone>,
    act: impl Fn(&mut Phone, &mut Context<Phone>) + 'static,
) -> impl IntoElement {
    gpui::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            window.on_mouse_event(move |event: &gpui::LongPressEvent, phase, window, cx| {
                if phase == gpui::DispatchPhase::Bubble
                    && event.phase == gpui::TouchPhase::Started
                    && hitbox.is_hovered(window)
                    && !window.default_prevented()
                {
                    window.capture_long_press(&phone);
                    window.prevent_default();
                    phone.update(cx, |phone, cx| act(phone, cx));
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// The top line of a sheet, with its `title` after the button `back`, if any; its other buttons go after it.
pub(super) fn sheet_header(
    tokens: &Tokens,
    title: impl Into<SharedString>,
    back: Option<AnyElement>,
) -> gpui::Div {
    div()
        .h(px(BAR))
        .flex_none()
        .pl(px(if back.is_some() {
            space::INSIDE
        } else {
            MARGIN
        }))
        .pr(px(space::INSIDE))
        .flex()
        .items_center()
        .children(back)
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .phone_text(Text::Sheet)
                .text_color(tokens.text)
                .truncate()
                .child(title.into()),
        )
}

/// A row of the list of files, with a line over it that starts under the names when it is not the first.
fn file_row(tokens: &Tokens, lined: bool) -> gpui::Div {
    div()
        .relative()
        .h(px(look::FILE_ROW))
        .flex_none()
        .flex()
        .items_center()
        .when(lined, |row| {
            row.child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(MARGIN + look::THUMB + space::ROWS))
                    .right(px(space::INSIDE))
                    .h(px(BORDER))
                    .bg(tokens.hairline),
            )
        })
}

/// `picture` in the frame of a file of the list.
fn thumb(tokens: &Tokens, picture: AnyElement) -> impl IntoElement {
    // A content mask has square corners, so a frame in the page's color rounds the picture's.
    const FRAME: f32 = 3.0;
    div()
        .relative()
        .flex_none()
        .size(px(look::THUMB))
        .rounded(px(look::THUMB_RADIUS))
        .bg(tokens.sheet)
        .overflow_hidden()
        .child(picture)
        .child(
            div()
                .absolute()
                .inset(px(-FRAME))
                .border(px(FRAME))
                .border_color(tokens.chrome)
                .rounded(px(look::THUMB_RADIUS + FRAME)),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .border_1()
                .border_color(tokens.hairline_strong)
                .rounded(px(look::THUMB_RADIUS)),
        )
}

fn centered(sign: AnyElement) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(sign)
        .into_any_element()
}

/// The diagram `template` starts with, for a tile.
fn example(template: Template, tokens: &Tokens) -> AnyElement {
    const SIZE: (u16, u16) = (92, 60);
    let (w, h) = SIZE;
    div()
        .w(px(f32::from(w)))
        .h(px(f32::from(h)))
        .child(crate::starters::color_cover(template, tokens, w, h))
        .into_any_element()
}

/// The sign of a presentation `w` pixels wide: a slide with a title, a line and a picture.
fn slide_sign(tokens: &Tokens, w: f32) -> AnyElement {
    let unit = w / 48.0;
    let ink = tokens.ink;
    let faded = |alpha: f32| Rgba { a: alpha, ..ink };
    let block = |x: f32, y: f32, w: f32, h: f32| {
        div()
            .absolute()
            .left(px(x * unit))
            .top(px(y * unit))
            .w(px(w * unit))
            .h(px(h * unit))
    };
    div()
        .relative()
        .flex_none()
        .w(px(w))
        .h(px(30.0 * unit))
        .child(
            block(0.0, 0.0, 48.0, 30.0)
                .border_1()
                .border_color(faded(0.35))
                .rounded(px(2.0 * unit)),
        )
        .child(block(5.0, 6.0, 22.0, 3.0).rounded(px(unit)).bg(ink))
        .child(block(5.0, 12.0, 14.0, 2.0).rounded(px(unit)).bg(faded(0.4)))
        .child(
            block(28.0, 13.0, 14.0, 10.0)
                .border_1()
                .border_color(faded(0.6))
                .rounded(px(1.5 * unit)),
        )
        .into_any_element()
}

/// The sign of a document: a page with a title and lines, drawn as [`slide_sign`] is.
fn page_sign(tokens: &Tokens) -> AnyElement {
    let ink = tokens.ink;
    let faded = |alpha: f32| Rgba { a: alpha, ..ink };
    let line = |y: f32, w: f32| {
        div()
            .absolute()
            .left(px(5.0))
            .top(px(y))
            .w(px(w))
            .h(px(2.0))
            .rounded(px(1.0))
            .bg(faded(0.4))
    };
    div()
        .relative()
        .flex_none()
        .w(px(32.0))
        .h(px(44.0))
        .border_1()
        .border_color(faded(0.35))
        .rounded(px(2.0))
        .child(line(6.0, 14.0).h(px(3.0)).bg(ink))
        .child(line(14.0, 20.0))
        .child(line(19.0, 20.0))
        .child(line(24.0, 16.0))
        .child(line(29.0, 20.0))
        .into_any_element()
}

thread_local! {
    /// The illustration of the empty screen as drawn, with the theme and the scale it was drawn for.
    static EMPTY_DRAWN: RefCell<Option<(bool, f32, Arc<gpui::RenderImage>)>> = const { RefCell::new(None) };
}

/// The illustration of the empty screen in the theme `tokens`, sharp at the screen's `scale`.
fn empty_drawing(tokens: &Tokens, scale: f32) -> Option<Arc<gpui::RenderImage>> {
    let kept = EMPTY_DRAWN.with(|drawn| {
        drawn
            .borrow()
            .as_ref()
            .filter(|(dark, at, _)| *dark == tokens.dark && *at == scale)
            .map(|(_, _, image)| image.clone())
    });
    if kept.is_some() {
        return kept;
    }
    let svg = empty_colors(tokens)
        .iter()
        .fold(EMPTY.to_string(), |svg, (from, to)| svg.replace(from, to))
        .replace(FIXED_LINE, THIN_LINE);
    let image = crate::paper::layout::rasterize(&svg, scale)?;
    EMPTY_DRAWN.with(|drawn| *drawn.borrow_mut() = Some((tokens.dark, scale, image.clone())));
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_says_how_long_ago_it_changed() {
        use chrono::TimeZone as _;
        let _language = crate::shell::modal::tests::LANGUAGE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cardinal_i18n::set_language("pt-BR");
        let Some(now) = chrono::Local
            .with_ymd_and_hms(2026, 12, 26, 15, 0, 0)
            .single()
        else {
            panic!("the time exists");
        };
        let ago = |hours: i64| {
            let edited = u64::try_from((now - chrono::Duration::hours(hours)).timestamp());
            edited_label(edited.unwrap_or_default(), now).unwrap_or_default()
        };
        assert_eq!(ago(0), "editado agora");
        assert_eq!(ago(2), "editado há 2 h");
        assert_eq!(ago(20), "editado ontem");
        assert_eq!(ago(72), "editado há 3 dias");
        assert_eq!(ago(24 * 14), "editado em 12 dez");
        assert_eq!(ago(24 * 365), "editado em 26 dez 2025");
    }

    #[test]
    fn a_search_finds_a_file_by_its_name_or_its_kind_whatever_the_accents() {
        assert!(found("", "Vendas", "Fluxograma"));
        assert!(found("  acao ", "Plano de Ação", "Quadro branco"));
        assert!(found("fluxo ven", "Vendas", "Fluxograma"));
        assert!(!found("vendas mapa", "Vendas", "Fluxograma"));
    }

    #[test]
    fn the_empty_screen_draws_in_both_themes() {
        for tokens in [Tokens::light(), Tokens::dark()] {
            assert!(empty_drawing(&tokens, 1.0).is_some());
        }
    }
}
