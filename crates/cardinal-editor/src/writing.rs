//! Writing a document on its laid-out pages, the way both apps do it: where a key or a drag takes the caret, the
//! styles of the toolbar and its colours, the "/" menu and the Insert menu's items, and where an inserted block goes.
//! The text edits themselves are [`cardinal_core::paper::typing`]'s; the pages and their glyphs are
//! [`cardinal_paper`]'s.

use std::cmp::Ordering;

use cardinal_core::model::{DiagramKind, RichText};
use cardinal_core::paper::selection::{self, Position, Selection, Target, Unit};
use cardinal_core::paper::{edit, typing, BlockId, BlockKind, CalloutTone, Paper};
use cardinal_core::project::ModelId;
use cardinal_core::Color;
use cardinal_i18n::tr;
use cardinal_paper::{BlockMark, TextMap};

pub mod props;

/// Where the caret goes on a key, short of the page keys, which depend on the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Back(Unit),
    Forward(Unit),
    Up,
    Down,
    LineStart,
    LineEnd,
    DocumentStart,
    DocumentEnd,
}

impl Motion {
    pub fn is_vertical(self) -> bool {
        matches!(self, Motion::Up | Motion::Down)
    }
}

/// Where `motion` takes the caret from `from`, and the x (in points) that a run of Up and Down keeps, starting from
/// `goal_x`. Lines come from `map`, the text as last laid out; without it Home, End, Up and Down go to the edges of
/// the caret's text.
pub fn moved(
    paper: &Paper,
    map: Option<&TextMap>,
    from: Position,
    motion: Motion,
    goal_x: Option<f32>,
) -> Option<(Position, Option<f32>)> {
    let edge = |end: bool| {
        let length = selection::text(paper, from.target).map_or(0, str::len);
        Position::new(from.target, if end { length } else { 0 })
    };
    Some(match motion {
        Motion::Back(unit) => (selection::step(paper, &from, unit, false), None),
        Motion::Forward(unit) => (selection::step(paper, &from, unit, true), None),
        Motion::LineStart | Motion::LineEnd => {
            let end = motion == Motion::LineEnd;
            let line = map.and_then(|map| map.lines().get(map.line_of(&from)?).cloned());
            let to = match line {
                Some(line) => {
                    Position::new(from.target, if end { line.end() } else { line.start() })
                }
                None => edge(end),
            };
            (to, None)
        }
        Motion::DocumentStart => (selection::start(paper)?, None),
        Motion::DocumentEnd => (selection::end(paper)?, None),
        Motion::Up | Motion::Down => {
            let down = motion == Motion::Down;
            let Some(map) = map else {
                return Some((edge(down), goal_x));
            };
            let x = match goal_x {
                Some(x) => x,
                None => map.caret(&from)?.x,
            };
            let to = map.vertical(&from, x, down).unwrap_or_else(|| edge(down));
            (to, Some(x))
        }
    })
}

/// The selection after `motion` from `selection`, extending it with `extend`. Left and Right without Shift collapse
/// a selection to its start or end rather than moving.
pub fn move_selection(
    paper: &Paper,
    map: Option<&TextMap>,
    selection: Selection,
    motion: Motion,
    extend: bool,
    goal_x: Option<f32>,
) -> Option<(Selection, Option<f32>)> {
    let collapse = !extend
        && !selection.is_collapsed()
        && matches!(
            motion,
            Motion::Back(Unit::Character) | Motion::Forward(Unit::Character)
        );
    if collapse {
        let (start, end) = selection.ordered(paper)?;
        let caret = if motion == Motion::Back(Unit::Character) {
            start
        } else {
            end
        };
        return Some((Selection::caret(caret), None));
    }
    let (to, goal) = moved(paper, map, selection.focus, motion, goal_x)?;
    let moved = if extend {
        selection.extended_to(to)
    } else {
        Selection::caret(to)
    };
    Some((moved, goal.filter(|_| motion.is_vertical())))
}

/// How a drag grows the selection: by character, or by whole words or paragraphs after a double or triple click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grain {
    Character,
    Word,
    Paragraph,
}

/// A drag with the left button: how it grows, and what the click that started it selected.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    pub grain: Grain,
    pub origin: Selection,
}

/// A press at `position` after `clicks` quick clicks: a caret, or with `shift` the selection `current` extended to
/// it; a word on the second click and a paragraph on the third. Returns the drag it starts and what it selects.
pub fn pressed(
    paper: &Paper,
    position: Position,
    clicks: u32,
    current: Option<Selection>,
    shift: bool,
) -> (Drag, Selection) {
    let (grain, selection) = match clicks {
        0 | 1 => {
            let selection = match current.filter(|_| shift) {
                Some(old) => old.extended_to(position),
                None => Selection::caret(position),
            };
            (Grain::Character, selection)
        }
        2 => (
            Grain::Word,
            selection::word_at(paper, &position).unwrap_or(Selection::caret(position)),
        ),
        _ => (
            Grain::Paragraph,
            selection::paragraph_at(paper, &position).unwrap_or(Selection::caret(position)),
        ),
    };
    let origin = if grain == Grain::Character {
        Selection::caret(selection.anchor)
    } else {
        selection
    };
    (Drag { grain, origin }, selection)
}

/// The selection a drag from `drag` to `position` makes: whole words or paragraphs keep what the click selected.
pub fn dragged(paper: &Paper, drag: &Drag, position: Position) -> Option<Selection> {
    let (start, end) = drag.origin.ordered(paper)?;
    let unit = match drag.grain {
        Grain::Character => return Some(Selection::new(drag.origin.anchor, position)),
        Grain::Word => selection::word_at(paper, &position)?,
        Grain::Paragraph => selection::paragraph_at(paper, &position)?,
    };
    let (unit_start, unit_end) = unit.ordered(paper)?;
    let before = selection::compare(paper, &unit_start, &start)? == Ordering::Less;
    Some(if before {
        Selection::new(end, unit_start)
    } else {
        Selection::new(start, later(paper, unit_end, end))
    })
}

/// The later of two positions in reading order.
fn later(paper: &Paper, a: Position, b: Position) -> Position {
    match selection::compare(paper, &a, &b) {
        Some(Ordering::Less) => b,
        _ => a,
    }
}

/// The block starting closest above `y` on page `page`, or the last one started on an earlier page; `marks` in
/// reading order.
pub fn block_at(marks: &[BlockMark], page: usize, y: f32) -> Option<BlockId> {
    marks
        .iter()
        .rev()
        .find(|m| m.page < page || (m.page == page && m.y <= y + 2.0))
        .or_else(|| marks.iter().find(|m| m.page == page))
        .map(|m| m.block)
}

/// Where a block sits on its page, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockRect {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// The right and bottom margins of the paper's aesthetic, in points.
pub fn margins(paper: &Paper) -> (f32, f32) {
    const POINTS_PER_MM: f32 = 72.0 / 25.4;
    cardinal_paper::labels::aesthetic_of(paper).map_or((0.0, 0.0), |aesthetic| {
        (
            aesthetic.page.margin_right * POINTS_PER_MM,
            aesthetic.page.margin_bottom * POINTS_PER_MM,
        )
    })
}

/// The area of block `block` on pages of sizes `pages` (width, height): from its mark to the next block's, or to the
/// bottom margin of its page; `margins` as [`margins`] gives them.
pub fn block_rect(
    marks: &[BlockMark],
    pages: &[(f32, f32)],
    margins: (f32, f32),
    block: BlockId,
) -> Option<BlockRect> {
    let at = marks.iter().position(|m| m.block == block)?;
    let mark = marks.get(at)?;
    let (w, h) = *pages.get(mark.page)?;
    let (right, bottom) = margins;
    let end = marks
        .get(at + 1)
        .filter(|next| next.page == mark.page)
        .map_or(h - bottom, |next| next.y);
    Some(BlockRect {
        page: mark.page,
        x: mark.x,
        y: mark.y,
        w: (w - right - mark.x).max(24.0),
        h: (end - mark.y).max(12.0),
    })
}

/// The caret a click on block `block` leaves: at byte `caret` of its text or at its end, in the first cell of a
/// table. `None` for a block without text, which is only selected.
pub fn caret_in(paper: &Paper, block: BlockId, caret: Option<usize>) -> Option<Selection> {
    let kind = &paper.block(block)?.kind;
    let target = match kind {
        BlockKind::Table { .. } => Target::Cell {
            block,
            row: 0,
            column: 0,
        },
        kind if kind.text().is_some() => Target::Block(block),
        _ => return None,
    };
    let length = selection::text(paper, target).map_or(0, str::len);
    let offset = caret.unwrap_or(length).min(length);
    Some(Selection::caret(Position::new(target, offset)))
}

/// Whether a click on block `kind` writes in it, rather than selecting the block whole.
pub fn writes_in(kind: &BlockKind) -> bool {
    kind.text().is_some() || matches!(kind, BlockKind::Table { .. })
}

/// Puts block `kind` in the paper: over the empty or "/" block being written (`writing`), else after `selected`,
/// else at the end. A block that is not text is followed by an empty paragraph. Returns the block to write in next.
pub fn put(
    paper: &mut Paper,
    kind: BlockKind,
    writing: Option<BlockId>,
    selected: Option<BlockId>,
) -> BlockId {
    let over = writing.filter(|block| {
        paper
            .block(*block)
            .and_then(|b| b.kind.text())
            .is_some_and(|text| text.is_empty() || text.starts_with('/'))
    });
    let after = selected.or_else(|| paper.blocks.last().map(|b| b.id));
    let text = kind.is_text();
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
}

/// A footnote at `selection`, over the selected text or empty at the caret. With `from_slash`, the "/" and what was
/// typed after it named the item and are cleared first.
pub fn footnote(paper: &mut Paper, selection: &Selection, from_slash: bool) -> Option<Selection> {
    if !from_slash {
        return typing::insert_footnote(paper, selection);
    }
    let block = selection.focus.target.block();
    edit::set_text(paper, block, "");
    typing::insert_footnote(
        paper,
        &Selection::caret(Position::new(Target::Block(block), 0)),
    )
}

/// Where a footnote goes without a caret: at the end of the selected text block, else of the last one.
pub fn footnote_place(paper: &Paper, selected: Option<BlockId>) -> Option<Selection> {
    let block = selected
        .and_then(|id| paper.block(id))
        .filter(|b| b.kind.rich().is_some())
        .or_else(|| paper.blocks.iter().rev().find(|b| b.kind.rich().is_some()))?;
    let end = block.kind.text().map_or(0, str::len);
    Some(Selection::caret(Position::new(
        Target::Block(block.id),
        end,
    )))
}

/// Tab in a table cell that only moves to the next (or previous) cell: that cell's selection. `None` when Tab
/// changes the table (a new row past the last cell) or the caret is not in a table.
pub fn cell_step(paper: &Paper, selection: &Selection, back: bool) -> Option<Selection> {
    let block = paper.block(selection.focus.target.block())?;
    let mut scratch = vec![block.clone()];
    let next = typing::next_cell(&mut scratch, selection, back)?;
    (scratch.first() == Some(block)).then_some(next)
}

/// What was typed after a "/" that starts the caret's paragraph, while the menu it opens stays open: nothing typed
/// yet is an empty query, and a space closes it.
pub fn slash_query(paper: &Paper, selection: Option<Selection>) -> Option<String> {
    let selection = selection.filter(Selection::is_collapsed)?;
    let Target::Block(block) = selection.focus.target else {
        return None;
    };
    let BlockKind::Paragraph { text } = &paper.block(block)?.kind else {
        return None;
    };
    let query = text.text.strip_prefix('/')?;
    (!query.contains(char::is_whitespace)).then(|| query.to_string())
}

/// The number of words `selection` covers, as the status bar counts them.
pub fn selected_words(paper: &Paper, selection: &Selection) -> usize {
    if selection.is_collapsed() {
        return 0;
    }
    typing::selected_text(paper, selection)
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count()
}

/// A style the shortcuts give the text blocks of the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaperStyle {
    Paragraph,
    Heading(u8),
    Bullets,
    Numbers,
}

impl PaperStyle {
    pub fn kind(self) -> BlockKind {
        match self {
            PaperStyle::Paragraph => BlockKind::paragraph(""),
            PaperStyle::Heading(level) => BlockKind::heading(level, ""),
            PaperStyle::Bullets | PaperStyle::Numbers => BlockKind::ListItem {
                ordered: self == PaperStyle::Numbers,
                level: 0,
                text: RichText::new(""),
            },
        }
    }
}

/// The styles a text block can take, in the order the style menu lists them.
pub fn styles() -> Vec<(&'static str, BlockKind)> {
    let empty = || RichText::new("");
    let heading = |level| BlockKind::Heading {
        level,
        text: empty(),
    };
    let item = |ordered| BlockKind::ListItem {
        ordered,
        level: 0,
        text: empty(),
    };
    let callout = |tone| BlockKind::Callout {
        tone,
        text: empty(),
    };
    vec![
        (
            tr!("paper.style.paragraph"),
            BlockKind::Paragraph { text: empty() },
        ),
        (tr!("paper.style.heading1"), heading(1)),
        (tr!("paper.style.heading2"), heading(2)),
        (tr!("paper.style.heading3"), heading(3)),
        (tr!("paper.style.bullets"), item(false)),
        (tr!("paper.style.numbers"), item(true)),
        (tr!("paper.style.quote"), BlockKind::Quote { text: empty() }),
        (tr!("paper.style.callout_note"), callout(CalloutTone::Note)),
        (tr!("paper.style.callout_tip"), callout(CalloutTone::Tip)),
        (
            tr!("paper.style.callout_warning"),
            callout(CalloutTone::Warning),
        ),
        (
            tr!("paper.style.callout_danger"),
            callout(CalloutTone::Danger),
        ),
        (
            tr!("paper.style.code"),
            BlockKind::Code {
                lang: String::new(),
                text: String::new(),
            },
        ),
    ]
}

/// Whether `a` and `b` are the same style, whatever their text.
pub fn same_style(a: &BlockKind, b: &BlockKind) -> bool {
    match (a, b) {
        (BlockKind::Heading { level: x, .. }, BlockKind::Heading { level: y, .. }) => x == y,
        (BlockKind::ListItem { ordered: x, .. }, BlockKind::ListItem { ordered: y, .. }) => x == y,
        (BlockKind::Callout { tone: x, .. }, BlockKind::Callout { tone: y, .. }) => x == y,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

/// The name of the style of `kind` in the style menu; a paragraph's for a block no style names.
pub fn style_name(kind: Option<&BlockKind>) -> &'static str {
    kind.and_then(|kind| styles().into_iter().find(|(_, s)| same_style(s, kind)))
        .map_or(tr!("paper.style.paragraph"), |(name, _)| name)
}

/// The text colours offered, the automatic one first.
pub fn text_colors() -> [(&'static str, Option<Color>); 6] {
    [
        (tr!("paper.color.auto"), None),
        (tr!("paper.color.gray"), Some(Color(0x66, 0x66, 0x66, 255))),
        (tr!("paper.color.red"), Some(Color(0xC4, 0x1E, 0x3A, 255))),
        (tr!("paper.color.blue"), Some(Color(0x1D, 0x4E, 0xD8, 255))),
        (tr!("paper.color.green"), Some(Color(0x15, 0x80, 0x3D, 255))),
        (tr!("paper.color.amber"), Some(Color(0xB4, 0x53, 0x09, 255))),
    ]
}

/// The highlights offered, none first.
pub fn highlights() -> [(&'static str, Option<Color>); 6] {
    [
        (tr!("paper.color.none"), None),
        (
            tr!("paper.color.yellow"),
            Some(Color(0xFE, 0xF0, 0x8A, 255)),
        ),
        (tr!("paper.color.green"), Some(Color(0xBB, 0xF7, 0xD0, 255))),
        (tr!("paper.color.blue"), Some(Color(0xBF, 0xDB, 0xFE, 255))),
        (tr!("paper.color.pink"), Some(Color(0xFB, 0xCF, 0xE8, 255))),
        (tr!("paper.color.gray"), Some(Color(0xE5, 0xE5, 0xE5, 255))),
    ]
}

/// Something the "/" menu and the Insert menu put in the paper.
#[derive(Clone, Debug, PartialEq)]
pub enum SlashItem {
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
pub enum LiveBlock {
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

    /// The live block `kind` is, and the model it reads.
    pub fn of(kind: &BlockKind) -> Option<(LiveBlock, ModelId)> {
        match kind {
            BlockKind::Dictionary { model } => Some((LiveBlock::Dictionary, model.clone())),
            BlockKind::Ddl { model, .. } => Some((LiveBlock::Ddl, model.clone())),
            BlockKind::Check { model } => Some((LiveBlock::Check, model.clone())),
            BlockKind::Entities { model } => Some((LiveBlock::Entities, model.clone())),
            BlockKind::Adr => Some((LiveBlock::Decisions, ModelId::default())),
            _ => None,
        }
    }

    /// The block's name, as the Insert menu and the properties title it.
    pub fn title(self) -> &'static str {
        match self {
            LiveBlock::Dictionary => tr!("paper.insert.dictionary"),
            LiveBlock::Ddl => tr!("paper.insert.ddl"),
            LiveBlock::Check => tr!("paper.insert.check"),
            LiveBlock::Entities => tr!("paper.insert.entities"),
            LiveBlock::Decisions => tr!("paper.insert.decisions"),
        }
    }

    /// The model a new block reads, among `models` (id and kind): the active one when it is of a kind the block
    /// reads, else the first that is, else none.
    pub fn model_among(self, models: &[(ModelId, DiagramKind)], active: &ModelId) -> ModelId {
        let fits = |kind: &DiagramKind| self.reads().contains(kind);
        models
            .iter()
            .find(|(id, kind)| id == active && fits(kind))
            .or_else(|| models.iter().find(|(_, kind)| fits(kind)))
            .map(|(id, _)| id.clone())
            .unwrap_or_default()
    }
}

impl SlashItem {
    /// What the Insert menu offers, in groups: what comes from the project, text, and the page.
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
            SlashItem::Live(live) => live.title().into(),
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
pub fn filtered(items: Vec<SlashItem>, query: &str) -> Vec<SlashItem> {
    let query = query.to_lowercase();
    items
        .into_iter()
        .filter(|item| item.label().to_lowercase().contains(&query))
        .collect()
}

#[cfg(test)]
mod tests;
