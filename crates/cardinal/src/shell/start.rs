use crate::theme::tokens::{inset, space};
use crate::ui::Face as _;
use cardinal_core::DiagramKind;
use cardinal_i18n::{tr, tr_n};
use gpui::{
    div, prelude::*, px, AnyElement, Context, Entity, ExternalPaths, FontWeight, IntoElement,
    ParentElement, SharedString, Styled, Subscription, Window,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::popover::Popover;
use gpui_component::scroll::ScrollableElement as _;
use gpui_kit_assets::IconName;

use crate::theme::{Tokens, DISPLAY_FONT};
use crate::ui;
use crate::ui::track::track;
use crate::workspace::Workspace;

/// The tiles and cards that create diagrams and open examples and templates.
mod cards;
/// Kind categories, what each destination lists and how a search matches.
pub mod catalog;
/// The gallery dialog, saving diagrams as templates and removing them.
mod gallery;
/// Headings, grids, chips and empty states the destinations share.
pub(crate) mod parts;
/// The previews that open over a card.
pub(crate) mod peek;
/// The recent files, as cards or a list.
mod recent;
/// The covers of the examples, drawn small and monochrome.
pub(crate) mod starters;
/// The settings shortcut at the foot of the sidebar.
mod status;
/// Small sketches of each diagram kind for the blank tiles.
pub(crate) mod thumb;

pub use catalog::{Category, StartTab};
pub use peek::{Peek, PeekPointer};
pub use recent::RecentDelegate;

/// Group name tying the drop overlay to the start screen area files are dragged over.
const DROP_GROUP: &str = "start-drop";

/// Width of the question that confirms discarding the autosaves: the book's small dialog, less its 20 px inset.
const DISCARD_W: f32 = 320.0;

/// Examples shown per category before "See all".
const EXAMPLES_PER_ROW: usize = 4;

/// Width of the start screen's sidebar, and of its icon-only form in a narrow window.
const SIDEBAR_W: f32 = 220.0;
const SIDEBAR_NARROW_W: f32 = 56.0;

/// Narrowest column of the "all kinds" grid that still shows the longest kind name whole, at 1360 px six fit.
const KIND_ROW_MIN_W: f32 = 165.0;
const KIND_GRID_GAP: f32 = space::ROWS;

/// Narrowest the start search field gets before the title beside it gives way.
const SEARCH_MIN_W: f32 = 200.0;
/// How far the kinds grid reaches past the content edges on each side together, so its icons line up with the text.
const KIND_GRID_BLEED: f32 = 2.0 * inset::CONTROL;

/// How many columns of at least `min_w` fit in `width` with `gap` between them, kept between `fewest` and `most`.
fn fit_columns(width: f32, min_w: f32, gap: f32, fewest: u16, most: u16) -> u16 {
    let fit = ((width + gap) / (min_w + gap)).floor();
    if !fit.is_finite() || fit < f32::from(fewest) {
        return fewest;
    }
    if fit > f32::from(most) {
        return most;
    }
    fit as u16
}

/// What the start screen remembers between renders.
pub struct StartState {
    pub tab: StartTab,
    /// Category chosen among the chips of the kinds, or `None` for every kind.
    pub kinds_filter: Option<Category>,
    /// Whether every kind is listed instead of the first few.
    pub kinds_all: bool,
    /// Category chosen among the chips of the examples, or `None` for all of them.
    pub examples_filter: Option<Category>,
    /// Subject chosen among the chips of the documents, or `None` for all of them.
    pub documents_filter: Option<String>,
    /// Whether the recent files are a list instead of cards.
    pub recent_list: bool,
    /// The search box of the header.
    pub search: Entity<InputState>,
    /// The open preview.
    pub peek: Option<Peek>,
    pub pointer: PeekPointer,
    /// Whether the question that confirms discarding the last session's autosaves is open beside its button.
    pub discard_open: bool,
    _subs: Vec<Subscription>,
}

impl StartState {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(search_hint(StartTab::All)));
        let sub = cx.subscribe_in(
            &search,
            window,
            |this: &mut Workspace, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.close_peek(cx);
                    cx.notify()
                }
                InputEvent::PressEnter { .. } => this.start_enter(window, cx),
                _ => {}
            },
        );
        Self {
            tab: StartTab::default(),
            kinds_filter: None,
            kinds_all: false,
            examples_filter: None,
            documents_filter: None,
            recent_list: false,
            search,
            peek: None,
            pointer: PeekPointer::default(),
            discard_open: false,
            _subs: vec![sub],
        }
    }
}

/// What the search box of `tab` says it searches.
fn search_hint(tab: StartTab) -> &'static str {
    match tab {
        StartTab::All => tr!("start.search.all"),
        StartTab::Examples => tr!("start.search.examples"),
        StartTab::Recent => tr!("start.search.recent"),
        StartTab::Mine => tr!("start.search.mine"),
        StartTab::Documents => tr!("start.search.documents"),
    }
}

/// A full-area hint that appears only while files are dragged over the start screen.
fn drop_overlay(tokens: &Tokens) -> impl IntoElement {
    let wash = tokens.accent_wash;
    let accent = tokens.accent;
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .p(px(inset::CARD))
        .opacity(0.0)
        .group_drag_over::<ExternalPaths>(DROP_GROUP, |s| s.opacity(1.0))
        .child(
            div()
                .size_full()
                .rounded(ui::radius(ui::Component::Control))
                .border_2()
                .border_dashed()
                .border_color(accent)
                .bg(wash)
                .flex()
                .items_center()
                .justify_center()
                .text_size(ui::text_size(ui::TextRole::Title))
                .font_weight(FontWeight::MEDIUM)
                .text_color(tokens.accent_text)
                .child(tr!("start.drop_hint")),
        )
}

impl Workspace {
    /// Switches the start screen to `tab`, with a clean search.
    pub(crate) fn set_start_tab(
        &mut self,
        tab: StartTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_peek(cx);
        self.start.tab = tab;
        self.start.kinds_all = false;
        self.start.examples_filter = None;
        self.start.documents_filter = None;
        self.start.search.update(cx, |state, cx| {
            state.set_value("", window, cx);
            state.set_placeholder(search_hint(tab), window, cx);
        });
        cx.notify();
    }

    /// What the search box holds, trimmed.
    fn start_query(&self, cx: &Context<Self>) -> String {
        self.start.search.read(cx).value().trim().to_string()
    }

    /// Enter in the search box: creates or opens the first result of the destination.
    fn start_enter(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let query = self.start_query(cx);
        if query.is_empty() {
            return;
        }
        match self.start.tab {
            StartTab::All => {
                if let Some(kind) = catalog::kinds_matching(&query).first().copied() {
                    self.open_blank(kind, cx);
                } else if let Some(template) = catalog::examples_matching(&query).first().copied() {
                    self.new_from_template(template, cx);
                }
            }
            StartTab::Examples => {
                if let Some(template) = catalog::examples_matching(&query).first().copied() {
                    self.new_from_template(template, cx);
                }
            }
            StartTab::Recent => {
                if let Some(row) = self.recent_matching(&query).first() {
                    let path = row.path.clone();
                    self.open_path(&path, cx);
                }
            }
            StartTab::Mine => {}
            StartTab::Documents => {
                let language = cardinal_i18n::language();
                let found = cardinal_paper::builtin_templates(language)
                    .into_iter()
                    .filter_map(Result::ok)
                    .find(|t| catalog::matches(&query, &[&t.title, &t.description]));
                if let Some(template) = found {
                    self.new_paper_doc(&template.slug, cx);
                }
            }
        }
    }

    /// Asks, beside the Discard button, whether to delete the autosaves left by the last session.
    pub(crate) fn discard_autosaves(
        &mut self,
        _window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) {
        self.start.discard_open = true;
        cx.notify();
    }

    /// Deletes the autosaves left by the last session without opening them.
    pub(crate) fn confirm_discard(&mut self, cx: &mut gpui::Context<Self>) {
        self.start.discard_open = false;
        crate::io::discard_recoverable();
        self.recovered = 0;
        cx.notify();
    }

    /// Renders the start screen: the destinations on the left, what the chosen one lists on the right.
    pub fn render_start(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        self.paper_thumbs(cx);
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .child(self.render_start_sidebar(tokens, cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .relative()
                    .group(DROP_GROUP)
                    .child(self.render_start_main(tokens, cx))
                    // The overlay takes the pointer, so it only exists during a drag or the cards below lose their hover.
                    .when(cx.has_active_drag(), |d| d.child(drop_overlay(tokens))),
            )
            .children(self.render_peek(tokens, cx))
    }

    fn render_start_main(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let padding = inset::PAGE;
        let content = self.render_start_tab(tokens, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(tokens.sheet)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && this.start.peek.is_some() {
                    this.close_peek(cx);
                    cx.stop_propagation();
                }
            }))
            .child(self.render_start_header(tokens, padding, cx))
            .children(
                self.render_recovery(tokens, cx)
                    .map(|banner| div().px(px(padding)).pb(px(space::ROWS)).child(banner)),
            )
            .child(
                div()
                    .id("start")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .px(px(padding))
                            .pt(px(space::TIGHT))
                            .pb(px(space::REGION))
                            .flex()
                            .flex_col()
                            .children(content),
                    ),
            )
    }

    /// What the chosen destination lists, narrowed by the search.
    fn render_start_tab(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let query = self.start_query(cx);
        match self.start.tab {
            StartTab::All if query.is_empty() => self.all_blocks(tokens, cx),
            StartTab::All => self.search_blocks(tokens, &query, cx),
            StartTab::Examples => self.examples_blocks(tokens, &query, cx),
            StartTab::Recent => self.render_recent(tokens, &query, cx),
            StartTab::Mine => self.mine_blocks(tokens, &query, cx),
            StartTab::Documents => self.documents_blocks(tokens, &query, cx),
        }
    }

    /// Columns of the grids of large tiles.
    /// Columns of the "all kinds" grid: as many as fit with each name whole, between three and six.
    fn kind_columns(&self) -> u16 {
        let narrow = self.narrow.get();
        let sidebar = if narrow { SIDEBAR_NARROW_W } else { SIDEBAR_W };
        let padding = if narrow { 32.0 } else { 40.0 };
        let content = self.viewport_w.get() - sidebar - 2.0 * padding + KIND_GRID_BLEED;
        fit_columns(content, KIND_ROW_MIN_W, KIND_GRID_GAP, 3, 6)
    }

    fn start_columns(&self, wide: u16, narrow: u16) -> u16 {
        if self.narrow.get() {
            narrow
        } else {
            wide
        }
    }

    /// The empty state of a search, with a button that clears it.
    pub(super) fn no_results(
        &self,
        tokens: &Tokens,
        query: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        parts::no_result(
            tokens,
            query,
            ui::button_with(tokens, "start-clear", ui::Kind::Quiet, |button| {
                button.icon_caption(IconName::X, tr!("start.clear_search"))
            })
            .on_click(cx.listener(|this, _, window, cx| {
                this.start
                    .search
                    .update(cx, |state, cx| state.set_value("", window, cx));
            })),
        )
    }

    /// A ghost button at the end of a heading that switches to another destination.
    fn heading_link(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        tab: StartTab,
        category: Option<Category>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        parts::link(id, label)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.set_start_tab(tab, window, cx);
                this.start.examples_filter = category;
            }))
            .into_any_element()
    }

    /// What the gallery dialog lists: every blank kind, the examples, the document templates and the user's own.
    pub(super) fn gallery_blocks(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rows = catalog::kinds(None)
            .map(|k| self.kind_row(tokens, k, cx))
            .collect();
        let items = catalog::examples(None)
            .map(|t| self.example_card(tokens, t, cx))
            .collect();
        let mut out = vec![
            parts::section(
                parts::heading(tokens, tr!("start.new_blank"), None, None),
                div().mx(px(-inset::CONTROL)).child(parts::grid(
                    3,
                    space::ROWS,
                    space::TIGHT,
                    rows,
                )),
            ),
            parts::section(
                parts::heading(tokens, tr!("start.templates"), None, None),
                parts::grid(4, space::GROUPS, space::GROUPS, items),
            ),
            self.documents_section(tokens, "", None, cx),
        ];
        let mine = self.mine_cards(tokens, "", cx);
        if !mine.is_empty() {
            out.push(parts::section(
                parts::heading(tokens, tr!("start.mine"), None, None),
                parts::grid(4, space::GROUPS, space::GROUPS, mine),
            ));
        }
        out
    }

    /// Tudo without a search: the kinds used most, every kind, the document templates and a row of examples.
    fn all_blocks(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tiles = self.start_columns(6, 3);
        let mut out = Vec::new();
        let used = cardinal_core::space::used_kinds(&self.settings.recent, usize::from(tiles));
        if !used.is_empty() {
            let items = used
                .into_iter()
                .map(|k| self.kind_tile(tokens, k, cx))
                .collect();
            out.push(parts::section(
                parts::heading(tokens, tr!("start.used"), None, None),
                parts::grid(tiles, space::GROUPS, space::GROUPS, items),
            ));
        }
        let kind_columns = self.kind_columns();
        out.push(self.kinds_section(tokens, kind_columns, cx));
        out.push(self.documents_section(tokens, "", Some(usize::from(tiles)), cx));
        let examples: Vec<_> = catalog::examples(None)
            .take(usize::from(self.start_columns(4, 2)))
            .collect();
        let items = examples
            .into_iter()
            .map(|t| self.example_card(tokens, t, cx))
            .collect();
        out.push(parts::section(
            parts::heading(
                tokens,
                tr!("start.examples"),
                Some(crate::templates::Template::ALL.len().to_string()),
                Some(self.heading_link(
                    "examples-all",
                    tr!("start.see_all"),
                    StartTab::Examples,
                    None,
                    cx,
                )),
            ),
            parts::grid(
                self.start_columns(4, 2),
                space::GROUPS,
                space::GROUPS,
                items,
            ),
        ));
        out
    }

    /// "All kinds": the category chips over compact rows, the first few unless all are asked for.
    fn kinds_section(
        &mut self,
        tokens: &Tokens,
        columns: u16,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let filter = self.start.kinds_filter;
        let mut chips = vec![parts::chip(
            tokens,
            "kinds-all",
            tr!("start.filter_all"),
            DiagramKind::ALL.len(),
            filter.is_none(),
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.start.kinds_filter = None;
            cx.notify();
        }))
        .into_any_element()];
        chips.extend(
            Category::ALL
                .into_iter()
                .filter(|c| c.kind_count() > 0)
                .map(|c| {
                    parts::chip(
                        tokens,
                        SharedString::from(format!("kinds-{c:?}")),
                        c.label(),
                        c.kind_count(),
                        filter == Some(c),
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.start.kinds_filter = Some(c);
                        cx.notify();
                    }))
                    .into_any_element()
                }),
        );
        let kinds: Vec<DiagramKind> = catalog::kinds(filter).collect();
        let more = !self.start.kinds_all && kinds.len() > cards::KINDS_SHOWN;
        let rows = kinds
            .iter()
            .take(if self.start.kinds_all {
                usize::MAX
            } else {
                cards::KINDS_SHOWN
            })
            .map(|k| self.kind_row(tokens, *k, cx))
            .collect();
        parts::section(
            parts::heading(
                tokens,
                tr!("start.all_kinds"),
                Some(DiagramKind::ALL.len().to_string()),
                None,
            ),
            div()
                .child(
                    track(
                        "kinds-chips",
                        div()
                            .mb(px(space::ROWS))
                            .flex()
                            .flex_wrap()
                            .gap(px(space::RELATED)),
                    )
                    .hover(tokens.hover)
                    .rounded(ui::radius(ui::Component::Control))
                    .items(chips),
                )
                .child(div().mx(px(-KIND_GRID_BLEED / 2.0)).child(parts::grid(
                    columns,
                    KIND_GRID_GAP,
                    space::TIGHT,
                    rows,
                )))
                .when(more, |d| {
                    d.child(
                        div()
                            .flex()
                            .ml(px(-inset::CONTROL))
                            .mt(px(space::RELATED))
                            .child(
                                parts::link(
                                    "kinds-more",
                                    tr!("start.show_all_kinds", n = kinds.len()),
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.start.kinds_all = true;
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                }),
        )
    }

    /// The document templates, or none of them when `query` matches nothing; the first `limit` of them, with a
    /// link to the Documents destination, when a limit is given.
    fn documents_section(
        &self,
        tokens: &Tokens,
        query: &str,
        limit: Option<usize>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut cards = self.paper_cards(tokens, query, None, cx);
        if cards.is_empty() {
            return div().into_any_element();
        }
        let total = cards.len();
        let link = limit.map(|limit| {
            cards.truncate(limit);
            self.heading_link(
                "documents-all",
                tr!("start.see_all"),
                StartTab::Documents,
                None,
                cx,
            )
        });
        parts::section(
            parts::heading(
                tokens,
                tr!("start.documents"),
                Some(total.to_string()),
                link,
            ),
            div()
                .flex()
                .flex_wrap()
                .gap(px(inset::PAGE))
                .children(cards),
        )
    }

    /// The Documents destination: chips by subject over every document template.
    fn documents_blocks(
        &mut self,
        tokens: &Tokens,
        query: &str,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let filter = self.start.documents_filter.clone();
        let templates: Vec<_> = cardinal_paper::builtin_templates(cardinal_i18n::language())
            .into_iter()
            .filter_map(Result::ok)
            .collect();
        let mut subjects: Vec<(String, &'static str, usize)> = Vec::new();
        for template in &templates {
            let Some(label) = catalog::document_category(&template.category) else {
                continue;
            };
            match subjects
                .iter_mut()
                .find(|(c, _, _)| *c == template.category)
            {
                Some((_, _, count)) => *count += 1,
                None => subjects.push((template.category.clone(), label, 1)),
            }
        }
        let mut chips = vec![parts::chip(
            tokens,
            "documents-all-chip",
            tr!("start.filter_all"),
            templates.len(),
            filter.is_none(),
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.start.documents_filter = None;
            cx.notify();
        }))
        .into_any_element()];
        chips.extend(subjects.into_iter().map(|(category, label, count)| {
            let on = filter.as_deref() == Some(category.as_str());
            parts::chip(
                tokens,
                SharedString::from(format!("documents-{category}")),
                label,
                count,
                on,
                cx,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.start.documents_filter = Some(category.clone());
                cx.notify();
            }))
            .into_any_element()
        }));
        let mut out = vec![track(
            "documents-chips",
            div()
                .mb(px(space::GROUPS))
                .flex()
                .flex_wrap()
                .gap(px(space::RELATED)),
        )
        .hover(tokens.hover)
        .rounded(ui::radius(ui::Component::Control))
        .items(chips)
        .into_any_element()];
        let cards = self.paper_cards(tokens, query, filter.as_deref(), cx);
        if cards.is_empty() {
            out.push(self.no_results(tokens, query, cx));
            return out;
        }
        out.push(
            div()
                .flex()
                .flex_wrap()
                .gap_x(px(inset::PAGE))
                .gap_y(px(space::SECTIONS))
                .children(cards)
                .into_any_element(),
        );
        out
    }

    /// Tudo with a search: the kinds, examples, documents and recent files that match.
    fn search_blocks(
        &mut self,
        tokens: &Tokens,
        query: &str,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let kinds = catalog::kinds_matching(query);
        let examples = catalog::examples_matching(query);
        let recent = self.recent_matching(query);
        let papers = self.paper_cards(tokens, query, None, cx);
        if kinds.is_empty() && examples.is_empty() && recent.is_empty() && papers.is_empty() {
            return vec![self.no_results(tokens, query, cx)];
        }
        let mut out = Vec::new();
        if !kinds.is_empty() {
            let columns = self.start_columns(3, 2);
            let count = tr_n!("start.results", kinds.len());
            let rows = kinds
                .iter()
                .map(|k| self.kind_row(tokens, *k, cx))
                .collect();
            out.push(parts::section(
                parts::heading(tokens, tr!("start.kinds"), Some(count), None),
                div().mx(px(-inset::CONTROL)).child(parts::grid(
                    columns,
                    space::GROUPS,
                    space::TIGHT,
                    rows,
                )),
            ));
        }
        if !examples.is_empty() {
            let columns = self.start_columns(4, 2);
            let total = examples.len();
            let items = examples
                .into_iter()
                .take(usize::from(columns))
                .map(|t| self.example_card(tokens, t, cx))
                .collect();
            let link = (total > usize::from(columns)).then(|| {
                self.heading_link(
                    "search-examples",
                    tr!("start.see_n", n = total),
                    StartTab::Examples,
                    None,
                    cx,
                )
            });
            out.push(parts::section(
                parts::heading(
                    tokens,
                    tr!("start.examples"),
                    Some(tr_n!("start.results", total)),
                    link,
                ),
                parts::grid(columns, space::GROUPS, space::GROUPS, items),
            ));
        }
        if !papers.is_empty() {
            out.push(self.documents_section(tokens, query, None, cx));
        }
        if !recent.is_empty() {
            let columns = self.start_columns(4, 3);
            let count = tr_n!("start.results", recent.len());
            let cards = recent
                .iter()
                .enumerate()
                .map(|(i, row)| self.recent_card(tokens, row, i, cx))
                .collect();
            out.push(parts::section(
                parts::heading(tokens, tr!("start.recent"), Some(count), None),
                parts::grid(columns, space::GROUPS, space::GROUPS, cards),
            ));
        }
        out
    }

    /// The Examples destination: category chips, then a row per category, or every example of the chosen one.
    fn examples_blocks(
        &mut self,
        tokens: &Tokens,
        query: &str,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let filter = self.start.examples_filter;
        let columns = self.start_columns(4, 2);
        let mut chips = vec![parts::chip(
            tokens,
            "examples-all",
            tr!("start.filter_all"),
            crate::templates::Template::ALL.len(),
            filter.is_none(),
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.start.examples_filter = None;
            cx.notify();
        }))
        .into_any_element()];
        chips.extend(
            Category::ALL
                .into_iter()
                .filter(|c| c.example_count() > 0)
                .map(|c| {
                    parts::chip(
                        tokens,
                        SharedString::from(format!("examples-{c:?}")),
                        c.label(),
                        c.example_count(),
                        filter == Some(c),
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.start.examples_filter = Some(c);
                        cx.notify();
                    }))
                    .into_any_element()
                }),
        );
        let mut out = vec![track(
            "examples-chips",
            div()
                .mb(px(space::GROUPS))
                .flex()
                .flex_wrap()
                .gap(px(space::RELATED)),
        )
        .hover(tokens.hover)
        .rounded(ui::radius(ui::Component::Control))
        .items(chips)
        .into_any_element()];
        let found: Vec<_> = catalog::examples_matching(query)
            .into_iter()
            .filter(|t| filter.is_none_or(|c| crate::kinds::ui(t.kind).category == c))
            .collect();
        if found.is_empty() {
            out.push(self.no_results(tokens, query, cx));
            return out;
        }
        if filter.is_some() || !query.is_empty() {
            let items = found
                .into_iter()
                .map(|t| self.example_card(tokens, t, cx))
                .collect();
            out.push(parts::grid(columns, space::GROUPS, space::GROUPS, items).into_any_element());
            return out;
        }
        for category in Category::ALL {
            let of: Vec<_> = found
                .iter()
                .copied()
                .filter(|t| crate::kinds::ui(t.kind).category == category)
                .collect();
            if of.is_empty() {
                continue;
            }
            let total = of.len();
            let link = (total > usize::from(columns).min(EXAMPLES_PER_ROW)).then(|| {
                parts::link(
                    SharedString::from(format!("see-{category:?}")),
                    tr!("start.see_n", n = total),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.start.examples_filter = Some(category);
                    cx.notify();
                }))
                .into_any_element()
            });
            let items = of
                .into_iter()
                .take(usize::from(columns))
                .map(|t| self.example_card(tokens, t, cx))
                .collect();
            out.push(parts::section(
                parts::heading(tokens, category.label(), Some(total.to_string()), link),
                parts::grid(columns, space::GROUPS, space::GROUPS, items),
            ));
        }
        out
    }

    /// The user's own templates, or the drawing that says there are none.
    fn mine_blocks(
        &mut self,
        tokens: &Tokens,
        query: &str,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.my_templates.is_empty() {
            return vec![parts::empty(
                tokens,
                parts::Illustration::Templates,
                tr!("start.mine_none"),
                None,
            )];
        }
        let cards = self.mine_cards(tokens, query, cx);
        if cards.is_empty() {
            return vec![self.no_results(tokens, query, cx)];
        }
        vec![parts::grid(
            self.start_columns(4, 2),
            space::GROUPS,
            space::GROUPS,
            cards,
        )
        .into_any_element()]
    }

    fn render_start_sidebar(&self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.start.tab;
        let narrow = self.narrow.get();
        let item = |id: &'static str,
                    icon: IconName,
                    label: &'static str,
                    count: Option<usize>,
                    tab: StartTab| {
            let on = current == tab;
            let tint = if on { tokens.text } else { tokens.text_muted };
            ui::track_button(id, tint, tokens.text, cx)
                .h(ui::height(ui::Control::ListRow))
                .rounded(ui::radius(ui::Component::ListRow))
                .flex()
                .items_center()
                .text_size(ui::text_size(ui::TextRole::Body))
                .font_weight(if on {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(tint)
                .when(narrow, |d| d.w(px(36.0)).tooltip(label))
                .when(!narrow, |d| d.w_full().px(px(inset::CONTROL)))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.set_start_tab(tab, window, cx)),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(space::RELATED))
                                .min_w(px(0.0))
                                .child(ui::icon_sized(icon, tint, ui::Region::Sidebar))
                                .when(!narrow, |d| d.child(label)),
                        )
                        .when(!narrow, |d| {
                            d.children(count.map(|count| {
                                div()
                                    .text_size(ui::text_size(ui::TextRole::Control))
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(tokens.text_muted)
                                    .child(SharedString::from(count.to_string()))
                            }))
                        }),
                )
        };
        const TABS: [StartTab; 4] = [
            StartTab::All,
            StartTab::Examples,
            StartTab::Recent,
            StartTab::Mine,
        ];
        let rows = track("start-tabs", div().flex().flex_col().gap(px(space::TIGHT)))
            .selected(TABS.iter().position(|tab| *tab == current), tokens.selected)
            .hover(tokens.hover)
            .rounded(ui::radius(ui::Component::ListRow))
            .item(item(
                "start-all",
                IconName::LayoutGrid,
                tr!("start.all_templates"),
                None,
                StartTab::All,
            ))
            .item(item(
                "start-examples",
                IconName::Image,
                tr!("start.examples"),
                Some(crate::templates::Template::ALL.len()),
                StartTab::Examples,
            ))
            .item(item(
                "start-recent",
                IconName::Clock,
                tr!("start.recent"),
                Some(self.settings.recent.len()),
                StartTab::Recent,
            ))
            .item(item(
                "start-mine",
                IconName::Star,
                tr!("start.mine"),
                Some(self.my_templates.len()),
                StartTab::Mine,
            ));
        div()
            .w(px(if narrow { SIDEBAR_NARROW_W } else { SIDEBAR_W }))
            .flex_none()
            .px(px(inset::CONTROL))
            .py(px(inset::PANEL))
            .bg(tokens.panel)
            .border_r_1()
            .border_color(tokens.hairline)
            .flex()
            .flex_col()
            .child(rows)
            .child(div().flex_1())
            .child(self.render_start_footer(tokens, cx))
    }

    /// The name of the current workspace and, when it has a folder, the folder's path.
    pub(crate) fn space_caption(&self) -> (String, Option<String>) {
        let path = self
            .settings
            .space
            .as_ref()
            .map(|root| root.display().to_string());
        (self.settings.space_name.clone(), path)
    }

    fn render_start_header(
        &self,
        tokens: &Tokens,
        padding: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let title = match self.start.tab {
            StartTab::All => tr!("start.title"),
            StartTab::Examples => tr!("start.examples"),
            StartTab::Recent => tr!("start.recent"),
            StartTab::Mine => tr!("start.mine"),
            StartTab::Documents => tr!("start.documents"),
        };
        let narrow = self.narrow.get();
        let (space_name, space_path) = self.space_caption();
        let caption = div()
            .flex_none()
            .px(px(padding))
            .pt(px(space::SECTIONS))
            .flex()
            .items_baseline()
            .gap(px(space::RELATED))
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(space_name)),
            )
            .children(space_path.map(|path| {
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(path))
            }));
        let header = div()
            .flex_none()
            .px(px(padding))
            .pt(px(space::ROWS))
            .pb(px(space::GROUPS))
            .flex()
            .items_center()
            .gap(px(space::GROUPS))
            .child(
                div()
                    .min_w(px(0.0))
                    .text_size(ui::text_size(ui::TextRole::Heading))
                    .font_family(DISPLAY_FONT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(title),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(SEARCH_MIN_W))
                    .flex()
                    .justify_end()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(if narrow { 260.0 } else { 380.0 }))
                            .child(ui::input(&self.start.search).cleanable(true).prefix(
                                ui::icon_sized(
                                    IconName::Search,
                                    tokens.text_muted,
                                    ui::Region::Field,
                                ),
                            )),
                    ),
            )
            .child(
                ui::button_with(tokens, "start-import", ui::Kind::Quiet, |button| {
                    button.icon_caption(IconName::Upload, tr!("start.import"))
                })
                .on_click(cx.listener(|this, _, _, cx| this.open_dialog(cx))),
            );
        div().flex_none().child(caption).child(header)
    }

    /// The banner offering to restore documents autosaved by a previous session, if any.
    /// The Discard button of the recovery banner, and the question it asks in a popover under it: a destructive
    /// action is confirmed where it was asked for, not in a dialog across the screen.
    fn discard_question(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let workspace = cx.entity().downgrade();
        let tokens = *tokens;
        Popover::new("discard-question")
            .anchor(gpui::Anchor::TopRight)
            .open(self.start.discard_open)
            .on_open_change({
                let workspace = workspace.clone();
                move |open, _, cx| {
                    let open = *open;
                    if let Some(workspace) = workspace.upgrade() {
                        workspace.update(cx, |this, cx| {
                            this.start.discard_open = open;
                            cx.notify();
                        });
                    }
                }
            })
            .trigger(ui::button(
                &tokens,
                "discard",
                tr!("shell.discard"),
                ui::Kind::Quiet,
            ))
            .content(move |_, _, _| {
                let cancel = workspace.clone();
                let confirm = workspace.clone();
                div()
                    .w(px(DISCARD_W))
                    .p(px(inset::CARD))
                    .flex()
                    .flex_col()
                    .gap(px(space::GROUPS))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(space::LABEL))
                            .child(
                                div()
                                    .text_size(ui::text_size(ui::TextRole::Body))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(tokens.text)
                                    .child(tr!("shell.discard_title")),
                            )
                            .child(
                                div()
                                    .text_size(ui::text_size(ui::TextRole::Body))
                                    .text_color(tokens.text_muted)
                                    .child(tr!("shell.discard_detail")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(space::RELATED))
                            .child(
                                ui::button(
                                    &tokens,
                                    "discard-cancel",
                                    tr!("shell.cancel"),
                                    ui::Kind::Quiet,
                                )
                                .on_click(move |_, _, cx| {
                                    if let Some(workspace) = cancel.upgrade() {
                                        workspace.update(cx, |this, cx| {
                                            this.start.discard_open = false;
                                            cx.notify();
                                        });
                                    }
                                }),
                            )
                            .child(
                                ui::button(
                                    &tokens,
                                    "discard-confirm",
                                    tr!("shell.discard"),
                                    ui::Kind::Danger,
                                )
                                .on_click(move |_, _, cx| {
                                    if let Some(workspace) = confirm.upgrade() {
                                        workspace.update(cx, |this, cx| this.confirm_discard(cx));
                                    }
                                }),
                            ),
                    )
            })
            .into_any_element()
    }

    fn render_recovery(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let recovered = self.recovered;
        (recovered > 0).then(|| {
            div()
                .py(px(inset::PANEL))
                .pl(px(inset::PANEL))
                .pr(px(inset::PANEL))
                .rounded(ui::radius(ui::Component::Control))
                .bg(tokens.panel)
                .border_1()
                .border_color(tokens.hairline_strong)
                .flex()
                .items_center()
                .gap(px(space::ROWS))
                .child(ui::icon_sized(
                    IconName::Clock,
                    tokens.text,
                    ui::Region::Card,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(ui::text_size(ui::TextRole::Body))
                        .font_weight(FontWeight::MEDIUM)
                        .child(SharedString::from(tr_n!("shell.unsaved", recovered))),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(space::TIGHT))
                        .child(self.discard_question(tokens, cx))
                        .child(
                            ui::button(tokens, "recover", tr!("shell.recover"), ui::Kind::Primary)
                                .on_click(cx.listener(|this, _, _, cx| this.recover(cx))),
                        ),
                )
        })
    }
}

#[cfg(test)]
mod tests;
