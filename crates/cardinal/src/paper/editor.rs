//! Writing a block: the text box over it, Enter and Backspace across blocks, Markdown markers and the "/" menu.

use cardinal_core::model::RichText;
use cardinal_core::paper::{edit, BlockId, BlockKind, Paper};
use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, MouseButton, Pixels, Point, SharedString,
    Styled, Window,
};
use gpui_component::input::{Backspace, Enter, Escape, MoveDown, MoveUp, Textarea};
use gpui_component::list::ListItem;
use gpui_kit_assets::IconName;

use super::layout::BlockRect;
use super::ZOOM;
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
    /// A diagram of the project; an empty id makes a block that links to nothing yet.
    Diagram(ModelId, String),
}

impl SlashItem {
    /// Every item, with one diagram entry per model of the project (`models` as id and name).
    pub fn all(models: &[(ModelId, String)]) -> Vec<SlashItem> {
        let mut items = vec![
            SlashItem::Heading(1),
            SlashItem::Heading(2),
            SlashItem::Heading(3),
            SlashItem::Bullets,
            SlashItem::Numbers,
            SlashItem::Quote,
            SlashItem::Code,
            SlashItem::Image,
            SlashItem::Table,
        ];
        if models.is_empty() {
            items.push(SlashItem::Diagram(ModelId::default(), String::new()));
        }
        items.extend(
            models
                .iter()
                .map(|(id, name)| SlashItem::Diagram(id.clone(), name.clone())),
        );
        items.extend([SlashItem::Divider, SlashItem::PageBreak, SlashItem::Toc]);
        items
    }

    pub fn label(&self) -> String {
        match self {
            SlashItem::Heading(1) => tr!("paper.style.heading1").into(),
            SlashItem::Heading(2) => tr!("paper.style.heading2").into(),
            SlashItem::Heading(_) => tr!("paper.style.heading3").into(),
            SlashItem::Bullets => tr!("paper.style.bullets").into(),
            SlashItem::Numbers => tr!("paper.style.numbers").into(),
            SlashItem::Quote => tr!("paper.style.quote").into(),
            SlashItem::Code => tr!("paper.style.code").into(),
            SlashItem::Divider => tr!("paper.insert.divider").into(),
            SlashItem::PageBreak => tr!("paper.insert.page_break").into(),
            SlashItem::Toc => tr!("paper.insert.toc").into(),
            SlashItem::Table => tr!("paper.insert.table").into(),
            SlashItem::Image => tr!("paper.insert.image").into(),
            SlashItem::Diagram(id, _) if id.0.is_empty() => tr!("paper.insert.diagram").into(),
            SlashItem::Diagram(_, name) => tr!("paper.insert.diagram_of", name = name),
        }
    }

    pub fn icon(&self) -> IconName {
        match self {
            SlashItem::Heading(1) => IconName::Heading1,
            SlashItem::Heading(2) => IconName::Heading2,
            SlashItem::Heading(_) => IconName::Heading3,
            SlashItem::Bullets => IconName::List,
            SlashItem::Numbers => IconName::ListOrdered,
            SlashItem::Quote => IconName::TextQuote,
            SlashItem::Code => IconName::SquareCode,
            SlashItem::Divider => IconName::SeparatorHorizontal,
            SlashItem::PageBreak => IconName::SquareSplitVertical,
            SlashItem::Toc => IconName::TableOfContents,
            SlashItem::Table => IconName::Table,
            SlashItem::Image => IconName::Image,
            SlashItem::Diagram(..) => IconName::Network,
        }
    }

    /// The block the item makes; an image has none until its file is chosen.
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
            SlashItem::Image => return None,
            SlashItem::Diagram(model, _) => BlockKind::Diagram {
                model: model.clone(),
                width: 1.0,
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
        cx.notify();
    }

    /// What the "/" menu shows now.
    pub(crate) fn slash_items(&self) -> Vec<SlashItem> {
        let Some(slash) = &self.paper.slash else {
            return Vec::new();
        };
        let models: Vec<(ModelId, String)> = self
            .doc()
            .map(|d| {
                d.models()
                    .into_iter()
                    .map(|(id, _, name)| (id, name))
                    .collect()
            })
            .unwrap_or_default();
        filtered(SlashItem::all(&models), &slash.query)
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
        let Some(kind) = item.kind() else {
            self.paper_pick_image(cx);
            return;
        };
        self.paper_put(kind, window, cx);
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

    /// A click on page `page` at window position `at`: starts writing the block there, or selects it.
    pub(crate) fn paper_click(
        &mut self,
        page: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = self.paper.page_bounds.borrow().get(page).copied() else {
            return;
        };
        let y = f32::from(at.y - bounds.origin.y) / ZOOM;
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
        let left = rect.x * ZOOM - 4.0;
        let top = rect.y * ZOOM - 3.0;
        let width = rect.w * ZOOM + 8.0;
        let editor = crate::workspace::actions::shield_canvas_keys(div())
            .id("paper-block-editor")
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .min_h(px(rect.h.min(size * 2.0) * ZOOM + 6.0))
            .px(px(4.0))
            .py(px(2.0))
            .rounded(px(3.0))
            .bg(gpui::white())
            .border_1()
            .border_color(tokens.accent)
            .text_color(gpui::rgb(0x0a0a0a))
            .text_size(px(size * ZOOM))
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
        let menu = self.render_slash_menu(left, top + size * 1.6 * ZOOM + 10.0, tokens, cx);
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

    /// The "/" menu at (`left`, `top`) on the page, with kit list rows.
    fn render_slash_menu(
        &self,
        left: f32,
        top: f32,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let index = self.paper.slash.as_ref()?.index;
        let items = self.slash_items();
        let rows = items.into_iter().enumerate().map(|(i, item)| {
            let label = item.label();
            let icon = item.icon();
            ListItem::new(("slash", i))
                .selected(i == index)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.paper_insert(item.clone(), window, cx)
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(13.0))
                        .child(crate::ui::icon(icon, tokens.text_muted, 14.0))
                        .child(SharedString::from(label)),
                )
        });
        let empty = self.slash_items().is_empty();
        Some(
            div()
                .id("paper-slash")
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(240.0))
                .max_h(px(320.0))
                .overflow_y_scroll()
                .p(px(4.0))
                .rounded(px(8.0))
                .bg(tokens.raised)
                .border_1()
                .border_color(tokens.hairline)
                .text_color(tokens.text)
                .font_family(UI_FONT)
                .font_weight(FontWeight::NORMAL)
                .shadow(vec![gpui::BoxShadow {
                    color: tokens.shadow,
                    offset: gpui::point(px(0.0), px(2.0)),
                    blur_radius: px(6.0),
                    spread_radius: px(0.0),
                    inset: false,
                }])
                .occlude()
                .children(rows)
                .when(empty, |menu| {
                    menu.child(
                        div()
                            .px(px(8.0))
                            .py(px(6.0))
                            .text_size(px(12.5))
                            .text_color(tokens.text_muted)
                            .child(tr!("paper.slash_empty")),
                    )
                })
                .into_any_element(),
        )
    }
}
