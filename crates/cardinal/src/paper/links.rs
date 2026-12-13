//! Links inside the text: Ctrl+K gives the selected words a figure, a section or another document to lead to; Ctrl+click
//! follows a link, scrolling to its target and offering the way back, and a link to nothing offers a new target or to
//! be removed.

use crate::theme::tokens::{SPACE_10, SPACE_12, SPACE_2, SPACE_4, SPACE_6, SPACE_8};
use std::ops::Range;
use std::time::{Duration, Instant};

use cardinal_core::paper::{edit, BlockId};
use cardinal_i18n::tr;
use cardinal_paper::Destination;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, Anchor, AnyElement, Context, FontWeight,
    Pixels, Point, SharedString, Window,
};
use gpui_component::button::Button;
use gpui_component::{Icon, Sizable};
use gpui_kit_assets::IconName;

use super::insert::{chip, menu_panel, menu_row};
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// How long the target of a followed link stays marked.
const FLASH: Duration = Duration::from_millis(1600);

/// What the choice of a link's target lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkTab {
    Figure,
    Section,
    Document,
}

impl LinkTab {
    const ALL: [LinkTab; 3] = [LinkTab::Figure, LinkTab::Section, LinkTab::Document];

    fn label(self) -> &'static str {
        match self {
            LinkTab::Figure => tr!("paper.link.figure"),
            LinkTab::Section => tr!("paper.link.section"),
            LinkTab::Document => tr!("paper.link.document"),
        }
    }
}

/// The open choice of a link's target: which words it is for and where it sits.
pub(crate) struct LinkPicker {
    pub tab: LinkTab,
    pub block: BlockId,
    /// The bytes of the block's text the link replaces: the selected words, or a whole link being retargeted.
    pub range: Range<usize>,
    /// The words the link shows.
    pub label: String,
    pub at: Point<Pixels>,
}

/// The card of a link that leads nowhere.
pub(crate) struct BrokenCard {
    pub block: BlockId,
    pub full: Range<usize>,
    pub label: String,
    pub target: String,
    pub at: Point<Pixels>,
}

/// One row of the choice of a target.
struct LinkOption {
    target: String,
    name: String,
    hint: String,
    tag: Option<&'static str>,
}

impl Workspace {
    /// Whether Ctrl+K should choose a link target: words are selected in the block being written.
    pub(crate) fn paper_link_wanted(&self, cx: &gpui::App) -> bool {
        self.paper.editing.is_some() && !self.paper.input.read(cx).selected_range().is_empty()
    }

    /// Opens the choice of a target for the words selected in the block being written.
    pub(crate) fn open_paper_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(block) = self.paper.editing.as_ref().map(|e| e.block) else {
            return;
        };
        let range = self.paper.input.read(cx).selected_range();
        let Some(label) = self
            .selected_block()
            .and_then(|b| b.kind.text())
            .and_then(|text| text.get(range.clone()))
            .map(str::to_string)
        else {
            return;
        };
        let at = self.block_anchor(block);
        self.start_link_picker(
            LinkPicker {
                tab: LinkTab::Figure,
                block,
                range,
                label,
                at,
            },
            window,
            cx,
        );
    }

    fn start_link_picker(
        &mut self,
        picker: LinkPicker,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.paper.broken = None;
        self.paper.link = Some(picker);
        self.paper
            .link_search
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.paper
            .link_search
            .update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    fn close_paper_link(&mut self, cx: &mut Context<Self>) {
        self.paper.link = None;
        self.paper.broken = None;
        cx.notify();
    }

    /// The targets the open choice lists for its tab, filtered by the search box.
    fn link_options(&self, tab: LinkTab, cx: &gpui::App) -> Vec<LinkOption> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let Some(paper) = doc.paper() else {
            return Vec::new();
        };
        let targets = cardinal_paper::link_targets(paper, doc.project_ref());
        let query = self
            .paper
            .link_search
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let options: Vec<LinkOption> = match tab {
            LinkTab::Figure => targets
                .figures
                .into_iter()
                .map(|figure| LinkOption {
                    target: figure.target,
                    name: figure.name,
                    hint: tr!("paper.props.diagram_n", n = figure.number),
                    tag: Some("D"),
                })
                .collect(),
            LinkTab::Section => targets
                .sections
                .into_iter()
                .map(|section| LinkOption {
                    target: section.target,
                    name: section.title,
                    hint: format!("H{}", section.level),
                    tag: None,
                })
                .collect(),
            LinkTab::Document => targets
                .documents
                .into_iter()
                .map(|document| LinkOption {
                    target: document.target,
                    name: document.name,
                    hint: document.code,
                    tag: None,
                })
                .collect(),
        };
        options
            .into_iter()
            .filter(|option| query.is_empty() || option.name.to_lowercase().contains(&query))
            .collect()
    }

    /// Writes the link to `target` over the words of the open choice, as one undo step.
    pub(crate) fn apply_paper_link(&mut self, target: &str, cx: &mut Context<Self>) {
        let Some(picker) = self.paper.link.take() else {
            return;
        };
        let Some(text) = self
            .doc()
            .and_then(|d| d.paper())
            .and_then(|p| p.block(picker.block))
            .and_then(|b| b.kind.text())
            .map(str::to_string)
        else {
            return;
        };
        let (Some(before), Some(after)) =
            (text.get(..picker.range.start), text.get(picker.range.end..))
        else {
            return;
        };
        let linked = format!("{before}[{}]({target}){after}", picker.label);
        let block = picker.block;
        self.paper_step(tr!("paper.link.edit"), |paper| {
            edit::set_text(paper, block, &linked)
        });
        self.paper.selected = Some(block);
        cx.notify();
    }

    /// Turns the broken link of the open card back into its words.
    pub(crate) fn remove_broken_link(&mut self, cx: &mut Context<Self>) {
        let Some(card) = self.paper.broken.take() else {
            return;
        };
        let Some(text) = self
            .doc()
            .and_then(|d| d.paper())
            .and_then(|p| p.block(card.block))
            .and_then(|b| b.kind.text())
            .map(str::to_string)
        else {
            return;
        };
        let (Some(before), Some(after)) = (text.get(..card.full.start), text.get(card.full.end..))
        else {
            return;
        };
        let plain = format!("{before}{}{after}", card.label);
        let block = card.block;
        self.paper_step(tr!("paper.link.remove"), |paper| {
            edit::set_text(paper, block, &plain)
        });
        cx.notify();
    }

    /// Asks the choice of a new target for the broken link of the open card.
    fn retarget_broken_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.paper.broken.take() else {
            return;
        };
        self.start_link_picker(
            LinkPicker {
                tab: LinkTab::Figure,
                block: card.block,
                range: card.full,
                label: card.label,
                at: card.at,
            },
            window,
            cx,
        );
    }

    /// Follows the link of block `block` the caret is in, else its first: scrolls to its heading or figure and marks
    /// it, opens another document, or offers a fix for a link that leads nowhere. Returns whether the block has a
    /// link.
    pub(crate) fn paper_follow_link(
        &mut self,
        block: BlockId,
        caret: Option<usize>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(doc) = self.doc() else { return false };
        let Some(paper) = doc.paper() else {
            return false;
        };
        let Some(text) = paper.block(block).and_then(|b| b.kind.text()) else {
            return false;
        };
        let links = cardinal_paper::links_of(text);
        let chosen = links
            .iter()
            .find(|link| caret.is_some_and(|at| link.full.contains(&at)))
            .or(links.first());
        let Some(link) = chosen else { return false };
        let destination = cardinal_paper::destination_of(paper, doc.project_ref(), &link.target);
        let broken = BrokenCard {
            block,
            full: link.full.clone(),
            label: text.get(link.label.clone()).unwrap_or_default().to_string(),
            target: link.target.clone(),
            at: self.block_anchor(block),
        };
        match destination {
            Some(Destination::Block(target)) => self.jump_to(block, target, cx),
            Some(Destination::Document(id)) => self.open_paper(&id, cx),
            None => {
                self.paper.link = None;
                self.paper.broken = Some(broken);
            }
        }
        cx.notify();
        true
    }

    /// Scrolls to block `target` and marks it for a moment, remembering `origin` to come back to.
    fn jump_to(&mut self, origin: BlockId, target: BlockId, cx: &mut Context<Self>) {
        self.paper.back = Some(origin);
        self.paper.selected = Some(target);
        self.paper.scroll_block = Some(target);
        let since = Instant::now();
        self.paper.flash = Some((target, since));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FLASH).await;
            let Some(this) = this.upgrade() else { return };
            this.update(cx, |this, cx| {
                if this.paper.flash.is_some_and(|(_, at)| at == since) {
                    this.paper.flash = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Goes back to the paragraph a followed link was in.
    fn paper_go_back(&mut self, cx: &mut Context<Self>) {
        let Some(origin) = self.paper.back.take() else {
            return;
        };
        self.paper.selected = Some(origin);
        self.paper.scroll_block = Some(origin);
        self.paper.flash = None;
        cx.notify();
    }

    /// The choice of a link's target, the card of a broken link and the way back from a followed one.
    pub(super) fn render_link_layers(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut layers = Vec::new();
        if let Some(picker) = self.paper.link.as_ref() {
            layers.push(self.render_link_picker(picker, tokens, cx));
        }
        if let Some(card) = self.paper.broken.as_ref() {
            layers.push(self.render_broken_card(card, tokens, cx));
        }
        if self.paper.back.is_some() {
            layers.push(
                div()
                    .absolute()
                    .top(px(52.0))
                    .left(px(12.0))
                    .child(
                        ui::button(
                            tokens,
                            "paper-link-back",
                            tr!("paper.link.back"),
                            Kind::Quiet,
                        )
                        .icon(Icon::new(IconName::ArrowLeft))
                        .h(ui::height(ui::Control::Button))
                        .px(px(SPACE_10))
                        .on_click(cx.listener(|this, _, _, cx| this.paper_go_back(cx))),
                    )
                    .into_any_element(),
            );
        }
        layers
    }

    fn render_link_picker(
        &self,
        picker: &LinkPicker,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let options = self.link_options(picker.tab, cx);
        let workspace = cx.entity().downgrade();
        let labels: Vec<&str> = LinkTab::ALL.iter().map(|tab| tab.label()).collect();
        let tabs = ui::segmented(
            tokens,
            "paper-link-tabs",
            &labels,
            LinkTab::ALL
                .iter()
                .position(|tab| *tab == picker.tab)
                .unwrap_or(0),
            move |index, _, cx| {
                let Some(workspace) = workspace.upgrade() else {
                    return;
                };
                workspace.update(cx, |this, cx| {
                    if let (Some(picker), Some(tab)) =
                        (this.paper.link.as_mut(), LinkTab::ALL.get(index))
                    {
                        picker.tab = *tab;
                    }
                    cx.notify();
                });
            },
        );
        let mut panel = menu_panel(tokens, "paper-link-picker", 420.0)
            .child(div().m(px(SPACE_2)).child(tabs))
            .child(
                div().m(px(SPACE_2)).mb(px(SPACE_4)).child(
                    ui::input(&self.paper.link_search)
                        .prefix(ui::icon_sized(
                            IconName::Search,
                            tokens.text_muted,
                            ui::IconSize::Inline,
                        ))
                        .aria_label(tr!("paper.link.search")),
                ),
            );
        if options.is_empty() {
            panel = panel.child(
                div()
                    .px(px(SPACE_8))
                    .py(px(SPACE_6))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(tr!("paper.link.none")),
            );
        }
        for (index, option) in options.into_iter().enumerate() {
            let target = option.target.clone();
            let trailing = div()
                .flex_none()
                .text_size(ui::text_size(ui::TextRole::Label))
                .text_color(tokens.text_muted)
                .child(SharedString::from(option.hint))
                .into_any_element();
            let row = menu_row(
                tokens,
                ("paper-link-option", index),
                IconName::Link,
                option.name,
                index == 0,
                Some(trailing),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.apply_paper_link(&target, cx)));
            panel = panel.child(match option.tag {
                Some(tag) => div()
                    .flex()
                    .items_center()
                    .child(chip(tokens, tag))
                    .child(div().flex_1().child(row))
                    .into_any_element(),
                None => row.into_any_element(),
            });
        }
        anchored_layer("paper-link-layer", picker.at, panel, cx)
    }

    fn render_broken_card(
        &self,
        card: &BrokenCard,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let button = |id: &'static str, icon: IconName, label: &'static str| {
            Button::new(id)
                .outline()
                .small()
                .h(ui::height(ui::Control::Button))
                .px(px(SPACE_8))
                .text_size(ui::text_size(ui::TextRole::Control))
                .icon(Icon::new(icon))
                .label(label)
        };
        let panel =
            menu_panel(tokens, "paper-link-broken", 300.0)
                .p(px(SPACE_12))
                .gap(px(SPACE_4))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_6))
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(ui::icon_sized(
                            IconName::TriangleAlert,
                            tokens.danger,
                            ui::IconSize::Inline,
                        ))
                        .child(tr!("paper.link.broken_title")),
                )
                .child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(tokens.text_muted)
                        .child(SharedString::from(card.target.clone())),
                )
                .child(
                    div()
                        .mt(px(SPACE_6))
                        .flex()
                        .gap(px(SPACE_6))
                        .child(
                            button(
                                "paper-link-retarget",
                                IconName::Link,
                                tr!("paper.link.retarget"),
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| this.retarget_broken_link(window, cx),
                            )),
                        )
                        .child(
                            button(
                                "paper-link-unlink",
                                IconName::Unlink,
                                tr!("paper.link.remove"),
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.remove_broken_link(cx))),
                        ),
                );
        anchored_layer("paper-broken-layer", card.at, panel, cx)
    }

    /// The window position under block `block`, where its popovers open.
    pub(super) fn block_anchor(&self, block: BlockId) -> Point<Pixels> {
        let rect = self.current_layout().and_then(|l| l.block_rect(block));
        let page = rect.and_then(|rect| self.paper.page_bounds.borrow().get(rect.page).copied());
        match (rect, page) {
            (Some(rect), Some(page)) => {
                let scale = self.paper_scale();
                point(
                    page.origin.x + px(rect.x * scale),
                    page.origin.y + px(rect.y * scale + 28.0),
                )
            }
            _ => point(px(200.0), px(120.0)),
        }
    }
}

/// `panel` over everything at `at`, closed by a click outside it.
fn anchored_layer(
    id: &'static str,
    at: Point<Pixels>,
    panel: impl IntoElement,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    deferred(
        anchored()
            .position(at)
            .anchor(Anchor::TopLeft)
            .snap_to_window_with_margin(px(8.0))
            .child(
                div()
                    .id(id)
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_paper_link(cx)))
                    .child(panel),
            ),
    )
    .with_priority(gpui_base::POPUP_PRIORITY)
    .into_any_element()
}
