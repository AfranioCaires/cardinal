//! Text editing at a [`Selection`], the way a word processor does it: typing and pasting over the selection,
//! Enter, Backspace and Delete across block edges, and styles and block kinds over a range that may span blocks
//! and table cells.
//!
//! Every edit returns the selection after it, or `None` when it changed nothing; an edit that returns `None` leaves
//! the list untouched.

use std::ops::Range;

use crate::model::{Flag, Mark, Note, RichText, NOTE_EDGE};

use super::edit;
use super::selection::{
    is_valid, next_grapheme, next_word_start, pieces, previous_grapheme, previous_word_start, text,
    Position, Selection, Target, Unit,
};
use super::{BlockId, BlockKind, BlockList};

/// Styles chosen at a caret with nothing selected, such as Ctrl+B before typing: the next typed text takes them.
/// The caller drops them once the caret moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingMarks {
    marks: Vec<Mark>,
}

impl PendingMarks {
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    pub fn clear(&mut self) {
        self.marks.clear();
    }

    /// Whether typed text would have `flag`, given whether the text at the caret has it.
    pub fn flag(&self, flag: Flag, at_caret: bool) -> bool {
        self.marks
            .iter()
            .rev()
            .find_map(|mark| match mark {
                Mark::Set(set, on) if *set == flag => Some(*on),
                _ => None,
            })
            .unwrap_or(at_caret)
    }

    /// Turns `flag` the other way for the next typed text, given whether the text at the caret has it.
    pub fn toggle(&mut self, flag: Flag, at_caret: bool) {
        let on = !self.flag(flag, at_caret);
        self.set(Mark::Set(flag, on));
    }

    /// Adds `mark`, replacing an earlier one of the same flag or color.
    pub fn set(&mut self, mark: Mark) {
        self.marks.retain(|kept| !same_slot(kept, &mark));
        self.marks.push(mark);
    }
}

fn same_slot(a: &Mark, b: &Mark) -> bool {
    match (a, b) {
        (Mark::Set(x, _), Mark::Set(y, _)) => x == y,
        (Mark::Color(_), Mark::Color(_)) | (Mark::Highlight(_), Mark::Highlight(_)) => true,
        _ => false,
    }
}

/// The text of a target, ready to change: code is plain, everything else is styled.
enum Slot<'a> {
    Plain(&'a mut String),
    Rich(&'a mut RichText),
}

fn slot(list: &mut impl BlockList, target: Target) -> Option<Slot<'_>> {
    let block = list.block_mut(target.block())?;
    match (target, &mut block.kind) {
        (Target::Block(_), BlockKind::Code { text, .. }) => Some(Slot::Plain(text)),
        (Target::Block(_), kind) => kind.rich_mut().map(Slot::Rich),
        (Target::Cell { row, column, .. }, BlockKind::Table { rows }) => {
            rows.get_mut(row)?.get_mut(column).map(Slot::Rich)
        }
        (Target::Cell { .. }, _) => None,
    }
}

/// Replaces the bytes `range` of `target` with `inserted`, which takes `marks` when the target is styled.
fn replace(
    list: &mut impl BlockList,
    target: Target,
    range: Range<usize>,
    inserted: &str,
    marks: &[Mark],
) -> bool {
    match slot(list, target) {
        Some(Slot::Plain(code)) => {
            let valid = range.start <= range.end
                && code.is_char_boundary(range.start)
                && code.is_char_boundary(range.end);
            if valid {
                code.replace_range(range, inserted);
            }
            valid
        }
        Some(Slot::Rich(rich)) => rich.replace(range, inserted, marks),
        None => false,
    }
}

fn kind_of(list: &impl BlockList, block: BlockId) -> Option<&BlockKind> {
    list.blocks()
        .iter()
        .find(|b| b.id == block)
        .map(|b| &b.kind)
}

/// Both ends of `selection` in reading order, when both name valid positions.
fn ordered(list: &impl BlockList, selection: &Selection) -> Option<(Position, Position)> {
    let (from, to) = selection.ordered(list)?;
    (is_valid(list, &from) && is_valid(list, &to)).then_some((from, to))
}

/// The styled text of `target`.
fn rich_of(list: &impl BlockList, target: Target) -> Option<&RichText> {
    match target {
        Target::Block(block) => kind_of(list, block)?.rich(),
        Target::Cell { block, row, column } => match kind_of(list, block)? {
            BlockKind::Table { rows } => rows.get(row)?.get(column),
            _ => None,
        },
    }
}

fn note_at(list: &impl BlockList, position: &Position) -> Option<Note> {
    rich_of(list, position.target)?.note_at(position.offset)
}

/// Puts a footnote on `selection`: the selected text becomes its body, or, at a caret, it starts empty with the
/// caret in it. `None` when the selection spans texts, reaches into another note or is in code.
pub fn insert_footnote(list: &mut impl BlockList, selection: &Selection) -> Option<Selection> {
    let (from, to) = ordered(list, selection)?;
    if from.target != to.target {
        return None;
    }
    let Some(Slot::Rich(rich)) = slot(list, from.target) else {
        return None;
    };
    let caret = rich.add_note(from.offset..to.offset)?;
    Some(Selection::caret(Position::new(from.target, caret)))
}

/// What deleting from the caret at `caret` to byte `to` removes once footnotes are minded: next to a note's number
/// the whole note goes, and a deletion never crosses a note's edge. `None` when it would only break a note.
fn spare_notes(rich: &RichText, caret: usize, to: usize) -> Option<Range<usize>> {
    let backward = to < caret;
    let mut range = caret.min(to)..caret.max(to);
    for note in rich.notes() {
        let number = if backward {
            note.full.end > note.body.end && caret == note.full.end
        } else {
            note.full.start < note.body.start && caret == note.full.start
        };
        if number {
            return Some(note.full);
        }
        if note.body.start <= caret && caret <= note.body.end {
            let edge = if backward {
                note.body.start
            } else {
                note.body.end
            };
            if caret == edge {
                return note.body.is_empty().then_some(note.full);
            }
            range.start = range.start.max(note.body.start);
            range.end = range.end.min(note.body.end);
        } else if backward && note.full.end <= caret {
            range.start = range.start.max(note.full.end);
        } else if !backward && note.full.start >= caret {
            range.end = range.end.min(note.full.start);
        }
    }
    Some(range)
}

/// Removes the text between `from` and `to`, which come in reading order and are valid. Blocks wholly between them
/// go, tables they end in keep their cells and lose only the covered text, and two text blocks at the ends join.
fn delete_between(list: &mut impl BlockList, from: &Position, to: &Position) {
    if from.target == to.target {
        replace(list, from.target, from.offset..to.offset, "", &[]);
        return;
    }
    let (from_block, to_block) = (from.target.block(), to.target.block());
    let between: Vec<BlockId> = match (list.index_of(from_block), list.index_of(to_block)) {
        (Some(first), Some(last)) => list
            .blocks()
            .get(first + 1..last)
            .unwrap_or_default()
            .iter()
            .map(|b| b.id)
            .collect(),
        _ => Vec::new(),
    };
    for (target, range) in pieces(list, from, to) {
        if !between.contains(&target.block()) {
            replace(list, target, range, "", &[]);
        }
    }
    list.blocks_mut().retain(|b| !between.contains(&b.id));
    if let (Target::Block(_), Target::Block(_)) = (from.target, to.target) {
        edit::merge_with_previous(list, to_block);
    }
}

/// Removes what `selection` covers and returns the caret where it started; `None` when nothing is selected.
pub fn delete_selection(list: &mut impl BlockList, selection: &Selection) -> Option<Selection> {
    if selection.is_collapsed() {
        return None;
    }
    let (from, to) = ordered(list, selection)?;
    delete_between(list, &from, &to);
    Some(Selection::caret(from))
}

/// Types or pastes `inserted` over `selection`. The new text takes the look of what it replaces, or of the text
/// before the caret, plus `marks`. Line breaks start new blocks, as Enter does, except in code blocks and table
/// cells, which keep them in their text.
pub fn insert(
    list: &mut impl BlockList,
    selection: &Selection,
    inserted: &str,
    marks: &[Mark],
) -> Option<Selection> {
    let (from, to) = ordered(list, selection)?;
    let inserted = inserted.replace("\r\n", "\n").replace('\r', "\n");
    if inserted.is_empty() && from == to {
        return None;
    }
    // A note is one paragraph.
    let inserted = match note_at(list, &from) {
        Some(_) => inserted.replace('\n', " "),
        None => inserted,
    };
    let end = if from.target == to.target {
        to.offset
    } else {
        delete_between(list, &from, &to);
        from.offset
    };
    Some(Selection::caret(insert_at(
        list, from, end, &inserted, marks,
    )))
}

/// Puts `inserted` in place of the bytes from the valid position `at` to `end` of the same text and returns the
/// caret after it.
fn insert_at(
    list: &mut impl BlockList,
    at: Position,
    end: usize,
    inserted: &str,
    marks: &[Mark],
) -> Position {
    let keeps_breaks = match at.target {
        Target::Cell { .. } => true,
        Target::Block(block) => matches!(kind_of(list, block), Some(BlockKind::Code { .. })),
    };
    if keeps_breaks || !inserted.contains('\n') {
        replace(list, at.target, at.offset..end, inserted, marks);
        return Position::new(at.target, at.offset + inserted.len());
    }
    let mut caret = at;
    let mut end = end;
    for (i, line) in inserted.split('\n').enumerate() {
        if i > 0 {
            let Some(next) = edit::split(list, caret.target.block(), caret.offset) else {
                break;
            };
            caret = Position::new(Target::Block(next), 0);
            end = 0;
        }
        replace(list, caret.target, caret.offset..end, line, marks);
        caret.offset += line.len();
    }
    caret
}

/// Enter over `selection`. A text block splits at the caret: the rest of a heading split at its end becomes a
/// paragraph, a heading split before its end stays a heading, and list items and quotes go on as themselves. An
/// empty list item steps out one level, and at the outermost level, like an empty quote, becomes a paragraph. Code
/// blocks and table cells take a line break.
pub fn enter(list: &mut impl BlockList, selection: &Selection) -> Option<Selection> {
    let (from, to) = ordered(list, selection)?;
    delete_between(list, &from, &to);
    // Enter leaves a note, which is one paragraph.
    if let Some(note) = note_at(list, &from) {
        return Some(Selection::caret(Position::new(from.target, note.full.end)));
    }
    let Target::Block(block) = from.target else {
        return Some(Selection::caret(insert_at(
            list,
            from,
            from.offset,
            "\n",
            &[],
        )));
    };
    let kind = kind_of(list, block)?.clone();
    let empty = kind.text().is_some_and(str::is_empty);
    match kind {
        BlockKind::Code { .. } => Some(Selection::caret(insert_at(
            list,
            from,
            from.offset,
            "\n",
            &[],
        ))),
        BlockKind::ListItem {
            ordered,
            level,
            text,
        } if empty => {
            let kind = match level.checked_sub(1) {
                Some(level) => BlockKind::ListItem {
                    ordered,
                    level,
                    text,
                },
                None => BlockKind::Paragraph { text },
            };
            list.block_mut(block)?.kind = kind;
            Some(Selection::caret(from))
        }
        BlockKind::Quote { text } | BlockKind::Callout { text, .. } if empty => {
            list.block_mut(block)?.kind = BlockKind::Paragraph { text };
            Some(Selection::caret(from))
        }
        kind => {
            let next = edit::split(list, block, from.offset)?;
            let at_end = kind.text().is_some_and(|text| from.offset == text.len());
            if let (BlockKind::Heading { level, .. }, false) = (&kind, at_end) {
                edit::set_kind(list, next, BlockKind::heading(*level, ""));
            }
            Some(Selection::caret(Position::new(Target::Block(next), 0)))
        }
    }
}

/// Backspace over `selection`: deletes the selection, or one `unit` before the caret. At the start of a list item,
/// a quote or a callout it turns the block into a paragraph; at the start of another block it joins the block onto the text
/// block before it, or removes a divider or page break there. It does nothing at the start of a table cell, or
/// after an image, diagram, table or other block that is not text.
pub fn delete_backward(
    list: &mut impl BlockList,
    selection: &Selection,
    unit: Unit,
) -> Option<Selection> {
    if !selection.is_collapsed() {
        return delete_selection(list, selection);
    }
    let caret = selection.focus;
    let content = text(list, caret.target).filter(|t| t.is_char_boundary(caret.offset))?;
    if caret.offset > 0 {
        let start = match unit {
            Unit::Character => previous_grapheme(content, caret.offset),
            Unit::Word => previous_word_start(content, caret.offset),
        };
        let range = match rich_of(list, caret.target) {
            Some(rich) => spare_notes(rich, caret.offset, start)?,
            None => start..caret.offset,
        };
        let start = range.start;
        replace(list, caret.target, range, "", &[]);
        return Some(Selection::caret(Position::new(caret.target, start)));
    }
    let Target::Block(block) = caret.target else {
        return None;
    };
    if let Some(
        BlockKind::ListItem { text, .. }
        | BlockKind::Quote { text }
        | BlockKind::Callout { text, .. },
    ) = kind_of(list, block)
    {
        let paragraph = BlockKind::Paragraph { text: text.clone() };
        list.block_mut(block)?.kind = paragraph;
        return Some(Selection::caret(caret));
    }
    let index = list.index_of(block)?;
    let previous = list.blocks().get(index.checked_sub(1)?)?;
    match &previous.kind {
        BlockKind::Divider | BlockKind::PageBreak => {
            let previous = previous.id;
            edit::remove_block(list, previous);
            Some(Selection::caret(caret))
        }
        kind if kind.is_text() => {
            let (joined, offset) = edit::merge_with_previous(list, block)?;
            Some(Selection::caret(Position::new(
                Target::Block(joined),
                offset,
            )))
        }
        _ => None,
    }
}

/// Delete over `selection`: deletes the selection, or one `unit` after the caret. At the end of a block it pulls
/// the next text block onto it, or removes a divider or page break after it; at the end of a table cell, or before
/// a block that is not text, it does nothing.
pub fn delete_forward(
    list: &mut impl BlockList,
    selection: &Selection,
    unit: Unit,
) -> Option<Selection> {
    if !selection.is_collapsed() {
        return delete_selection(list, selection);
    }
    let caret = selection.focus;
    let content = text(list, caret.target).filter(|t| t.is_char_boundary(caret.offset))?;
    if caret.offset < content.len() {
        let end = match unit {
            Unit::Character => next_grapheme(content, caret.offset),
            Unit::Word => next_word_start(content, caret.offset),
        };
        let range = match rich_of(list, caret.target) {
            Some(rich) => spare_notes(rich, caret.offset, end)?,
            None => caret.offset..end,
        };
        let start = range.start;
        replace(list, caret.target, range, "", &[]);
        return Some(Selection::caret(Position::new(caret.target, start)));
    }
    let Target::Block(block) = caret.target else {
        return None;
    };
    let index = list.index_of(block)?;
    let next = list.blocks().get(index + 1)?;
    let next_id = next.id;
    match &next.kind {
        BlockKind::Divider | BlockKind::PageBreak => {
            edit::remove_block(list, next_id);
            Some(Selection::caret(caret))
        }
        kind if kind.is_text() => {
            edit::merge_with_previous(list, next_id)?;
            Some(Selection::caret(caret))
        }
        _ => None,
    }
}

/// Applies `mark` to the styled text `selection` covers, across blocks and cells; code keeps no styles.
pub fn apply_mark(
    list: &mut impl BlockList,
    selection: &Selection,
    mark: Mark,
) -> Option<Selection> {
    if selection.is_collapsed() {
        return None;
    }
    let (from, to) = ordered(list, selection)?;
    let mut changed = false;
    for (target, range) in pieces(list, &from, &to) {
        if range.is_empty() {
            continue;
        }
        if let Some(Slot::Rich(rich)) = slot(list, target) {
            let before = rich.spans.clone();
            rich.mark(range, mark);
            changed |= rich.spans != before;
        }
    }
    changed.then_some(*selection)
}

/// Whether all the styled text `selection` covers has `flag`; at a caret, whether the text before it has it, which
/// is what typing would continue.
pub fn has_flag(list: &impl BlockList, selection: &Selection, flag: Flag) -> bool {
    let Some((from, to)) = ordered(list, selection) else {
        return false;
    };
    let rich = |target: Target| rich_of(list, target);
    if from == to {
        return rich(from.target).is_some_and(|r| r.has(from.offset..from.offset, flag, false));
    }
    let mut styled = pieces(list, &from, &to)
        .into_iter()
        .filter(|(_, range)| !range.is_empty())
        .filter_map(|(target, range)| Some((rich(target)?, range)))
        .peekable();
    styled.peek().is_some() && styled.all(|(r, range)| r.has(range, flag, false))
}

/// Ctrl+B, Ctrl+I, Ctrl+U over a range: turns `flag` off when all the covered text has it, on otherwise. At a caret
/// it changes nothing; the caller toggles its [`PendingMarks`] instead.
pub fn toggle_flag(
    list: &mut impl BlockList,
    selection: &Selection,
    flag: Flag,
) -> Option<Selection> {
    let on = !has_flag(list, selection, flag);
    apply_mark(list, selection, Mark::Set(flag, on))
}

/// The text blocks `selection` touches, in reading order; table cells are left out.
pub fn blocks_in(list: &impl BlockList, selection: &Selection) -> Vec<BlockId> {
    let Some((from, to)) = ordered(list, selection) else {
        return Vec::new();
    };
    pieces(list, &from, &to)
        .into_iter()
        .filter_map(|(target, _)| match target {
            Target::Block(block) => Some(block),
            Target::Cell { .. } => None,
        })
        .collect()
}

/// Turns every text block `selection` touches into `kind`, such as a heading, a list item or a quote, keeping
/// their text. A list item turned into another kind of list item keeps its level.
pub fn set_kind_in(
    list: &mut impl BlockList,
    selection: &Selection,
    kind: &BlockKind,
) -> Option<Selection> {
    if !kind.is_text() {
        return None;
    }
    let mut changed = false;
    for block in blocks_in(list, selection) {
        let Some(current) = kind_of(list, block) else {
            continue;
        };
        let wanted = match (current, kind) {
            (BlockKind::ListItem { level, .. }, BlockKind::ListItem { ordered, text, .. }) => {
                BlockKind::ListItem {
                    ordered: *ordered,
                    level: *level,
                    text: text.clone(),
                }
            }
            _ => kind.clone(),
        };
        let before = current.clone();
        edit::set_kind(list, block, wanted);
        changed |= kind_of(list, block) != Some(&before);
    }
    changed.then_some(*selection)
}

/// After typing a space, turns a paragraph whose text up to the caret is a Markdown marker (`# `, `- `, `1. `,
/// `> `…) into what it means, even with text after the caret, and returns the caret at the start of what is left.
pub fn autoformat_at(list: &mut impl BlockList, selection: &Selection) -> Option<Selection> {
    if !selection.is_collapsed() {
        return None;
    }
    let caret = selection.focus;
    let Target::Block(block) = caret.target else {
        return None;
    };
    let BlockKind::Paragraph { text } = kind_of(list, block)? else {
        return None;
    };
    let (marker, _) = edit::markdown_marker(&text.text)?;
    if marker != caret.offset || !edit::autoformat(list, block) {
        return None;
    }
    Some(Selection::caret(Position::new(caret.target, 0)))
}

/// The plain text `selection` covers, for the clipboard: blocks end in a line break, cells of one row are joined by
/// tabs. Blocks that are not text leave nothing.
pub fn selected_text(list: &impl BlockList, selection: &Selection) -> String {
    let Some((from, to)) = ordered(list, selection) else {
        return String::new();
    };
    let mut out = String::new();
    let mut previous: Option<Target> = None;
    for (target, range) in pieces(list, &from, &to) {
        if let Some(previous) = previous {
            out.push(separator(previous, target));
        }
        out.push_str(
            text(list, target)
                .and_then(|t| t.get(range))
                .unwrap_or_default(),
        );
        previous = Some(target);
    }
    out.replace(NOTE_EDGE, "")
}

fn separator(previous: Target, next: Target) -> char {
    match (previous, next) {
        (
            Target::Cell {
                block: a, row: x, ..
            },
            Target::Cell {
                block: b, row: y, ..
            },
        ) if a == b && x == y => '\t',
        _ => '\n',
    }
}

/// Pastes `blocks`, text kinds such as [`super::html::from_html`] reads, over `selection`, keeping their styles. The
/// first one's text goes in at the caret and takes the block's kind, unless the caret stood in an empty paragraph;
/// each next one starts a block of its own kind, and the text after the caret ends the last one. In a table cell or
/// a code block only the text goes in, one line per block.
pub fn insert_blocks(
    list: &mut impl BlockList,
    selection: &Selection,
    blocks: &[BlockKind],
) -> Option<Selection> {
    let texts: Vec<&str> = blocks.iter().filter_map(BlockKind::text).collect();
    let (from, _) = ordered(list, selection)?;
    let plain_only = match from.target {
        Target::Cell { .. } => true,
        Target::Block(block) => matches!(kind_of(list, block), Some(BlockKind::Code { .. })),
    } || note_at(list, &from).is_some();
    if plain_only || texts.len() != blocks.len() {
        return insert(list, selection, &texts.join("\n"), &[]);
    }
    let first = from.target.block();
    let was_empty_paragraph = matches!(
        kind_of(list, first),
        Some(BlockKind::Paragraph { text }) if text.text.is_empty()
    );
    let after = insert(list, selection, &texts.join("\n"), &[])?;
    let start = list.index_of(first)?;
    for (i, kind) in blocks.iter().enumerate() {
        let Some(id) = list.blocks().get(start + i).map(|b| b.id) else {
            break;
        };
        if i > 0 || was_empty_paragraph {
            edit::set_kind(list, id, kind.clone());
        }
        let offset = if i == 0 { from.offset } else { 0 };
        let (Some(source), Some(target)) = (
            kind.rich(),
            list.block_mut(id).and_then(|b| b.kind.rich_mut()),
        ) else {
            continue;
        };
        let length = source.text.len();
        target.clear(offset..offset + length);
        for span in source.spans_for(&source.text) {
            let range = offset + span.start..offset + span.end;
            let marks = [
                span.bold.map(|on| Mark::Set(Flag::Bold, on)),
                span.italic.map(|on| Mark::Set(Flag::Italic, on)),
                span.underline.map(|on| Mark::Set(Flag::Underline, on)),
                span.strike.map(|on| Mark::Set(Flag::Strike, on)),
                span.color.map(|color| Mark::Color(Some(color))),
                span.highlight.map(|color| Mark::Highlight(Some(color))),
                span.note.then_some(Mark::Note(true)),
            ];
            for mark in marks.into_iter().flatten() {
                target.mark(range.clone(), mark);
            }
        }
    }
    Some(after)
}

/// How deep a list item can be nested, as the layout draws it.
pub const MAX_LIST_LEVEL: u8 = 8;

/// Tab (or Shift+Tab, with `outdent`) over list items: every list item `selection` touches goes one level deeper
/// (or shallower), as in word processors. `None` when no item could move.
pub fn indent(
    list: &mut impl BlockList,
    selection: &Selection,
    outdent: bool,
) -> Option<Selection> {
    let mut changed = false;
    for block in blocks_in(list, selection) {
        let Some(BlockKind::ListItem { level, .. }) = list.block_mut(block).map(|b| &mut b.kind)
        else {
            continue;
        };
        let wanted = if outdent {
            level.saturating_sub(1)
        } else {
            level.saturating_add(1).min(MAX_LIST_LEVEL)
        };
        changed |= wanted != *level;
        *level = wanted;
    }
    changed.then_some(*selection)
}

/// Tab (or Shift+Tab, with `back`) in a table cell: selects the whole text of the next (or previous) cell, row by
/// row. Tab in the last cell adds a row of empty cells and goes to its first one. `None` outside a table, and for
/// Shift+Tab in the first cell.
pub fn next_cell(
    list: &mut impl BlockList,
    selection: &Selection,
    back: bool,
) -> Option<Selection> {
    let Target::Cell { block, row, column } = selection.focus.target else {
        return None;
    };
    let Some(BlockKind::Table { rows }) = list.block_mut(block).map(|b| &mut b.kind) else {
        return None;
    };
    let width = |row: usize| rows.get(row).map_or(0, Vec::len);
    let (row, column) = if back {
        match (row, column) {
            (0, 0) => return None,
            (row, 0) => (row - 1, width(row - 1).checked_sub(1)?),
            (row, column) => (row, column - 1),
        }
    } else if column + 1 < width(row) {
        (row, column + 1)
    } else if row + 1 < rows.len() {
        (row + 1, 0)
    } else {
        let columns = width(row).max(1);
        rows.push(vec![RichText::new(""); columns]);
        (row + 1, 0)
    };
    let length = rows.get(row)?.get(column)?.text.len();
    let target = Target::Cell { block, row, column };
    Some(Selection::new(
        Position::new(target, 0),
        Position::new(target, length),
    ))
}

#[cfg(test)]
mod tests;
