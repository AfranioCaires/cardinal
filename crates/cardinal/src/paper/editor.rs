//! Placing the caret in a block, one-step changes of the paper, and the "/" menu and the Insert menu's items.

use crate::theme::tokens::{inset, space};
use crate::ui;
use cardinal_core::model::{DiagramKind, RichText};
use cardinal_core::paper::selection::{Position, Selection, Target};
use cardinal_core::paper::typing;
use cardinal_core::paper::undo::EditKind;
use cardinal_core::paper::{edit, BlockId, BlockKind, Paper};
use cardinal_core::project::ModelId;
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

/// Something the "/" menu and the Insert menu put in the paper.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SlashItem {
    Heading(u8),
    Bullets,
    Numbers,
    Quote,
    /// A callout, a note until the style menu gives it another tone.
    Callout,
    Code,
    Divider,
    PageBreak,
    Toc,
    Table,
    Image,
    /// A footnote on the selected text or at the caret, not a block of its own.
    Footnote,
    /// Opens the list of the project's diagrams.
    ProjectDiagram,
    /// A diagram of the project.
    Diagram(ModelId),
    /// A block that reads a model of the project and follows it.
    Live(LiveBlock),
}

/// The blocks that read the project's models.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LiveBlock {
    Dictionary,
    Ddl,
    Check,
    Entities,
    Decisions,
}

impl LiveBlock {
    /// The kinds of model the block reads; none for a block that reads the document itself.
    pub fn reads(self) -> &'static [DiagramKind] {
        match self {
            LiveBlock::Dictionary | LiveBlock::Ddl => &[DiagramKind::Logical],
            LiveBlock::Check | LiveBlock::Entities => {
                &[DiagramKind::Conceptual, DiagramKind::Logical]
            }
            LiveBlock::Decisions => &[],
        }
    }

    /// The block reading `model`.
    pub fn block(self, model: ModelId) -> BlockKind {
        match self {
            LiveBlock::Dictionary => BlockKind::Dictionary { model },
            LiveBlock::Ddl => BlockKind::Ddl {
                model,
                dialect: String::new(),
            },
            LiveBlock::Check => BlockKind::Check { model },
            LiveBlock::Entities => BlockKind::Entities { model },
            LiveBlock::Decisions => BlockKind::Adr,
        }
    }
}

impl SlashItem {
    /// What the Insert menu offers, in groups: text, page, and what comes from the project and files.
    pub const GROUPS: [&'static [SlashItem]; 3] = [
        &[
            SlashItem::ProjectDiagram,
            SlashItem::Live(LiveBlock::Dictionary),
            SlashItem::Live(LiveBlock::Ddl),
            SlashItem::Live(LiveBlock::Check),
            SlashItem::Live(LiveBlock::Entities),
            SlashItem::Live(LiveBlock::Decisions),
        ],
        &[
            SlashItem::Heading(1),
            SlashItem::Bullets,
            SlashItem::Quote,
            SlashItem::Callout,
            SlashItem::Code,
            SlashItem::Table,
            SlashItem::Footnote,
        ],
        &[
            SlashItem::Divider,
            SlashItem::PageBreak,
            SlashItem::Toc,
            SlashItem::Image,
        ],
    ];

    /// The index in [`SlashItem::GROUPS`] of the group holding the item.
    pub fn group(&self) -> usize {
        Self::GROUPS
            .iter()
            .position(|group| group.contains(self))
            .unwrap_or(0)
    }

    /// Every item of the Insert menu, in its order.
    pub fn all() -> Vec<SlashItem> {
        Self::GROUPS
            .iter()
            .flat_map(|g| g.iter().cloned())
            .collect()
    }

    /// The name of the item in the Insert and "/" menus.
    pub fn label(&self) -> String {
        match self {
            SlashItem::Heading(_) => tr!("paper.insert.heading").into(),
            SlashItem::Bullets => tr!("paper.insert.list").into(),
            SlashItem::Numbers => tr!("paper.style.numbers").into(),
            SlashItem::Quote => tr!("paper.insert.quote").into(),
            SlashItem::Callout => tr!("paper.insert.callout").into(),
            SlashItem::Code => tr!("paper.insert.code").into(),
            SlashItem::Divider => tr!("paper.insert.divider").into(),
            SlashItem::PageBreak => tr!("paper.insert.page_break").into(),
            SlashItem::Toc => tr!("paper.insert.toc").into(),
            SlashItem::Table => tr!("paper.insert.table").into(),
            SlashItem::Image => tr!("paper.insert.image").into(),
            SlashItem::Footnote => tr!("paper.insert.footnote").into(),
            SlashItem::ProjectDiagram | SlashItem::Diagram(_) => tr!("paper.insert.diagram").into(),
            SlashItem::Live(LiveBlock::Dictionary) => tr!("paper.insert.dictionary").into(),
            SlashItem::Live(LiveBlock::Ddl) => tr!("paper.insert.ddl").into(),
            SlashItem::Live(LiveBlock::Check) => tr!("paper.insert.check").into(),
            SlashItem::Live(LiveBlock::Entities) => tr!("paper.insert.entities").into(),
            SlashItem::Live(LiveBlock::Decisions) => tr!("paper.insert.decisions").into(),
        }
    }

    pub fn icon(&self) -> IconName {
        match self {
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

    /// The block the item makes; an image has none until its file is chosen, and the project's diagrams none until
    /// one is picked.
    pub fn kind(&self) -> Option<BlockKind> {
        let empty = RichText::new("");
        Some(match self {
            SlashItem::Heading(level) => BlockKind::Heading {
                level: *level,
                text: empty,
            },
            SlashItem::Bullets | SlashItem::Numbers => BlockKind::ListItem {
                ordered: *self == SlashItem::Numbers,
                level: 0,
                text: empty,
            },
            SlashItem::Quote => BlockKind::Quote { text: empty },
            SlashItem::Callout => BlockKind::Callout {
                tone: Default::default(),
                text: empty,
            },
            SlashItem::Code => BlockKind::Code {
                lang: String::new(),
                text: String::new(),
            },
            SlashItem::Divider => BlockKind::Divider,
            SlashItem::PageBreak => BlockKind::PageBreak,
            SlashItem::Toc => BlockKind::Toc,
            SlashItem::Table => BlockKind::Table {
                rows: vec![vec![RichText::new(""); 3]; 3],
            },
            SlashItem::Image
            | SlashItem::ProjectDiagram
            | SlashItem::Live(_)
            | SlashItem::Footnote => return None,
            SlashItem::Diagram(model) => BlockKind::Diagram {
                model: model.clone(),
                width: 1.0,
                crop: Default::default(),
            },
        })
    }
}

/// The items of the "/" menu whose name holds `query`, ignoring case.
pub(crate) fn filtered(items: Vec<SlashItem>, query: &str) -> Vec<SlashItem> {
    let query = query.to_lowercase();
    items
        .into_iter()
        .filter(|item| item.label().to_lowercase().contains(&query))
        .collect()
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
        let Some(kind) = self
            .doc()
            .and_then(|d| d.paper())
            .and_then(|p| p.block(block))
            .map(|b| b.kind.clone())
        else {
            return;
        };
        let target = match &kind {
            BlockKind::Table { .. } => Some(Target::Cell {
                block,
                row: 0,
                column: 0,
            }),
            kind if kind.text().is_some() => Some(Target::Block(block)),
            _ => None,
        };
        let Some(target) = target else {
            self.paper_select(None, cx);
            self.paper.selected = Some(block);
            return;
        };
        let length = kind.text().map_or(0, str::len);
        let offset = caret.unwrap_or(length).min(length);
        self.paper_select(Some(Selection::caret(Position::new(target, offset))), cx);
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
        let at_end = || {
            let paper = self.doc()?.paper()?;
            let block = self
                .paper
                .selected
                .and_then(|id| paper.block(id))
                .filter(|b| b.kind.rich().is_some())
                .or_else(|| paper.blocks.iter().rev().find(|b| b.kind.rich().is_some()))?;
            let end = block.kind.text().map_or(0, str::len);
            Some(Selection::caret(Position::new(
                Target::Block(block.id),
                end,
            )))
        };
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
            |paper, at| {
                if !from_slash {
                    return typing::insert_footnote(paper, at);
                }
                // The "/" and what was typed after it named the item; they are not part of the text.
                let block = at.focus.target.block();
                edit::set_text(paper, block, "");
                typing::insert_footnote(
                    paper,
                    &Selection::caret(Position::new(Target::Block(block), 0)),
                )
            },
        );
    }

    /// The model a new `live` block reads: the active one when it is of a kind the block reads, else the first
    /// that is, else none.
    fn model_for(&self, live: LiveBlock) -> ModelId {
        let Some(doc) = self.doc() else {
            return ModelId::default();
        };
        let models = doc.models();
        let fits = |kind: &DiagramKind| live.reads().contains(kind);
        models
            .iter()
            .find(|(id, kind, _)| *id == doc.active_model && fits(kind))
            .or_else(|| models.iter().find(|(_, kind, _)| fits(kind)))
            .map(|(id, _, _)| id.clone())
            .unwrap_or_default()
    }

    /// Puts block `kind` in the paper; see [`Workspace::paper_insert`].
    pub(crate) fn paper_put(
        &mut self,
        kind: BlockKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let writing = self.paper_writing();
        let over = writing.filter(|_| {
            self.selected_block()
                .and_then(|b| b.kind.text())
                .is_some_and(|text| text.is_empty() || text.starts_with('/'))
        });
        let after = self.paper.selected.or_else(|| {
            self.doc()
                .and_then(|d| d.paper())
                .and_then(|p| p.blocks.last())
                .map(|b| b.id)
        });
        let text = kind.is_text();
        let next = self.paper_step(tr!("paper.edit.insert"), |paper| {
            let target = match over {
                Some(block) => {
                    edit::set_text(paper, block, "");
                    edit::set_kind(paper, block, kind);
                    block
                }
                None => edit::insert_block(paper, after, kind),
            };
            if text {
                target
            } else {
                edit::insert_block(paper, Some(target), BlockKind::paragraph(""))
            }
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
                    item.icon(),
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
