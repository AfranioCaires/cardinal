//! The document editor of the web app: one paper of a `.cardinal` file written on its laid-out pages, by the rules of
//! the desktop's paper view (`crates/cardinal/src/paper`). The page sends presses in points of a page and the keys it
//! does not keep, and paints what comes back: the pages as SVG, and the caret, the selection and the toolbar's state
//! as JSON.

use cardinal_core::format;
use cardinal_core::keymap::SHORTCUTS;
use cardinal_core::model::{Flag, Mark};
use cardinal_core::paper::selection::{self, Selection, Target, Unit};
use cardinal_core::paper::typing::{self, PendingMarks};
use cardinal_core::paper::undo::EditKind;
use cardinal_core::paper::{edit, html, Align, BlockId, BlockKind, Paper};
use cardinal_core::project::ModelId;
use cardinal_editor::doc::Document;
use cardinal_editor::writing::{self as rules, Drag, LiveBlock, Motion, PaperStyle, SlashItem};
use cardinal_i18n::tr;
use cardinal_paper::{BlockMark, CoverField, CoverGhost, Date, PageRect, Pages, Session, TextMap};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::{dark_sheet, diagram_art, json, Library};

mod panel;

/// The alignments the toolbar offers, in its order.
const ALIGNS: [Align; 4] = [Align::Start, Align::Center, Align::End, Align::Justify];

/// A box on a page, in points.
#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
pub struct Boxed {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl From<PageRect> for Boxed {
    fn from(rect: PageRect) -> Self {
        Boxed {
            page: rect.page,
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
        }
    }
}

/// An item of the Insert menu or the "/" menu: its name and the icon the page draws for it.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Item {
    pub label: String,
    pub icon: &'static str,
    /// The Insert menu group it belongs to, which the "/" menu titles.
    pub group: usize,
}

/// The open "/" menu: the items matching what was typed, and the highlighted one.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SlashMenu {
    pub items: Vec<Item>,
    pub index: usize,
}

/// What the page draws over the pages and in the toolbar.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct State {
    /// The caret, while there is one and nothing is selected.
    pub caret: Option<Boxed>,
    /// The colour the caret is drawn in: the ink of the paper's look on its sheet.
    pub ink: Option<String>,
    /// The boxes of the selected text, one per line.
    pub selection: Vec<Boxed>,
    /// The selected block when it holds no text, such as a diagram, ringed as the desktop rings it.
    pub block: Option<Boxed>,
    /// Whether that block is a diagram, whose ring shows its side handles.
    pub diagram: bool,
    /// The name of the style of the selected block.
    pub style: &'static str,
    /// Index in [`PaperEditor::styles`] of that style, when it is one of them.
    pub style_index: Option<usize>,
    /// Whether the selected block takes a style: it holds text.
    pub writable: bool,
    /// Whether the marks apply: there is a caret.
    pub marking: bool,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// The colour of the selected text as `#rrggbbaa`, or `None` for the text's own.
    pub color: Option<String>,
    /// Index in the toolbar's alignments of the selected block's, when a block is selected.
    pub align: Option<usize>,
    /// Which list the selected block is: `bullets`, `numbers` or none.
    pub list: Option<&'static str>,
    pub slash: Option<SlashMenu>,
    pub words: usize,
    pub selected_words: usize,
    pub dirty: bool,
    /// Whether a followed link left a paragraph to go back to.
    pub back: bool,
}

/// The `#rrggbbaa` of `color`.
fn hex(color: cardinal_core::Color) -> String {
    let cardinal_core::Color(r, g, b, a) = color;
    format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
}

/// The icon name the page draws for an Insert menu item, as the desktop's `slash_icon` names it.
fn icon_of(item: &SlashItem) -> &'static str {
    match item {
        SlashItem::Heading(_) => "heading",
        SlashItem::Bullets => "list",
        SlashItem::Numbers => "list-ordered",
        SlashItem::Quote => "quote",
        SlashItem::Callout => "info",
        SlashItem::Code => "code",
        SlashItem::Divider => "separator-horizontal",
        SlashItem::PageBreak => "file-plus",
        SlashItem::Toc => "table-of-contents",
        SlashItem::Table => "table",
        SlashItem::Image => "image",
        SlashItem::Footnote => "asterisk",
        SlashItem::ProjectDiagram | SlashItem::Diagram(_) => "network",
        SlashItem::Live(LiveBlock::Dictionary) => "book-open",
        SlashItem::Live(LiveBlock::Ddl) => "file-code",
        SlashItem::Live(LiveBlock::Check) => "shield-check",
        SlashItem::Live(LiveBlock::Entities) => "layout-grid",
        SlashItem::Live(LiveBlock::Decisions) => "files",
    }
}

fn item(slash: &SlashItem) -> Item {
    Item {
        label: slash.label(),
        icon: icon_of(slash),
        group: slash.group(),
    }
}

/// A diagram of the project as the Insert menu lists it to pick one.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct PickerDiagram {
    pub id: String,
    pub name: String,
    /// The kind's short name, such as `ER`.
    pub chip: &'static str,
    /// The diagram block of the paper that already shows it, as "Diagram n".
    pub used: Option<String>,
}

/// What an item of the Insert menu asks of the page after it is picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    /// It is in the paper.
    Done,
    /// The list of the project's diagrams to pick one from.
    Diagrams,
    /// A picture file to open.
    Picture,
}

/// The paper being written, with no JavaScript in its types so it can be tested natively.
pub struct PaperEditor {
    doc: Document,
    paper: ModelId,
    dark: bool,
    today: Date,
    session: Option<Session>,
    pages: Option<Pages>,
    sizes: Vec<(f32, f32)>,
    map: TextMap,
    marks: Vec<BlockMark>,
    margins: (f32, f32),
    /// The paper as last laid out, and in which theme.
    laid: Option<(Paper, bool)>,
    error: Option<String>,
    /// The block the toolbar acts on: the one the caret is in or the last one clicked.
    selected: Option<BlockId>,
    /// Styles chosen at the caret, such as Ctrl+B before typing.
    pending: PendingMarks,
    /// The x, in points, that a run of Up and Down keeps.
    goal_x: Option<f32>,
    drag: Option<Drag>,
    /// The "/" menu, while open: what was typed after the slash and the highlighted row.
    slash: Option<(String, usize)>,
    /// The cover texts of the laid-out pages, and what the editor draws for the empty ones.
    covers: Vec<CoverField>,
    ghosts: Vec<CoverGhost>,
    /// The paragraph a followed link was in, to go back to.
    back: Option<BlockId>,
    /// The block a followed link leads to, for the page to scroll to and flash once.
    flash: Option<BlockId>,
    /// The broken link last followed: its block, its byte range there and its label.
    broken: Option<(BlockId, std::ops::Range<usize>, String)>,
    /// The open choice of a link's target: the block, the bytes the link replaces and the words it shows.
    linking: Option<(BlockId, std::ops::Range<usize>, String)>,
    /// The bytes of the caret's text the input method's composition holds, which its next update replaces.
    marked: Option<std::ops::Range<usize>>,
}

impl PaperEditor {
    /// Opens paper `paper` of the `.cardinal` file `bytes`.
    pub fn open(bytes: &[u8], paper: &str, today: Date) -> Result<PaperEditor, String> {
        let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
        let project = format::read(text).map_err(|error| error.to_string())?;
        let id = ModelId(paper.to_string());
        if project.paper(&id).is_none() {
            return Err(paper.to_string());
        }
        let mut doc = Document::from_project(1, project);
        doc.open_paper(&id);
        doc.dirty = false;
        Ok(PaperEditor {
            doc,
            paper: id,
            dark: false,
            today,
            session: None,
            pages: None,
            sizes: Vec::new(),
            map: TextMap::default(),
            marks: Vec::new(),
            margins: (0.0, 0.0),
            laid: None,
            error: None,
            selected: None,
            pending: PendingMarks::default(),
            goal_x: None,
            drag: None,
            slash: None,
            covers: Vec::new(),
            ghosts: Vec::new(),
            back: None,
            flash: None,
            broken: None,
            marked: None,
            linking: None,
        })
    }

    /// The file as `.cardinal` bytes.
    pub fn save(&self) -> Result<Vec<u8>, String> {
        format::write(&self.doc.project())
            .map(String::into_bytes)
            .map_err(|error| error.to_string())
    }

    pub fn dirty(&self) -> bool {
        self.doc.dirty
    }

    pub fn saved(&mut self) {
        self.doc.dirty = false;
    }

    pub fn paper(&self) -> Option<&Paper> {
        self.doc.project_ref().paper(&self.paper)
    }

    /// The project as it is now, for exporting it.
    pub fn library(&self) -> Library {
        Library::from_project(self.doc.project())
    }

    /// Lays the paper out again when it changed since the last layout, or the theme did, and returns its page count.
    pub fn lay_out(&mut self, dark: bool) -> Result<usize, String> {
        let paper = self.paper().cloned().ok_or_else(|| self.paper.0.clone())?;
        if self.laid.as_ref() == Some(&(paper.clone(), dark)) {
            return match &self.error {
                Some(error) => Err(error.clone()),
                None => Ok(self.sizes.len()),
            };
        }
        self.dark = dark;
        let project = self.doc.project_ref();
        let sheet = dark.then(dark_sheet);
        let art = diagram_art(project, dark);
        let markup = cardinal_paper::labels::markup_with(&paper, project, sheet.as_deref(), &art)
            .ok_or_else(|| paper.name.clone())?;
        let compiled = match self.session.as_mut() {
            Some(session) => session.compile(&markup),
            None => Session::new(&markup, self.today).and_then(|mut session| {
                let pages = session.compile(&markup);
                self.session = Some(session);
                pages
            }),
        };
        self.margins = rules::margins(&paper);
        self.laid = Some((paper, dark));
        let pages = match compiled {
            Ok(pages) => pages,
            Err(error) => {
                let error = error.to_string();
                self.error = Some(error.clone());
                return Err(error);
            }
        };
        self.error = None;
        self.sizes = (0..pages.len())
            .filter_map(|i| pages.page_size(i))
            .collect();
        self.map = pages.text_map();
        self.marks = pages.block_marks();
        self.covers = pages.cover_fields();
        self.ghosts = pages.cover_ghosts();
        self.pages = Some(pages);
        Ok(self.sizes.len())
    }

    /// Page `index` as SVG.
    pub fn page(&self, index: usize) -> Option<String> {
        self.pages.as_ref()?.svg(index)
    }

    /// What page `index` shows, as a number that changes when it does.
    pub fn page_key(&self, index: usize) -> Option<u64> {
        self.pages.as_ref()?.page_hash(index)
    }

    pub fn page_size(&self, index: usize) -> Option<(f32, f32)> {
        self.sizes.get(index).copied()
    }

    /// The caret and selection, when there is one and it still names its text.
    pub fn caret(&self) -> Option<Selection> {
        self.doc.paper_selection?.clamped(self.paper()?)
    }

    fn writing_block(&self) -> Option<BlockId> {
        self.caret().map(|s| s.focus.target.block())
    }

    fn selected_block(&self) -> Option<&cardinal_core::paper::Block> {
        self.paper()?.block(self.selected?)
    }

    /// Puts the caret and selection at `selection`, or takes them away. Pending styles end and the typing run is
    /// sealed.
    pub fn select(&mut self, selection: Option<Selection>) {
        self.marked = None;
        self.doc.paper_selection = selection;
        self.doc.seal_paper();
        if let Some(selection) = selection {
            self.selected = Some(selection.focus.target.block());
        }
        self.pending.clear();
        self.update_slash();
    }

    fn update_slash(&mut self) {
        let query = self
            .paper()
            .and_then(|paper| rules::slash_query(paper, self.caret()));
        self.slash = query.map(|query| {
            let index = match &self.slash {
                Some((open, index)) if *open == query => *index,
                _ => 0,
            };
            (query, index)
        });
    }

    fn slash_items(&self) -> Vec<SlashItem> {
        self.slash
            .as_ref()
            .map(|(query, _)| rules::filtered(SlashItem::all(), query))
            .unwrap_or_default()
    }

    /// Runs an edit of the text at the selection as an undo step named `label`. Returns whether the paper changed.
    pub fn edit_text(
        &mut self,
        label: &str,
        kind: EditKind,
        change: impl FnOnce(&mut Paper, &Selection) -> Option<Selection>,
    ) -> bool {
        if !self.doc.edit_paper_text(label, kind, change) {
            return false;
        }
        if let Some(block) = self.writing_block() {
            self.selected = Some(block);
        }
        self.goal_x = None;
        self.update_slash();
        true
    }

    /// One change of the paper as one undo step.
    fn step<R>(&mut self, label: &str, change: impl FnOnce(&mut Paper) -> R) -> Option<R> {
        self.slash = None;
        self.doc.seal_paper();
        self.doc.edit_paper(label, change)
    }

    /// A press of the left button at (`x`, `y`) points of page `page`, the `clicks`th in a row: places the caret,
    /// selects a word or a paragraph, extends the selection with `shift`, or selects a block that holds no text.
    pub fn press(&mut self, page: usize, x: f32, y: f32, clicks: u32, shift: bool) {
        let note = self.map.note_at(page, x, y);
        let block = note
            .map(|position| position.target.block())
            .or_else(|| rules::block_at(&self.marks, page, y));
        let writes = block
            .and_then(|b| self.paper()?.block(b))
            .is_some_and(|b| rules::writes_in(&b.kind));
        if let Some(block) = block.filter(|_| !writes) {
            self.select(None);
            self.selected = Some(block);
            self.drag = None;
            return;
        }
        let Some(position) = self.map.position_at(page, x, y) else {
            return;
        };
        let current = self.caret();
        let Some(paper) = self.paper() else {
            return;
        };
        let (drag, selection) = rules::pressed(paper, position, clicks, current, shift);
        self.drag = Some(drag);
        self.goal_x = None;
        self.select(Some(selection));
    }

    /// The pointer, held down since a press, is at (`x`, `y`) points of page `page`: the selection grows to it.
    pub fn drag_to(&mut self, page: usize, x: f32, y: f32) {
        let Some(drag) = self.drag else {
            return;
        };
        let Some(position) = self.map.position_at(page, x, y) else {
            return;
        };
        let Some(selection) = self
            .paper()
            .and_then(|paper| rules::dragged(paper, &drag, position))
        else {
            return;
        };
        self.doc.paper_selection = Some(selection);
        self.selected = Some(selection.focus.target.block());
    }

    pub fn release(&mut self) {
        self.drag = None;
    }

    fn move_caret(&mut self, motion: Motion, extend: bool) {
        let Some(selection) = self.caret() else {
            return;
        };
        let Some(paper) = self.paper() else {
            return;
        };
        let Some((moved, goal)) = rules::move_selection(
            paper,
            Some(&self.map),
            selection,
            motion,
            extend,
            self.goal_x,
        ) else {
            return;
        };
        self.select(Some(moved));
        self.goal_x = goal;
    }

    /// Types `text` over the selection, in the styles chosen at the caret, and after a space turns a Markdown
    /// marker at the start of the paragraph into its style.
    pub fn type_text(&mut self, text: &str) {
        let marks = self.pending.marks().to_vec();
        if !self.edit_text(
            tr!("paper.edit.text"),
            EditKind::typing(text),
            |paper, at| typing::insert(paper, at, text, &marks),
        ) {
            return;
        }
        self.pending.clear();
        if text == " " {
            self.edit_text(tr!("paper.edit.style"), EditKind::Other, |paper, at| {
                typing::autoformat_at(paper, at)
            });
        }
    }

    /// The input method's composition is `text` now: it replaces the composition so far, or the selection, and the
    /// caret stands after it. With `done` the composition ends and the text stays as typed.
    pub fn compose(&mut self, text: &str, done: bool) {
        let Some(selection) = self.caret() else {
            return;
        };
        let over = match self.marked.take() {
            Some(range) => Selection::new(
                selection::Position::new(selection.focus.target, range.start),
                selection::Position::new(selection.focus.target, range.end),
            ),
            None => selection,
        };
        let Some(start) = self
            .paper()
            .and_then(|paper| over.ordered(paper))
            .map(|(start, _)| start)
        else {
            return;
        };
        self.doc.paper_selection = Some(over);
        let marks = self.pending.marks().to_vec();
        self.edit_text(
            tr!("paper.edit.text"),
            EditKind::typing(text),
            |paper, at| typing::insert(paper, at, text, &marks),
        );
        self.marked = (!done && !text.is_empty()).then(|| start.offset..start.offset + text.len());
        if done {
            self.pending.clear();
        }
    }

    /// The desktop's action for key `key` (spelt as the keymap spells it, such as `ctrl-b`) in a document.
    fn action(key: &str) -> Option<&'static str> {
        SHORTCUTS
            .iter()
            .find(|shortcut| {
                shortcut
                    .keys
                    .iter()
                    .any(|(keys, context)| *keys == key && *context == "Paper")
            })
            .map(|shortcut| shortcut.action)
    }

    /// Key `key` (a name as the keymap spells keys: `left`, `enter`, `b`…) with its modifiers. Returns whether it was
    /// used; an unused key is the page's.
    pub fn key(&mut self, key: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
        let mut spelt = String::new();
        for (held, name) in [(ctrl, "ctrl-"), (alt, "alt-"), (shift, "shift-")] {
            if held {
                spelt.push_str(name);
            }
        }
        spelt.push_str(key);
        if let Some(action) = Self::action(&spelt) {
            return self.run(action);
        }
        if key == "escape" {
            return self.escape();
        }
        let Some(caret) = self.caret() else {
            return self.block_key(key);
        };
        let unit = if ctrl { Unit::Word } else { Unit::Character };
        if self.slash.is_some() && !shift {
            match key {
                "up" => return self.slash_step(-1),
                "down" => return self.slash_step(1),
                "enter" => {
                    let index = self.slash.as_ref().map_or(0, |(_, index)| *index);
                    if let Some(picked) = self.slash_items().get(index).cloned() {
                        self.insert(picked);
                    }
                    return true;
                }
                _ => {}
            }
        }
        let motion = match key {
            "left" => Some(Motion::Back(unit)),
            "right" => Some(Motion::Forward(unit)),
            "up" => Some(Motion::Up),
            "down" => Some(Motion::Down),
            "home" if ctrl => Some(Motion::DocumentStart),
            "end" if ctrl => Some(Motion::DocumentEnd),
            "home" => Some(Motion::LineStart),
            "end" => Some(Motion::LineEnd),
            _ => None,
        };
        if let Some(motion) = motion {
            self.move_caret(motion, shift);
            return true;
        }
        let collapsed = caret.is_collapsed();
        match key {
            "enter" => {
                self.edit_text(tr!("paper.edit.split"), EditKind::Other, typing::enter);
            }
            "backspace" => {
                let kind = if collapsed {
                    EditKind::DeleteBackward
                } else {
                    EditKind::Other
                };
                self.edit_text(tr!("paper.edit.text"), kind, |paper, at| {
                    typing::delete_backward(paper, at, unit)
                });
            }
            "delete" => {
                let kind = if collapsed {
                    EditKind::DeleteForward
                } else {
                    EditKind::Other
                };
                self.edit_text(tr!("paper.edit.text"), kind, |paper, at| {
                    typing::delete_forward(paper, at, unit)
                });
            }
            _ => return false,
        }
        true
    }

    /// Delete and Enter with a block selected and no caret: removes it, or starts a paragraph after it.
    fn block_key(&mut self, key: &str) -> bool {
        let Some(block) = self.selected else {
            return false;
        };
        match key {
            "delete" | "backspace" => {
                self.step(tr!("paper.edit.remove"), |paper| {
                    edit::remove_block(paper, block)
                });
                self.selected = None;
                true
            }
            "enter" => {
                let next = self.step(tr!("paper.edit.insert"), |paper| {
                    edit::insert_block(paper, Some(block), BlockKind::paragraph(""))
                });
                if let Some(next) = next {
                    self.edit_block(next, Some(0));
                }
                true
            }
            _ => false,
        }
    }

    fn slash_step(&mut self, step: isize) -> bool {
        let count = self.slash_items().len();
        if let Some((_, index)) = &mut self.slash {
            if count > 0 {
                *index = index.saturating_add_signed(step).min(count - 1);
            }
        }
        true
    }

    /// Esc: closes the "/" menu, or collapses the selection to its caret. Returns whether it did either.
    pub fn escape(&mut self) -> bool {
        if self.slash.take().is_some() {
            return true;
        }
        match self.caret() {
            Some(selection) if !selection.is_collapsed() => {
                self.select(Some(Selection::caret(selection.focus)));
                true
            }
            _ => false,
        }
    }

    /// Runs the desktop's action `action` of a document. Returns whether it was one.
    fn run(&mut self, action: &str) -> bool {
        match action {
            "Undo" => self.undo(),
            "Redo" => self.redo(),
            "SelectAll" => {
                let all = self.paper().and_then(selection::select_all);
                self.select(all);
            }
            "FormatBold" => self.format(Flag::Bold),
            "FormatItalic" => self.format(Flag::Italic),
            "FormatUnderline" => self.format(Flag::Underline),
            "PaperParagraph" => self.set_kind(PaperStyle::Paragraph.kind()),
            "PaperHeading1" => self.set_kind(PaperStyle::Heading(1).kind()),
            "PaperHeading2" => self.set_kind(PaperStyle::Heading(2).kind()),
            "PaperHeading3" => self.set_kind(PaperStyle::Heading(3).kind()),
            "PaperNumbers" => self.set_kind(PaperStyle::Numbers.kind()),
            "PaperBullets" => self.set_kind(PaperStyle::Bullets.kind()),
            "Indent" => self.tab(false),
            "Outdent" => self.tab(true),
            _ => return false,
        }
        true
    }

    pub fn undo(&mut self) {
        self.doc.undo();
        self.after_history();
    }

    pub fn redo(&mut self) {
        self.doc.redo();
        self.after_history();
    }

    fn after_history(&mut self) {
        self.pending.clear();
        self.goal_x = None;
        if let Some(block) = self.writing_block() {
            self.selected = Some(block);
        }
        self.update_slash();
    }

    /// Tab, or Shift+Tab with `back`: the next (or previous) cell of a table, a new row past the last one; in a list,
    /// the selected items one level deeper (or shallower).
    fn tab(&mut self, back: bool) {
        let Some(selection) = self.caret() else {
            return;
        };
        if !matches!(selection.focus.target, Target::Cell { .. }) {
            self.edit_text(tr!("paper.edit.indent"), EditKind::Other, |paper, at| {
                typing::indent(paper, at, back)
            });
            return;
        }
        let step = self
            .paper()
            .and_then(|paper| rules::cell_step(paper, &selection, back));
        if let Some(next) = step {
            self.select(Some(next));
            return;
        }
        self.edit_text(tr!("paper.edit.row"), EditKind::Other, |paper, at| {
            typing::next_cell(paper, at, back)
        });
    }

    /// Bold, italic or underline: over a selection, on or off for all of it; at a caret, for the text typed next.
    pub fn format(&mut self, flag: Flag) {
        let Some(selection) = self.caret() else {
            return;
        };
        if selection.is_collapsed() {
            let at_caret = self
                .paper()
                .is_some_and(|paper| typing::has_flag(paper, &selection, flag));
            self.pending.toggle(flag, at_caret);
            return;
        }
        self.edit_text(tr!("paper.edit.style"), EditKind::Other, |paper, at| {
            typing::toggle_flag(paper, at, flag)
        });
    }

    /// Whether the text typed or selected now has `flag`, as the toolbar shows it.
    fn flag(&self, flag: Flag) -> bool {
        let Some(selection) = self.caret() else {
            return false;
        };
        let has = self
            .paper()
            .is_some_and(|paper| typing::has_flag(paper, &selection, flag));
        if selection.is_collapsed() {
            self.pending.flag(flag, has)
        } else {
            has
        }
    }

    /// Applies `mark` to the selected text as one undo step, or at a caret to the text typed next.
    pub fn mark(&mut self, mark: Mark) {
        let Some(selection) = self.caret() else {
            return;
        };
        if selection.is_collapsed() {
            self.pending.set(mark);
            return;
        }
        self.edit_text(tr!("paper.edit.style"), EditKind::Other, |paper, at| {
            typing::apply_mark(paper, at, mark)
        });
    }

    /// Gives every text block the selection touches the kind of `kind`, keeping their text; without a caret, the
    /// selected text block.
    pub fn set_kind(&mut self, kind: BlockKind) {
        if self.caret().is_some() {
            self.edit_text(tr!("paper.edit.style"), EditKind::Other, |paper, at| {
                typing::set_kind_in(paper, at, &kind)
            });
            return;
        }
        let Some(block) = self.selected else {
            return;
        };
        if !self.selected_block().is_some_and(|b| b.kind.is_text()) {
            return;
        }
        self.step(tr!("paper.edit.style"), |paper| {
            edit::set_kind(paper, block, kind)
        });
        self.edit_block(block, None);
    }

    /// The style menu's style `index`.
    pub fn set_style(&mut self, index: usize) {
        if let Some((_, kind)) = rules::styles().into_iter().nth(index) {
            self.set_kind(kind);
        }
    }

    /// The bullets (or, with `ordered`, numbers) button: the list on, or off when the block already is one.
    pub fn toggle_list(&mut self, ordered: bool) {
        let style = if ordered {
            PaperStyle::Numbers
        } else {
            PaperStyle::Bullets
        };
        let on = self
            .selected_block()
            .is_some_and(|b| rules::same_style(&b.kind, &style.kind()));
        self.set_kind(if on {
            BlockKind::paragraph("")
        } else {
            style.kind()
        });
    }

    /// Aligns the selected block as the toolbar's alignment `index`.
    pub fn set_align(&mut self, index: usize) {
        let (Some(block), Some(align)) = (self.selected, ALIGNS.get(index).copied()) else {
            return;
        };
        self.step(tr!("paper.edit.align"), |paper| {
            edit::set_align(paper, block, align)
        });
    }

    /// Puts the caret in block `block` at byte `caret`, or at its end; a block without text is only selected.
    fn edit_block(&mut self, block: BlockId, caret: Option<usize>) {
        self.doc.seal_paper();
        let caret = self
            .paper()
            .and_then(|paper| rules::caret_in(paper, block, caret));
        self.select(caret);
        if caret.is_none() {
            self.selected = Some(block);
        }
    }

    /// Puts block `kind` in the paper where the Insert menu puts it, and goes on writing.
    fn put(&mut self, kind: BlockKind) {
        let writing = self.writing_block();
        let selected = self.selected;
        if let Some(next) = self.step(tr!("paper.edit.insert"), |paper| {
            rules::put(paper, kind, writing, selected)
        }) {
            self.edit_block(next, Some(0));
        }
    }

    /// Puts Insert menu item `item` in the paper, or says what the page must ask first.
    pub fn insert(&mut self, item: SlashItem) -> Picked {
        match (item.kind(), &item) {
            (Some(kind), _) => self.put(kind),
            (None, SlashItem::ProjectDiagram) => return Picked::Diagrams,
            (None, SlashItem::Live(live)) => {
                let models: Vec<_> = self
                    .doc
                    .models()
                    .into_iter()
                    .map(|(id, kind, _)| (id, kind))
                    .collect();
                let model = live.model_among(&models, &self.doc.active_model);
                self.put(live.block(model));
            }
            (None, SlashItem::Footnote) => self.footnote(),
            (None, _) => return Picked::Picture,
        }
        Picked::Done
    }

    fn footnote(&mut self) {
        let from_slash = self.slash.is_some();
        let place = self.caret().or_else(|| {
            self.paper()
                .and_then(|paper| rules::footnote_place(paper, self.selected))
        });
        let Some(selection) = place else {
            self.put(BlockKind::paragraph(""));
            if self.caret().is_some() {
                self.footnote();
            }
            return;
        };
        self.doc.paper_selection = Some(selection);
        self.doc.seal_paper();
        self.edit_text(tr!("paper.edit.insert"), EditKind::Other, |paper, at| {
            rules::footnote(paper, at, from_slash)
        });
    }

    /// The diagrams of the project, as the Insert menu lists them to pick one.
    pub fn diagrams(&self) -> Vec<PickerDiagram> {
        self.doc
            .models()
            .into_iter()
            .map(|(id, kind, name)| PickerDiagram {
                used: self.used_as(&id),
                id: id.0,
                name,
                chip: (cardinal_editor::kinds::ui(kind).chip)(),
            })
            .collect()
    }

    /// Copies the selection: its text and its HTML with the styles a paper keeps. With `cut`, also deletes it.
    pub fn copy(&mut self, cut: bool) -> Option<(String, String)> {
        let selection = self.caret().filter(|s| !s.is_collapsed())?;
        let paper = self.paper()?;
        let text = typing::selected_text(paper, &selection);
        let markup = html::to_html(paper, &selection);
        if cut {
            self.edit_text(tr!("paper.edit.cut"), EditKind::Other, |paper, at| {
                typing::delete_selection(paper, at)
            });
        }
        Some((text, markup))
    }

    /// Pastes over the selection: `markup` with the styles a paper can show when it has any and not `plain`, else
    /// `text`, a line break starting a new block.
    pub fn paste(&mut self, text: &str, markup: &str, plain: bool) {
        let blocks = (!plain && !markup.is_empty())
            .then(|| html::from_html(markup))
            .filter(|blocks| !blocks.is_empty());
        if let Some(blocks) = blocks {
            self.edit_text(tr!("paper.edit.paste"), EditKind::Other, |paper, at| {
                typing::insert_blocks(paper, at, &blocks)
            });
            return;
        }
        let text = text.replace("\r\n", "\n");
        let marks = self.pending.marks().to_vec();
        self.edit_text(tr!("paper.edit.paste"), EditKind::Other, |paper, at| {
            typing::insert(paper, at, &text, &marks)
        });
    }

    /// The selected bytes when the selection lies inside one block's own text.
    fn block_range(&self) -> Option<std::ops::Range<usize>> {
        let selection = self.caret()?;
        let (Target::Block(block), Target::Block(other)) =
            (selection.anchor.target, selection.focus.target)
        else {
            return None;
        };
        if block != other {
            return None;
        }
        let (from, to) = (selection.anchor.offset, selection.focus.offset);
        Some(from.min(to)..from.max(to))
    }

    pub fn state(&self) -> State {
        let caret = self.caret();
        let paper = self.paper();
        let selection = match (caret, paper) {
            (Some(caret), Some(paper)) if !caret.is_collapsed() => self
                .map
                .selection(paper, &caret)
                .into_iter()
                .map(Boxed::from)
                .collect(),
            _ => Vec::new(),
        };
        let shown = caret
            .filter(Selection::is_collapsed)
            .and_then(|caret| self.map.caret(&caret.focus))
            .map(Boxed::from);
        let selected = self.selected_block();
        let block = selected
            .filter(|_| caret.is_none())
            .and_then(|b| rules::block_rect(&self.marks, &self.sizes, self.margins, b.id))
            .map(|rect| Boxed {
                page: rect.page,
                x: rect.x,
                y: rect.y,
                w: rect.w,
                h: rect.h,
            });
        let kind = selected.map(|b| &b.kind);
        let style_index = kind.and_then(|kind| {
            rules::styles()
                .iter()
                .position(|(_, style)| rules::same_style(style, kind))
        });
        let color = selected
            .and_then(|b| b.kind.rich())
            .zip(self.block_range().filter(|range| !range.is_empty()))
            .and_then(|(rich, range)| rich.color(range))
            .map(hex);
        let list = match kind {
            Some(BlockKind::ListItem { ordered: true, .. }) => Some("numbers"),
            Some(BlockKind::ListItem { ordered: false, .. }) => Some("bullets"),
            _ => None,
        };
        let ink = paper
            .and_then(cardinal_paper::labels::aesthetic_of)
            .map(|look| {
                if self.dark {
                    look.on_dark(&dark_sheet())
                } else {
                    look
                }
            })
            .map(|look| look.colors.ink);
        State {
            caret: shown,
            ink,
            selection,
            block,
            diagram: matches!(kind, Some(BlockKind::Diagram { .. })),
            style: rules::style_name(kind),
            style_index,
            writable: kind.is_some_and(BlockKind::is_text),
            marking: caret.is_some(),
            bold: self.flag(Flag::Bold),
            italic: self.flag(Flag::Italic),
            underline: self.flag(Flag::Underline),
            color,
            align: selected.and_then(|b| ALIGNS.iter().position(|a| *a == b.align)),
            list,
            slash: self.slash.as_ref().map(|(_, index)| SlashMenu {
                items: self.slash_items().iter().map(item).collect(),
                index: *index,
            }),
            words: paper.map_or(0, Paper::word_count),
            selected_words: match (caret, paper) {
                (Some(caret), Some(paper)) => rules::selected_words(paper, &caret),
                _ => 0,
            },
            dirty: self.dirty(),
            back: self.back.is_some(),
        }
    }
}

/// Styles and colours as the toolbar's menus list them.
#[derive(Serialize, Debug)]
struct Choices {
    styles: Vec<&'static str>,
    colors: Vec<(&'static str, Option<String>)>,
    highlights: Vec<(&'static str, Option<String>)>,
    insert: Vec<Vec<Item>>,
}

fn swatches(
    colors: [(&'static str, Option<cardinal_core::Color>); 6],
) -> Vec<(&'static str, Option<String>)> {
    colors
        .into_iter()
        .map(|(name, color)| (name, color.map(hex)))
        .collect()
}

/// The paper of a `.cardinal` file being written in the web app.
#[wasm_bindgen]
pub struct Writer(PaperEditor);

#[wasm_bindgen]
impl Writer {
    /// Opens paper `paper` of the `.cardinal` file `bytes`, dating it `year`-`month`-`day`.
    pub fn open(
        bytes: &[u8],
        paper: &str,
        year: i32,
        month: u8,
        day: u8,
    ) -> Result<Writer, JsError> {
        PaperEditor::open(bytes, paper, Date { year, month, day })
            .map(Writer)
            .map_err(|error| JsError::new(&error))
    }

    pub fn save(&self) -> Result<Vec<u8>, JsError> {
        self.0.save().map_err(|error| JsError::new(&error))
    }

    pub fn dirty(&self) -> bool {
        self.0.dirty()
    }

    pub fn saved(&mut self) {
        self.0.saved();
    }

    /// Lays the paper out when it changed, in the dark theme with `dark`, and returns its page count. The paper
    /// and date arguments are the reader's; the writer has its own.
    pub fn lay_out(
        &mut self,
        _paper: &str,
        dark: bool,
        _year: i32,
        _month: u8,
        _day: u8,
    ) -> Result<usize, JsError> {
        self.0.lay_out(dark).map_err(|error| JsError::new(&error))
    }

    pub fn page(&self, index: usize) -> Option<String> {
        self.0.page(index)
    }

    /// A text that changes when page `index` does, so unchanged pages are not drawn again.
    pub fn page_key(&self, index: usize) -> String {
        self.0
            .page_key(index)
            .map_or_else(String::new, |key| key.to_string())
    }

    pub fn page_size(&self, index: usize) -> Vec<f32> {
        self.0
            .page_size(index)
            .map(|(w, h)| vec![w, h])
            .unwrap_or_default()
    }

    /// The words of the paper, whatever `_paper` names.
    pub fn words(&self, _paper: &str) -> usize {
        self.0.paper().map_or(0, Paper::word_count)
    }

    /// The paper as PDF, as it prints.
    pub fn pdf(&self, paper: &str, year: i32, month: u8, day: u8) -> Result<Vec<u8>, JsError> {
        self.0
            .library()
            .pdf(paper, Date { year, month, day })
            .map_err(|error| JsError::new(&error))
    }

    /// The paper as Markdown (`md`) or HTML (`html`).
    pub fn export_paper(&self, paper: &str, format: &str) -> Result<Vec<u8>, JsError> {
        self.0
            .library()
            .export_paper(paper, format)
            .map_err(|error| JsError::new(&error))
    }

    /// JSON of what the page draws: see [`State`].
    pub fn state(&self) -> Result<String, JsError> {
        json(&self.0.state())
    }

    /// JSON of the toolbar's menus: the styles, the text colours and highlights (name and `#rrggbbaa`), and the
    /// Insert menu's groups.
    pub fn choices(&self) -> Result<String, JsError> {
        json(&Choices {
            styles: rules::styles().into_iter().map(|(name, _)| name).collect(),
            colors: swatches(rules::text_colors()),
            highlights: swatches(rules::highlights()),
            insert: SlashItem::GROUPS
                .iter()
                .map(|group| group.iter().map(item).collect())
                .collect(),
        })
    }

    pub fn press(&mut self, page: usize, x: f32, y: f32, clicks: u32, shift: bool) {
        self.0.press(page, x, y, clicks, shift);
    }

    pub fn drag_to(&mut self, page: usize, x: f32, y: f32) {
        self.0.drag_to(page, x, y);
    }

    pub fn release(&mut self) {
        self.0.release();
    }

    pub fn key(&mut self, key: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
        self.0.key(key, ctrl, shift, alt)
    }

    pub fn type_text(&mut self, text: &str) {
        self.0.type_text(text);
    }

    pub fn undo(&mut self) {
        self.0.undo();
    }

    pub fn redo(&mut self) {
        self.0.redo();
    }

    /// Bold (0), italic (1) or underline (2) set on or off.
    pub fn set_flag(&mut self, flag: u8, on: bool) {
        let flag = match flag {
            0 => Flag::Bold,
            1 => Flag::Italic,
            _ => Flag::Underline,
        };
        self.0.mark(Mark::Set(flag, on));
    }

    /// Text colour `index` of the menu.
    pub fn set_color(&mut self, index: usize) {
        if let Some((_, color)) = rules::text_colors().get(index) {
            self.0.mark(Mark::Color(*color));
        }
    }

    /// Highlight `index` of the menu.
    pub fn set_highlight(&mut self, index: usize) {
        if let Some((_, color)) = rules::highlights().get(index) {
            self.0.mark(Mark::Highlight(*color));
        }
    }

    pub fn set_style(&mut self, index: usize) {
        self.0.set_style(index);
    }

    pub fn set_align(&mut self, index: usize) {
        self.0.set_align(index);
    }

    pub fn toggle_list(&mut self, ordered: bool) {
        self.0.toggle_list(ordered);
    }

    /// Puts item `index` of group `group` of the Insert menu in the paper. Returns what the page asks next:
    /// `diagrams`, `picture`, or nothing.
    pub fn insert(&mut self, group: usize, index: usize) -> String {
        let Some(picked) = SlashItem::GROUPS
            .get(group)
            .and_then(|items| items.get(index))
            .cloned()
        else {
            return String::new();
        };
        match self.0.insert(picked) {
            Picked::Done => String::new(),
            Picked::Diagrams => "diagrams".into(),
            Picked::Picture => "picture".into(),
        }
    }

    /// Picks row `index` of the open "/" menu.
    pub fn pick_slash(&mut self, index: usize) -> String {
        let items = self.0.slash_items();
        let Some(picked) = items.get(index).cloned() else {
            return String::new();
        };
        match self.0.insert(picked) {
            Picked::Done => String::new(),
            Picked::Diagrams => "diagrams".into(),
            Picked::Picture => "picture".into(),
        }
    }

    /// JSON array of `{id, name, kind}` of the project's diagrams.
    pub fn diagrams(&self) -> Result<String, JsError> {
        json(&self.0.diagrams())
    }

    /// Puts diagram `model` of the project in the paper.
    pub fn insert_diagram(&mut self, model: &str) {
        self.0
            .insert(SlashItem::Diagram(ModelId(model.to_string())));
    }

    /// JSON `{text, html}` of the selection, or `null` when nothing is selected; with `cut`, it is deleted too.
    pub fn copy(&mut self, cut: bool) -> Result<String, JsError> {
        #[derive(Serialize)]
        struct Copied {
            text: String,
            html: String,
        }
        json(&self.0.copy(cut).map(|(text, html)| Copied { text, html }))
    }

    pub fn paste(&mut self, text: &str, html: &str, plain: bool) {
        self.0.paste(text, html, plain);
    }

    pub fn escape(&mut self) -> bool {
        self.0.escape()
    }
}

#[cfg(test)]
mod tests;
