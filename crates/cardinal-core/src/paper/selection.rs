//! Where the caret is in a list of blocks and what is selected: a position is a text block or a table cell and a
//! byte offset into its text, and a selection runs from an anchor to a focus in reading order, across blocks and
//! cells. Caret steps follow grapheme clusters and words follow Unicode word boundaries (UAX #29), so an accent, an
//! emoji or a flag moves and deletes as one character.

use std::cmp::Ordering;
use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use crate::model::RichText;

use super::{BlockId, BlockKind, BlockList};

/// Text the caret can stand in: a text block (heading, paragraph, list item, quote, code) or a cell of a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Block(BlockId),
    Cell {
        block: BlockId,
        row: usize,
        column: usize,
    },
}

impl Target {
    /// The block that holds this text.
    pub fn block(&self) -> BlockId {
        match self {
            Target::Block(block) | Target::Cell { block, .. } => *block,
        }
    }
}

/// A caret position: byte `offset` into the text of `target`, on a character boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Position {
    pub target: Target,
    pub offset: usize,
}

impl Position {
    pub fn new(target: Target, offset: usize) -> Self {
        Self { target, offset }
    }
}

/// What is selected: everything between `anchor`, where the selection started, and `focus`, where the caret is.
/// Either may come first in reading order; both equal is a plain caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Selection {
    pub anchor: Position,
    pub focus: Position,
}

impl Selection {
    /// A caret at `position` with nothing selected.
    pub fn caret(position: Position) -> Self {
        Self {
            anchor: position,
            focus: position,
        }
    }

    /// From `anchor` to `focus`.
    pub fn new(anchor: Position, focus: Position) -> Self {
        Self { anchor, focus }
    }

    pub fn is_collapsed(&self) -> bool {
        self.anchor == self.focus
    }

    /// The same anchor with the focus moved to `focus`, as Shift with a move or a drag does.
    pub fn extended_to(&self, focus: Position) -> Self {
        Self {
            anchor: self.anchor,
            focus,
        }
    }

    /// The start and end of the selection in reading order, or `None` when either end is not in `list`.
    pub fn ordered(&self, list: &impl BlockList) -> Option<(Position, Position)> {
        match compare(list, &self.anchor, &self.focus)? {
            Ordering::Greater => Some((self.focus, self.anchor)),
            _ => Some((self.anchor, self.focus)),
        }
    }

    /// This selection with each end pulled onto the text it names, or `None` when an end's text is gone, such as
    /// after its block was removed.
    pub fn clamped(&self, list: &impl BlockList) -> Option<Self> {
        Some(Self {
            anchor: clamp(list, &self.anchor)?,
            focus: clamp(list, &self.focus)?,
        })
    }
}

/// The text of `target`, or `None` when it is not a text block or a cell of `list`.
pub fn text(list: &impl BlockList, target: Target) -> Option<&str> {
    match target {
        Target::Block(id) => list.blocks().iter().find(|b| b.id == id)?.kind.text(),
        Target::Cell { block, row, column } => Some(cell(list, block, row, column)?.text.as_str()),
    }
}

fn cell(list: &impl BlockList, block: BlockId, row: usize, column: usize) -> Option<&RichText> {
    let BlockKind::Table { rows } = &list.blocks().iter().find(|b| b.id == block)?.kind else {
        return None;
    };
    rows.get(row)?.get(column)
}

/// The places the caret can stand in, in reading order: text blocks, and the cells of tables row by row.
pub fn targets(list: &impl BlockList) -> Vec<Target> {
    list.blocks()
        .iter()
        .flat_map(|block| block_targets(block.id, &block.kind))
        .collect()
}

fn block_targets(id: BlockId, kind: &BlockKind) -> Vec<Target> {
    match kind {
        BlockKind::Table { rows } => rows
            .iter()
            .enumerate()
            .flat_map(|(row, cells)| {
                (0..cells.len()).map(move |column| Target::Cell {
                    block: id,
                    row,
                    column,
                })
            })
            .collect(),
        kind if kind.is_text() => vec![Target::Block(id)],
        _ => Vec::new(),
    }
}

/// Where `target` falls in reading order: its block's index, then its row and column.
fn rank(list: &impl BlockList, target: Target) -> Option<(usize, usize, usize)> {
    let index = list.index_of(target.block())?;
    text(list, target)?;
    Some(match target {
        Target::Block(_) => (index, 0, 0),
        Target::Cell { row, column, .. } => (index, row, column),
    })
}

/// Which of two positions comes first in reading order, or `None` when either is not in `list`.
pub fn compare(list: &impl BlockList, a: &Position, b: &Position) -> Option<Ordering> {
    let order = rank(list, a.target)?.cmp(&rank(list, b.target)?);
    Some(order.then(a.offset.cmp(&b.offset)))
}

/// Whether `position` names text of `list` at a character boundary.
pub fn is_valid(list: &impl BlockList, position: &Position) -> bool {
    text(list, position.target).is_some_and(|text| text.is_char_boundary(position.offset))
}

/// `position` pulled back onto its text: past the end goes to the end, inside a character to its start.
pub fn clamp(list: &impl BlockList, position: &Position) -> Option<Position> {
    let text = text(list, position.target)?;
    let mut offset = position.offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    Some(Position::new(position.target, offset))
}

/// The start of the first text of `list`, where Ctrl+Home goes.
pub fn start(list: &impl BlockList) -> Option<Position> {
    targets(list)
        .first()
        .map(|target| Position::new(*target, 0))
}

/// The end of the last text of `list`, where Ctrl+End goes.
pub fn end(list: &impl BlockList) -> Option<Position> {
    let target = *targets(list).last()?;
    Some(Position::new(target, text(list, target)?.len()))
}

/// Everything from the start of the first text to the end of the last, as Ctrl+A selects.
pub fn select_all(list: &impl BlockList) -> Option<Selection> {
    Some(Selection::new(start(list)?, end(list)?))
}

/// The whole text of `target`, as Ctrl+A selects inside a table cell.
pub fn select_target(list: &impl BlockList, target: Target) -> Option<Selection> {
    let len = text(list, target)?.len();
    Some(Selection::new(
        Position::new(target, 0),
        Position::new(target, len),
    ))
}

/// The word under `position`, as a double click selects.
pub fn word_at(list: &impl BlockList, position: &Position) -> Option<Selection> {
    let range = word_range(text(list, position.target)?, position.offset);
    Some(span(position.target, range))
}

/// The paragraph under `position`, as a triple click selects: the whole text, or one line of a code block or a
/// cell that holds line breaks.
pub fn paragraph_at(list: &impl BlockList, position: &Position) -> Option<Selection> {
    let range = line_range(text(list, position.target)?, position.offset);
    Some(span(position.target, range))
}

fn span(target: Target, range: Range<usize>) -> Selection {
    Selection::new(
        Position::new(target, range.start),
        Position::new(target, range.end),
    )
}

/// How far a caret step or a delete goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// One character as the reader sees it (a grapheme cluster): Left, Right, Backspace, Delete.
    Character,
    /// To a word boundary: Ctrl+Left, Ctrl+Right, Ctrl+Backspace, Ctrl+Delete.
    Word,
}

/// Moves `position` one `unit` forward or back. At the edge of a text it goes on to the edge of the next or
/// previous one in reading order; at the edges of the document it stays.
pub fn step(list: &impl BlockList, position: &Position, unit: Unit, forward: bool) -> Position {
    let Some(content) = text(list, position.target) else {
        return *position;
    };
    let offset = match (unit, forward) {
        (Unit::Character, true) => next_grapheme(content, position.offset),
        (Unit::Character, false) => previous_grapheme(content, position.offset),
        (Unit::Word, true) => next_word_start(content, position.offset),
        (Unit::Word, false) => previous_word_start(content, position.offset),
    };
    if offset != position.offset {
        return Position::new(position.target, offset);
    }
    neighbor(list, position.target, forward).unwrap_or(*position)
}

/// The edge of the text after (or before) `target` that a caret crossing over lands on.
fn neighbor(list: &impl BlockList, target: Target, forward: bool) -> Option<Position> {
    let all = targets(list);
    let index = all.iter().position(|t| *t == target)?;
    let next = if forward {
        *all.get(index + 1)?
    } else {
        *all.get(index.checked_sub(1)?)?
    };
    let offset = if forward { 0 } else { text(list, next)?.len() };
    Some(Position::new(next, offset))
}

/// The byte offset after the grapheme cluster that starts at (or holds) `offset`.
pub fn next_grapheme(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .map(|(start, grapheme)| start + grapheme.len())
        .find(|end| *end > offset)
        .unwrap_or(text.len())
}

/// The byte offset where the grapheme cluster before `offset` starts.
pub fn previous_grapheme(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .map(|(start, _)| start)
        .take_while(|start| *start < offset)
        .last()
        .unwrap_or(0)
}

/// Unicode word segments of `text` with their byte ranges and whether they are only white space.
fn segments(text: &str) -> impl Iterator<Item = (Range<usize>, bool)> + '_ {
    text.split_word_bound_indices().map(|(start, segment)| {
        (
            start..start + segment.len(),
            segment.chars().all(char::is_whitespace),
        )
    })
}

/// Where Ctrl+Left goes: the start of the word (or run of punctuation) before `offset`, skipping white space.
pub fn previous_word_start(text: &str, offset: usize) -> usize {
    segments(text)
        .filter(|(range, blank)| !blank && range.start < offset)
        .map(|(range, _)| range.start)
        .last()
        .unwrap_or(0)
}

/// Where Ctrl+Right goes on Windows and Linux: the start of the next word after `offset`, past the white space
/// that follows the current one, or the end of the text.
pub fn next_word_start(text: &str, offset: usize) -> usize {
    segments(text)
        .filter(|(range, blank)| !blank && range.start > offset)
        .map(|(range, _)| range.start)
        .next()
        .unwrap_or(text.len())
}

/// Where Option+Right goes on macOS: the end of the word that holds or follows `offset`.
pub fn next_word_end(text: &str, offset: usize) -> usize {
    segments(text)
        .filter(|(range, blank)| !blank && range.end > offset)
        .map(|(range, _)| range.end)
        .next()
        .unwrap_or(text.len())
}

/// The word segment a double click at `offset` selects: the one after the caret, or the one before it when the
/// caret ends a word and white space or the end of the text follows. A run of spaces is a segment of its own.
pub fn word_range(text: &str, offset: usize) -> Range<usize> {
    let all: Vec<(Range<usize>, bool)> = segments(text).collect();
    let after = all.iter().find(|(range, _)| range.contains(&offset));
    let before = all.iter().find(|(range, _)| range.end == offset);
    match (before, after) {
        (Some((range, false)), None | Some((_, true))) => range.clone(),
        (_, Some((range, _))) => range.clone(),
        (Some((range, _)), None) => range.clone(),
        (None, None) => offset..offset,
    }
}

/// The line that holds `offset`, without its line break: the whole text when it has none.
pub fn line_range(text: &str, offset: usize) -> Range<usize> {
    let offset = offset.min(text.len());
    let start = text
        .get(..offset)
        .and_then(|head| head.rfind('\n'))
        .map_or(0, |i| i + 1);
    let end = text
        .get(offset..)
        .and_then(|tail| tail.find('\n'))
        .map_or(text.len(), |i| offset + i);
    start..end
}

/// The targets from `from` to `to`, both included, in reading order.
fn targets_between(list: &impl BlockList, from: Target, to: Target) -> Vec<Target> {
    let all = targets(list);
    let (Some(first), Some(last)) = (
        all.iter().position(|t| *t == from),
        all.iter().position(|t| *t == to),
    ) else {
        return Vec::new();
    };
    all.get(first..=last)
        .map(<[Target]>::to_vec)
        .unwrap_or_default()
}

/// Each text from `from` (first in reading order) to `to` with the byte range of it that lies between them: what a
/// selection covers, text by text.
pub fn pieces(
    list: &impl BlockList,
    from: &Position,
    to: &Position,
) -> Vec<(Target, Range<usize>)> {
    targets_between(list, from.target, to.target)
        .into_iter()
        .filter_map(|target| {
            let len = text(list, target)?.len();
            let start = if target == from.target {
                from.offset
            } else {
                0
            };
            let end = if target == to.target { to.offset } else { len };
            Some((target, start..end.max(start)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paper::{Block, Paper};
    use crate::project::ModelId;

    fn paper(kinds: Vec<BlockKind>) -> Paper {
        let mut paper = Paper::new(ModelId("m1".into()), "doc");
        for kind in kinds {
            paper.push(kind);
        }
        paper
    }

    fn table(rows: &[&[&str]]) -> BlockKind {
        BlockKind::Table {
            rows: rows
                .iter()
                .map(|row| row.iter().map(|cell| RichText::new(cell)).collect())
                .collect(),
        }
    }

    fn at(block: u32, offset: usize) -> Position {
        Position::new(Target::Block(BlockId(block)), offset)
    }

    fn in_cell(block: u32, row: usize, column: usize, offset: usize) -> Position {
        Position::new(
            Target::Cell {
                block: BlockId(block),
                row,
                column,
            },
            offset,
        )
    }

    #[test]
    fn targets_skip_blocks_without_text_and_walk_table_cells_row_by_row() {
        let paper = paper(vec![
            BlockKind::paragraph("a"),
            BlockKind::Divider,
            table(&[&["x", "y"], &["z"]]),
            BlockKind::Code {
                lang: String::new(),
                text: "c".into(),
            },
        ]);
        assert_eq!(
            targets(&paper),
            vec![
                Target::Block(BlockId(1)),
                in_cell(3, 0, 0, 0).target,
                in_cell(3, 0, 1, 0).target,
                in_cell(3, 1, 0, 0).target,
                Target::Block(BlockId(4)),
            ]
        );
    }

    #[test]
    fn a_selection_orders_its_ends_in_reading_order() {
        let paper = paper(vec![
            BlockKind::paragraph("one"),
            table(&[&["a", "b"]]),
            BlockKind::paragraph("two"),
        ]);
        let backwards = Selection::new(at(3, 1), in_cell(2, 0, 1, 0));
        assert_eq!(
            backwards.ordered(&paper),
            Some((in_cell(2, 0, 1, 0), at(3, 1)))
        );
        let inside = Selection::new(at(1, 2), at(1, 1));
        assert_eq!(inside.ordered(&paper), Some((at(1, 1), at(1, 2))));
        assert_eq!(Selection::caret(at(9, 0)).ordered(&paper), None);
    }

    #[test]
    fn character_steps_cross_blocks_and_skip_blocks_without_text() {
        let paper = paper(vec![
            BlockKind::paragraph("ab"),
            BlockKind::Divider,
            BlockKind::paragraph("c"),
        ]);
        assert_eq!(step(&paper, &at(1, 1), Unit::Character, true), at(1, 2));
        assert_eq!(step(&paper, &at(1, 2), Unit::Character, true), at(3, 0));
        assert_eq!(step(&paper, &at(3, 0), Unit::Character, false), at(1, 2));
        assert_eq!(step(&paper, &at(3, 1), Unit::Character, true), at(3, 1));
        assert_eq!(step(&paper, &at(1, 0), Unit::Character, false), at(1, 0));
    }

    #[test]
    fn character_steps_move_over_accents_and_emoji_as_one() {
        let text = "çã👨‍👩‍👧🇧🇷e\u{301}";
        let mut offsets = vec![0];
        while let Some(&last) = offsets.last() {
            let next = next_grapheme(text, last);
            if next == last {
                break;
            }
            offsets.push(next);
        }
        let family = "👨‍👩‍👧".len();
        let flag = "🇧🇷".len();
        assert_eq!(
            offsets,
            vec![0, 2, 4, 4 + family, 4 + family + flag, text.len()]
        );
        assert_eq!(previous_grapheme(text, text.len()), 4 + family + flag);
        assert_eq!(previous_grapheme(text, 4 + family), 4);
        assert_eq!(previous_grapheme(text, 0), 0);
    }

    #[test]
    fn character_steps_walk_through_table_cells() {
        let paper = paper(vec![table(&[&["a", "b"], &["c", ""]])]);
        assert_eq!(
            step(&paper, &in_cell(1, 0, 0, 1), Unit::Character, true),
            in_cell(1, 0, 1, 0)
        );
        assert_eq!(
            step(&paper, &in_cell(1, 0, 1, 1), Unit::Character, true),
            in_cell(1, 1, 0, 0)
        );
        assert_eq!(
            step(&paper, &in_cell(1, 1, 1, 0), Unit::Character, false),
            in_cell(1, 1, 0, 1)
        );
    }

    #[test]
    fn word_steps_stop_at_word_starts_and_treat_punctuation_as_a_word() {
        let text = "Olá, mundo  café";
        assert_eq!(next_word_start(text, 0), "Olá".len());
        assert_eq!(next_word_start(text, "Olá".len()), "Olá, ".len());
        assert_eq!(next_word_start(text, "Olá, ".len()), "Olá, mundo  ".len());
        assert_eq!(next_word_start(text, "Olá, mundo  ".len()), text.len());
        assert_eq!(previous_word_start(text, text.len()), "Olá, mundo  ".len());
        assert_eq!(
            previous_word_start(text, "Olá, mundo  ".len()),
            "Olá, ".len()
        );
        assert_eq!(previous_word_start(text, "Olá, m".len()), "Olá, ".len());
        assert_eq!(previous_word_start(text, 2), 0);
        assert_eq!(next_word_end(text, "Olá,".len()), "Olá, mundo".len());
    }

    #[test]
    fn word_steps_at_the_edge_of_a_block_go_to_the_next_one() {
        let paper = paper(vec![
            BlockKind::paragraph("um dois"),
            BlockKind::paragraph("três"),
        ]);
        assert_eq!(step(&paper, &at(1, 3), Unit::Word, true), at(1, 7));
        assert_eq!(step(&paper, &at(1, 7), Unit::Word, true), at(2, 0));
        assert_eq!(step(&paper, &at(2, 0), Unit::Word, false), at(1, 7));
        assert_eq!(step(&paper, &at(1, 7), Unit::Word, false), at(1, 3));
    }

    #[test]
    fn word_range_handles_accents_punctuation_and_whitespace() {
        let text = "ação, São  Paulo!";
        assert_eq!(word_range(text, 0), 0.."ação".len());
        assert_eq!(word_range(text, 1), 0.."ação".len());
        assert_eq!(word_range(text, "ação".len()), 6..7);
        assert_eq!(word_range("ação mundo", "ação".len()), 0.."ação".len());
        let sao = "ação, ".len();
        assert_eq!(word_range(text, sao + 1), sao..sao + "São".len());
        let gap = sao + "São".len();
        assert_eq!(word_range(text, gap + 1), gap..gap + 2);
        assert_eq!(word_range(text, text.len()), text.len() - 1..text.len());
        assert_eq!(word_range("", 0), 0..0);
    }

    #[test]
    fn a_double_click_on_an_emoji_selects_the_whole_cluster() {
        let text = "oi 👨‍👩‍👧 tchau";
        assert_eq!(word_range(text, 4), 3..3 + "👨‍👩‍👧".len());
    }

    #[test]
    fn line_range_takes_the_whole_text_or_one_line_of_code() {
        assert_eq!(line_range("só uma linha", 4), 0.."só uma linha".len());
        let code = "fn a() {}\nlet b = 1;\n";
        assert_eq!(line_range(code, 12), 10..20);
        assert_eq!(line_range(code, code.len()), code.len()..code.len());
        assert_eq!(line_range(code, 9), 0..9);
    }

    #[test]
    fn double_and_triple_clicks_select_inside_one_target() {
        let paper = paper(vec![table(&[&["Dono do produto"]])]);
        assert_eq!(
            word_at(&paper, &in_cell(1, 0, 0, 6)),
            Some(Selection::new(in_cell(1, 0, 0, 5), in_cell(1, 0, 0, 7)))
        );
        assert_eq!(
            paragraph_at(&paper, &in_cell(1, 0, 0, 6)),
            Some(Selection::new(in_cell(1, 0, 0, 0), in_cell(1, 0, 0, 15)))
        );
    }

    #[test]
    fn select_all_runs_from_the_first_text_to_the_last() {
        let paper = paper(vec![
            BlockKind::Toc,
            BlockKind::heading(1, "Título"),
            table(&[&["a", "bc"]]),
            BlockKind::Divider,
        ]);
        assert_eq!(
            select_all(&paper),
            Some(Selection::new(at(2, 0), in_cell(3, 0, 1, 2)))
        );
        let empty = Paper::new(ModelId("m1".into()), "doc");
        assert_eq!(select_all(&empty), None);
        assert_eq!(
            select_target(&paper, in_cell(3, 0, 1, 0).target),
            Some(Selection::new(in_cell(3, 0, 1, 0), in_cell(3, 0, 1, 2)))
        );
    }

    #[test]
    fn clamping_pulls_a_stale_position_onto_its_text() {
        let paper = paper(vec![BlockKind::paragraph("ação")]);
        assert_eq!(clamp(&paper, &at(1, 99)), Some(at(1, "ação".len())));
        assert_eq!(clamp(&paper, &at(1, 2)), Some(at(1, 1)));
        assert_eq!(clamp(&paper, &at(7, 0)), None);
        assert!(!is_valid(&paper, &at(1, 2)));
        assert!(is_valid(&paper, &at(1, 3)));
        assert_eq!(Selection::new(at(1, 0), at(7, 0)).clamped(&paper), None);
    }

    #[test]
    fn a_slide_body_has_targets_like_a_paper() {
        let blocks = vec![
            Block::new(BlockId(4), BlockKind::paragraph("x")),
            Block::new(BlockId(2), BlockKind::paragraph("y")),
        ];
        assert_eq!(
            targets(&blocks),
            vec![Target::Block(BlockId(4)), Target::Block(BlockId(2))]
        );
        assert_eq!(compare(&blocks, &at(4, 1), &at(2, 0)), Some(Ordering::Less));
    }
}
