//! Placing the caret in a block, one-step changes of the paper, and the "/" menu and the Insert menu's items.

use crate::theme::tokens::{inset, space};
use crate::ui;
use cardinal_core::model::DiagramKind;
use cardinal_core::paper::undo::EditKind;
use cardinal_core::paper::{edit, BlockId, BlockKind, Paper};
use cardinal_core::project::ModelId;
use cardinal_editor::writing::{self, filtered, LiveBlock, SlashItem};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString, Styled, Window};
use gpui_kit_assets::IconName;

use crate::theme::{Tokens, UI_FONT};
use crate::workspace::Workspace;

/// The open "/" menu: what was typed after the slash and the highlighted row.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Slash {
    pub query: String,
    pub index: usize,
}

/// The icon of `item` in the Insert and "/" menus.
pub(crate) fn slash_icon(item: &SlashItem) -> IconName {
    match item {
        SlashItem::Heading(_) => IconName::Heading,
        SlashItem::Bullets => IconName::List,
        SlashItem::Numbers => IconName::ListOrdered,
        SlashItem::Quote => IconName::Quote,
        SlashItem::Callout => IconName::Info,
        SlashItem::Code => IconName::Code,
        SlashItem::Divider => IconName::SeparatorHorizontal,
        SlashItem::PageBreak => IconName::FilePlus,
        SlashItem::Toc => IconName::TableOfContents,
        SlashItem::Table => IconName::Table,
        SlashItem::Image => IconName::Image,
        SlashItem::Footnote => IconName::Asterisk,
        SlashItem::ProjectDiagram | SlashItem::Diagram(_) => IconName::Network,
        SlashItem::Live(LiveBlock::Dictionary) => IconName::BookOpen,
        SlashItem::Live(LiveBlock::Ddl) => IconName::FileCode,
        SlashItem::Live(LiveBlock::Check) => IconName::ShieldCheck,
        SlashItem::Live(LiveBlock::Entities) => IconName::LayoutGrid,
        SlashItem::Live(LiveBlock::Decisions) => IconName::Files,
    }
}

impl Workspace {
    /// Puts the caret in block `block` at byte `caret`, or at its end; in a table, in its first cell. A block
    /// without text is only selected.
    pub(crate) fn paper_edit_block(
        &mut self,
        block: BlockId,
        caret: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.paper_commit(cx);
        self.paper.focus.focus(window, cx);
        let caret = self
            .doc()
            .and_then(|d| d.paper())
            .and_then(|paper| writing::caret_in(paper, block, caret));
        let Some(caret) = caret else {
            self.paper_select(None, cx);
            self.paper.selected = Some(block);
            return;
        };
        self.paper_select(Some(caret), cx);
    }

    /// Ends the run of typing that the next keystroke would join, and closes the "/" menu.
    pub(crate) fn paper_commit(&mut self, cx: &mut Context<Self>) {
        self.paper.slash = None;
        if let Some(doc) = self.doc_mut() {
            doc.seal_paper();
        }
        cx.notify();
    }

    /// Applies one change to the open paper as one undo step.
    pub(crate) fn paper_step<R>(
        &mut self,
        label: &str,
        change: impl FnOnce(&mut Paper) -> R,
    ) -> Option<R> {
        self.paper.slash = None;
        let doc = self.doc_mut()?;
        doc.seal_paper();
        doc.edit_paper(label, change)
    }

    /// What the "/" menu shows now.
    pub(crate) fn slash_items(&self) -> Vec<SlashItem> {
        let Some(slash) = &self.paper.slash else {
            return Vec::new();
        };
        filtered(SlashItem::all(), &slash.query)
    }

    /// Enter while the "/" menu is open: picks its highlighted item. Returns whether Enter was used.
    pub(crate) fn paper_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(slash) = &self.paper.slash else {
            return false;
        };
        let index = slash.index;
        if let Some(item) = self.slash_items().get(index).cloned() {
            self.paper_insert(item, window, cx);
        }
        true
    }

    /// Puts `item` in the paper: over the empty or "/" block being written, else after the selected block, else at
    /// the end. A text item turns the block into its kind and goes on writing it; any other item is followed by an
    /// empty paragraph to write in. An image asks for its file first.
    pub(crate) fn paper_insert(
        &mut self,
        item: SlashItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (item.kind(), &item) {
            (Some(kind), _) => self.paper_put(kind, window, cx),
            (None, SlashItem::ProjectDiagram) => self.open_diagram_picker(cx),
            (None, SlashItem::Live(live)) => {
                let kind = live.block(self.model_for(*live));
                self.paper_put(kind, window, cx)
            }
            (None, SlashItem::Footnote) => self.paper_footnote(window, cx),
            (None, _) => self.paper_pick_image(cx),
        }
    }

    /// Makes the selected text a footnote, or starts an empty one at the caret with the caret in it. With no caret,
    /// the note goes at the end of the selected text block, else of the last one, else of a new paragraph.
    fn paper_footnote(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let from_slash = self.paper.slash.is_some();
        let at_end = || writing::footnote_place(self.doc()?.paper()?, self.paper.selected);
        let Some(selection) = self.paper_caret().or_else(at_end) else {
            self.paper_put(BlockKind::paragraph(""), window, cx);
            if self.paper_caret().is_some() {
                self.paper_footnote(window, cx);
            }
            return;
        };
        self.paper.focus.focus(window, cx);
        if let Some(doc) = self.doc_mut() {
            doc.paper_selection = Some(selection);
            doc.seal_paper();
        }
        self.paper_edit_text(
            tr!("paper.edit.insert"),
            EditKind::Other,
            cx,
            |paper, at| writing::footnote(paper, at, from_slash),
        );
    }

    /// The model a new `live` block reads: the active one when it is of a kind the block reads, else the first
    /// that is, else none.
    fn model_for(&self, live: LiveBlock) -> ModelId {
        let Some(doc) = self.doc() else {
            return ModelId::default();
        };
        let models: Vec<(ModelId, DiagramKind)> = doc
            .models()
            .into_iter()
            .map(|(id, kind, _)| (id, kind))
            .collect();
        live.model_among(&models, &doc.active_model)
    }

    /// Puts block `kind` in the paper; see [`Workspace::paper_insert`].
    pub(crate) fn paper_put(
        &mut self,
        kind: BlockKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self.paper_writing();
        let selected = self.paper.selected;
        let next = self.paper_step(tr!("paper.edit.insert"), |paper| {
            writing::put(paper, kind, current, selected)
        });
        match next {
            Some(next) => self.paper_edit_block(next, Some(0), window, cx),
            None => cx.notify(),
        }
    }

    /// Asks for an image file and puts it in the paper as an image block.
    fn paper_pick_image(&mut self, cx: &mut Context<Self>) {
        let dialog = rfd::AsyncFileDialog::new()
            .set_title(tr!("workspace.picture_title"))
            .add_filter(
                tr!("workspace.filter_picture"),
                &crate::workspace::editing::picture_extensions(),
            );
        cx.spawn(async move |this, cx| {
            let Some(file) = dialog.pick_file().await else {
                return;
            };
            let (name, bytes) = (file.file_name(), file.read().await);
            let Some(this) = this.upgrade() else { return };
            this.update(cx, |this, cx| {
                let mime = cardinal_core::model::picture::sniff(&bytes)
                    .or_else(|| cardinal_core::model::picture::mime_of_path(&name));
                let Some(mime) = mime else {
                    this.say(
                        crate::workspace::said!(tr!("workspace.picture_unreadable")),
                        crate::workspace::Tone::Error,
                    );
                    cx.notify();
                    return;
                };
                let picture = cardinal_core::Picture::from_bytes(mime, &bytes);
                let kind = BlockKind::Image {
                    picture,
                    caption: String::new(),
                };
                this.paper_put_later(kind, cx);
            });
        })
        .detach();
    }

    /// [`Workspace::paper_put`] for an answer that arrives without a window: the new block is only selected.
    fn paper_put_later(&mut self, kind: BlockKind, cx: &mut Context<Self>) {
        let after = self.paper.selected;
        let made = self.paper_step(tr!("paper.edit.insert"), |paper| {
            edit::insert_block(paper, after, kind)
        });
        self.paper.selected = made.or(self.paper.selected);
        cx.notify();
    }

    /// Moves the highlight of the "/" menu by `step` rows, wrapping around.
    pub(crate) fn slash_move(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.slash_items().len();
        if let Some(slash) = self.paper.slash.as_mut().filter(|_| count > 0) {
            slash.index = (slash.index as isize + step).rem_euclid(count as isize) as usize;
            cx.notify();
        }
    }

    /// The "/" menu at (`left`, `top`) on the page: the Insert items whose name holds what was typed, the
    /// highlighted one taken by Enter.
    pub(crate) fn render_slash_menu(
        &self,
        left: f32,
        top: f32,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let index = self.paper.slash.as_ref()?.index;
        let items = self.slash_items();
        if items.is_empty() {
            return None;
        }
        let titles = [
            tr!("paper.insert.group_project"),
            tr!("paper.insert.group_text"),
            tr!("paper.insert.group_page"),
        ];
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut previous = None;
        for (i, item) in items.into_iter().enumerate() {
            let on = i == index;
            let group = item.group();
            if previous != Some(group) {
                previous = Some(group);
                rows.push(
                    div()
                        .px(px(inset::CONTROL))
                        .pt(px(space::RELATED))
                        .pb(px(space::LABEL))
                        .text_size(ui::text_size(ui::TextRole::Chip))
                        .text_color(tokens.text_muted)
                        .child(titles.get(group).copied().unwrap_or_default())
                        .into_any_element(),
                );
            }
            rows.push(
                super::insert::menu_row(
                    tokens,
                    SharedString::from(format!("slash-{i}")),
                    slash_icon(&item),
                    item.label(),
                    on,
                    on.then(|| ui::keycap(tokens, "Enter").into_any_element()),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.paper_insert(item.clone(), window, cx)
                }))
                .into_any_element(),
            );
        }
        Some(
            super::insert::menu_panel(tokens, "paper-slash", 240.0)
                .absolute()
                .left(px(left))
                .top(px(top))
                .font_family(UI_FONT)
                .font_weight(FontWeight::NORMAL)
                .children(rows)
                .into_any_element(),
        )
    }
}
