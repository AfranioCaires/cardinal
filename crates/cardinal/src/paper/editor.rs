//! Writing a block: the text box over it, Enter and Backspace across blocks, Markdown markers and the "/" menu.

use crate::theme::tokens::{SPACE_2, SPACE_4, SPACE_6, SPACE_8};
use crate::ui;
use cardinal_core::model::{DiagramKind, RichText};
use cardinal_core::paper::{edit, BlockId, BlockKind, Paper};
use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, MouseButton, Pixels, Point, SharedString,
    Styled, Window,
};
use gpui_component::input::{Backspace, Enter, Escape, MoveDown, MoveUp, Textarea};
use gpui_kit_assets::IconName;

use super::layout::BlockRect;
use crate::theme::{Tokens, DISPLAY_FONT, MONO_FONT, UI_FONT};
use crate::workspace::Workspace;

/// The block being written and the paper as it was when writing started, which its undo step returns to.
pub(crate) struct Editing {
    pub doc: u64,
    pub paper: ModelId,
    pub block: BlockId,
    pub before: Paper,
}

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
    Code,
    Divider,
    PageBreak,
    Toc,
    Table,
    Image,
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
            SlashItem::Code,
            SlashItem::Table,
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
            SlashItem::Code => tr!("paper.insert.code").into(),
            SlashItem::Divider => tr!("paper.insert.divider").into(),
            SlashItem::PageBreak => tr!("paper.insert.page_break").into(),
            SlashItem::Toc => tr!("paper.insert.toc").into(),
            SlashItem::Table => tr!("paper.insert.table").into(),
            SlashItem::Image => tr!("paper.insert.image").into(),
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
            SlashItem::Code => IconName::Code,
            SlashItem::Divider => IconName::SeparatorHorizontal,
            SlashItem::PageBreak => IconName::FilePlus,
            SlashItem::Toc => IconName::TableOfContents,
            SlashItem::Table => IconName::Table,
            SlashItem::Image => IconName::Image,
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
            SlashItem::Image | SlashItem::ProjectDiagram | SlashItem::Live(_) => return None,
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
    /// Starts writing block `block` with the caret at byte `caret`, or at its end. A block without text is only
    /// selected.
    pub(crate) fn paper_edit_block(
        &mut self,
        block: BlockId,
        caret: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.paper_commit(cx);
        self.paper.selected = Some(block);
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.paper() else { return };
        let Some(text) = paper.block(block).and_then(|b| b.kind.text()) else {
            self.paper.focus.focus(window, cx);
            cx.notify();
            return;
        };
        let text = text.to_string();
        let caret = caret.unwrap_or(text.len()).min(text.len());
        self.paper.editing = Some(Editing {
            doc: doc.id,
            paper: paper.id.clone(),
            block,
            before: paper.clone(),
        });
        self.paper.input.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            state.set_selected_range(caret..caret, cx);
        });
        // Deferred: the click that opened the box would take the focus back.
        cx.defer_in(window, |this, window, cx| {
            this.paper
                .input
                .update(cx, |state, cx| state.focus(window, cx));
        });
        cx.notify();
    }

    /// Closes the text box and makes what was written since it opened one undo step.
    pub(crate) fn paper_commit(&mut self, cx: &mut Context<Self>) {
        self.paper.slash = None;
        let Some(editing) = self.paper.editing.take() else {
            return;
        };
        let range = self.paper.input.read(cx).selected_range();
        self.paper.last_selection = Some((editing.block, range));
        if let Some(doc) = self.docs.iter_mut().find(|d| d.id == editing.doc) {
            if doc.active_paper.as_ref() == Some(&editing.paper) {
                doc.record_paper(tr!("paper.edit.text"), editing.before);
            }
        }
        cx.notify();
    }

    /// Applies one change to the open paper as one undo step that also holds the text written in the open box.
    pub(crate) fn paper_step<R>(
        &mut self,
        label: &str,
        change: impl FnOnce(&mut Paper) -> R,
    ) -> Option<R> {
        self.paper.slash = None;
        let before = self.paper.editing.take().map(|e| e.before);
        let doc = self.doc_mut()?;
        match before {
            Some(before) => {
                let result = doc.paper_live(change)?;
                doc.record_paper(label, before);
                Some(result)
            }
            None => doc.edit_paper(label, change),
        }
    }

    /// Copies the text box into its block as it changes, turns Markdown markers into headings and lists, and opens
    /// the "/" menu on a paragraph that starts with a slash.
    pub(crate) fn paper_text_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = &self.paper.editing else {
            return;
        };
        let (doc_id, block) = (editing.doc, editing.block);
        let value = self.paper.input.read(cx).value().to_string();
        let Some(doc) = self.docs.iter_mut().find(|d| d.id == doc_id) else {
            return;
        };
        let Some(kind) = doc
            .paper()
            .and_then(|p| p.block(block))
            .map(|b| b.kind.clone())
        else {
            return;
        };
        if kind.text() == Some(value.as_str()) {
            return;
        }
        let paragraph = matches!(kind, BlockKind::Paragraph { .. });
        let formatted = doc
            .paper_live(|paper| {
                edit::set_text(paper, block, &value);
                paragraph && value.len() <= 7 && edit::autoformat(paper, block)
            })
            .unwrap_or(false);
        if formatted {
            let rest = doc
                .paper()
                .and_then(|p| p.block(block))
                .and_then(|b| b.kind.text())
                .unwrap_or_default()
                .to_string();
            self.paper
                .input
                .update(cx, |state, cx| state.set_value(rest, window, cx));
        }
        let query = value
            .strip_prefix('/')
            .filter(|q| paragraph && !formatted && !q.contains(char::is_whitespace));
        self.paper.slash = query.map(|query| Slash {
            index: match &self.paper.slash {
                Some(open) if open.query == query => open.index,
                _ => 0,
            },
            query: query.to_string(),
        });
        self.paper.settle_rev = Some(doc.rev);
        cx.notify();
    }

    /// What the "/" menu shows now.
    pub(crate) fn slash_items(&self) -> Vec<SlashItem> {
        let Some(slash) = &self.paper.slash else {
            return Vec::new();
        };
        filtered(SlashItem::all(), &slash.query)
    }

    /// Enter: picks the highlighted "/" item, or splits the block at the caret. A code block takes the line break;
    /// an empty list item becomes a paragraph. Returns whether Enter was used.
    pub(crate) fn paper_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(slash) = &self.paper.slash {
            let index = slash.index;
            if let Some(item) = self.slash_items().get(index).cloned() {
                self.paper_insert(item, window, cx);
            }
            return true;
        }
        let Some(block) = self.paper.editing.as_ref().map(|e| e.block) else {
            return false;
        };
        let Some(kind) = self.selected_block().map(|b| b.kind.clone()) else {
            return false;
        };
        let caret = self.paper.input.read(cx).cursor();
        match kind {
            BlockKind::Code { .. } => false,
            BlockKind::ListItem { text, .. } if text.text.is_empty() => {
                self.paper_step(tr!("paper.edit.style"), |paper| {
                    edit::set_kind(paper, block, BlockKind::paragraph(""))
                });
                self.paper_edit_block(block, Some(0), window, cx);
                true
            }
            _ => {
                let next = self
                    .paper_step(tr!("paper.edit.split"), |paper| {
                        edit::split(paper, block, caret)
                    })
                    .flatten();
                if let Some(next) = next {
                    self.paper_edit_block(next, Some(0), window, cx);
                }
                true
            }
        }
    }

    /// Backspace at the start of a block: a heading, list item or quote turns into a paragraph first, and a
    /// paragraph joins the block before it. Returns whether Backspace was used.
    pub(crate) fn paper_backspace(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(block) = self.paper.editing.as_ref().map(|e| e.block) else {
            return false;
        };
        if self.paper.input.read(cx).selected_range() != (0..0) {
            return false;
        }
        let Some(kind) = self.selected_block().map(|b| b.kind.clone()) else {
            return false;
        };
        if matches!(
            kind,
            BlockKind::Heading { .. } | BlockKind::ListItem { .. } | BlockKind::Quote { .. }
        ) {
            self.paper_step(tr!("paper.edit.style"), |paper| {
                edit::set_kind(paper, block, BlockKind::paragraph(""))
            });
            self.paper_edit_block(block, Some(0), window, cx);
            return true;
        }
        let joined = self
            .paper_step(tr!("paper.edit.merge"), |paper| {
                edit::merge_with_previous(paper, block)
            })
            .flatten();
        match joined {
            Some((previous, caret)) => self.paper_edit_block(previous, Some(caret), window, cx),
            // Nothing to join: keep writing the same block.
            None => self.paper_edit_block(block, Some(0), window, cx),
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
            (None, _) => self.paper_pick_image(cx),
        }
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
        let writing = self.paper.editing.as_ref().map(|e| e.block);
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
                        tr!("workspace.picture_unreadable"),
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

    /// A click on page `page` at window position `at`: starts writing the block there, or selects it. Among
    /// thumbnails it brings the page back at 100%.
    pub(crate) fn paper_click(
        &mut self,
        page: usize,
        at: Point<Pixels>,
        follow: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.paper.insert = None;
        if self.paper_grid() {
            self.paper.zoom = 1.0;
            self.paper.scroll_to = Some(page);
            cx.notify();
            return;
        }
        let Some(bounds) = self.paper.page_bounds.borrow().get(page).copied() else {
            return;
        };
        let y = f32::from(at.y - bounds.origin.y) / self.paper_scale();
        let Some(block) = self.current_layout().and_then(|l| l.block_at(page, y)) else {
            return;
        };
        if self
            .paper
            .editing
            .as_ref()
            .is_some_and(|e| e.block == block)
        {
            return;
        }
        if follow && self.paper_follow_link(block, None, cx) {
            return;
        }
        self.paper_edit_block(block, None, window, cx);
    }

    /// Moves the highlight of the "/" menu by `step` rows, wrapping around.
    fn slash_move(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.slash_items().len();
        if let Some(slash) = self.paper.slash.as_mut().filter(|_| count > 0) {
            slash.index = (slash.index as isize + step).rem_euclid(count as isize) as usize;
            cx.notify();
        }
    }

    /// The text box over block `rect`, in the block's own type, with the "/" menu under it when open.
    pub(crate) fn render_block_editor(
        &self,
        rect: &BlockRect,
        zoom: f32,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let block = self.selected_block()?;
        let aesthetic = self.doc()?.paper().and_then(super::aesthetic_of)?;
        let scale = &aesthetic.scale;
        let (size, font, weight) = match &block.kind {
            BlockKind::Heading { level: 1, .. } => (scale.h1, DISPLAY_FONT, FontWeight::SEMIBOLD),
            BlockKind::Heading { level: 2, .. } => (scale.h2, DISPLAY_FONT, FontWeight::SEMIBOLD),
            BlockKind::Heading { .. } => (scale.h3, DISPLAY_FONT, FontWeight::SEMIBOLD),
            BlockKind::Code { .. } => (scale.small + 1.0, MONO_FONT, FontWeight::NORMAL),
            BlockKind::Quote { .. } => (scale.h3, UI_FONT, FontWeight::NORMAL),
            _ => (scale.body, UI_FONT, FontWeight::NORMAL),
        };
        let left = rect.x * zoom - 4.0;
        let top = rect.y * zoom - 3.0;
        let width = rect.w * zoom + 8.0;
        let editor = crate::workspace::actions::shield_canvas_keys(div())
            .id("paper-block-editor")
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .min_h(px(rect.h.min(size * 2.0) * zoom + 6.0))
            .px(px(SPACE_4))
            .py(px(SPACE_2))
            .bg(gpui::white())
            .text_color(gpui::rgb(0x0a0a0a))
            .text_size(px(size * zoom))
            .font_family(font)
            .font_weight(weight)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .capture_action(cx.listener(|this, action: &Enter, window, cx| {
                if !action.shift && this.paper_enter(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Backspace, window, cx| {
                let at_start = this.paper.input.read(cx).cursor() == 0;
                if at_start && this.paper_backspace(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                if this.paper.slash.is_some() {
                    this.slash_move(-1, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                if this.paper.slash.is_some() {
                    this.slash_move(1, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.paper.slash.take().is_some() {
                    cx.notify();
                } else {
                    this.paper.focus.focus(window, cx);
                    this.paper_commit(cx);
                }
                cx.stop_propagation();
            }))
            .child(
                Textarea::new(&self.paper.input)
                    .appearance(false)
                    .aria_label(tr!("paper.block_editor")),
            );
        let menu = self.render_slash_menu(left, top + size * 1.6 * zoom + 10.0, tokens, cx);
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(editor)
                .children(menu)
                .into_any_element(),
        )
    }

    /// The "/" menu at (`left`, `top`) on the page: the Insert items whose name holds what was typed, the
    /// highlighted one taken by Enter.
    fn render_slash_menu(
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
                        .px(px(SPACE_8))
                        .pt(px(SPACE_6))
                        .pb(px(SPACE_2))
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
                    on.then(|| super::insert::key_cap(tokens, "Enter").into_any_element()),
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
