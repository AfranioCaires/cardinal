//! Edits of a list of blocks: a paper's, or a region of a slide. Text offsets are bytes and must fall on character boundaries; an edit that names a
//! missing block or a bad offset changes nothing and says so by its return value.

use std::ops::Range;

use crate::model::{Mark, Picture, RichText, Span};

use crate::presentation::DiagramCrop;
use crate::project::ModelId;

use super::{Align, Block, BlockId, BlockKind, BlockList};

/// Inserts `text` at byte `at` of block `block`; the typed text takes the look of the character before it.
pub fn insert_text(list: &mut impl BlockList, block: BlockId, at: usize, text: &str) -> bool {
    let Some(kind) = list.block_mut(block).map(|b| &mut b.kind) else {
        return false;
    };
    let Some(old) = kind.text() else {
        return false;
    };
    if !old.is_char_boundary(at) {
        return false;
    }
    let new = format!("{}{text}{}", &old[..at], &old[at..]);
    kind.set_text(&new);
    true
}

/// Replaces the whole text of block `block` with `text`, keeping the styles of the parts that did not change.
pub fn set_text(list: &mut impl BlockList, block: BlockId, text: &str) -> bool {
    let Some(kind) = list.block_mut(block).map(|b| &mut b.kind) else {
        return false;
    };
    if !kind.is_text() {
        return false;
    }
    kind.set_text(text);
    true
}

/// Aligns the content of block `block`.
pub fn set_align(list: &mut impl BlockList, block: BlockId, align: Align) -> bool {
    let Some(target) = list.block_mut(block) else {
        return false;
    };
    target.align = align;
    true
}

/// Sets the width of diagram block `block`, as a fraction of the text width clamped to 0.05–1.
pub fn set_width(list: &mut impl BlockList, block: BlockId, width: f32) -> bool {
    let Some(BlockKind::Diagram { width: slot, .. }) = list.block_mut(block).map(|b| &mut b.kind)
    else {
        return false;
    };
    if !width.is_finite() {
        return false;
    }
    *slot = width.clamp(0.05, 1.0);
    true
}

/// Sets the part of the diagram that diagram block `block` shows.
pub fn set_crop(list: &mut impl BlockList, block: BlockId, crop: DiagramCrop) -> bool {
    let Some(BlockKind::Diagram { crop: slot, .. }) = list.block_mut(block).map(|b| &mut b.kind)
    else {
        return false;
    };
    *slot = crop;
    true
}

/// Points diagram or live block `block` at model `model`.
pub fn set_model(list: &mut impl BlockList, block: BlockId, model: ModelId) -> bool {
    let Some(target) = list.block_mut(block) else {
        return false;
    };
    match &mut target.kind {
        BlockKind::Diagram { model: slot, .. }
        | BlockKind::Dictionary { model: slot }
        | BlockKind::Ddl { model: slot, .. }
        | BlockKind::Check { model: slot }
        | BlockKind::Entities { model: slot } => {
            *slot = model;
            true
        }
        _ => false,
    }
}

/// Sets the SQL dialect of DDL block `block`; an empty name follows the project's own.
pub fn set_dialect(list: &mut impl BlockList, block: BlockId, dialect: &str) -> bool {
    let Some(BlockKind::Ddl { dialect: slot, .. }) = list.block_mut(block).map(|b| &mut b.kind)
    else {
        return false;
    };
    *slot = dialect.to_string();
    true
}

/// Replaces diagram block `block` with a still `picture` of it captioned `caption`, which no longer follows the
/// model. The block keeps its id and alignment.
pub fn unlink_diagram(
    list: &mut impl BlockList,
    block: BlockId,
    picture: Picture,
    caption: &str,
) -> bool {
    let Some(target) = list.block_mut(block) else {
        return false;
    };
    if !matches!(target.kind, BlockKind::Diagram { .. }) {
        return false;
    }
    target.kind = BlockKind::Image {
        picture,
        caption: caption.to_string(),
    };
    true
}

/// Deletes the bytes `range` of block `block`.
pub fn delete_text(list: &mut impl BlockList, block: BlockId, range: Range<usize>) -> bool {
    let Some(kind) = list.block_mut(block).map(|b| &mut b.kind) else {
        return false;
    };
    let Some(old) = kind.text() else {
        return false;
    };
    if range.start > range.end
        || !old.is_char_boundary(range.start)
        || !old.is_char_boundary(range.end)
    {
        return false;
    }
    let new = format!("{}{}", &old[..range.start], &old[range.end..]);
    kind.set_text(&new);
    true
}

/// Applies `mark` to the bytes `range` of a text block.
pub fn mark(list: &mut impl BlockList, block: BlockId, range: Range<usize>, mark: Mark) -> bool {
    let Some(rich) = list.block_mut(block).and_then(|b| b.kind.rich_mut()) else {
        return false;
    };
    rich.mark(range, mark);
    true
}

/// Splits a text block at byte `at`, the way Enter does, and returns the new block that holds the rest.
///
/// The rest of a heading becomes a paragraph; list items, quotes and callouts continue as themselves. Code blocks do not
/// split: Enter types a line break in them.
pub fn split(list: &mut impl BlockList, block: BlockId, at: usize) -> Option<BlockId> {
    let index = list.index_of(block)?;
    let current = list.blocks().get(index)?;
    let rich = current.kind.rich()?;
    if !rich.text.is_char_boundary(at) {
        return None;
    }
    let (head, tail) = split_rich(rich, at);
    let next_kind = match &current.kind {
        BlockKind::Heading { .. } => BlockKind::Paragraph { text: tail },
        other => other.clone().with_rich(tail),
    };
    let align = current.align;
    let id = list.next_block_id();
    if let Some(slot) = list
        .blocks_mut()
        .get_mut(index)
        .and_then(|b| b.kind.rich_mut())
    {
        *slot = head;
    }
    list.blocks_mut().insert(
        index + 1,
        Block {
            id,
            kind: next_kind,
            align,
        },
    );
    Some(id)
}

/// Joins block `block` onto the end of the text block before it, the way Backspace at its start does, and returns
/// that block with the caret offset where the two meet.
pub fn merge_with_previous(list: &mut impl BlockList, block: BlockId) -> Option<(BlockId, usize)> {
    let index = list.index_of(block)?;
    let previous_index = index.checked_sub(1)?;
    let tail = list.blocks().get(index)?.kind.take_rich()?;
    let previous = list.blocks_mut().get_mut(previous_index)?;
    if !previous.kind.is_text() {
        return None;
    }
    let caret = previous.kind.text().map_or(0, str::len);
    let joined = join_rich(previous.kind.take_rich()?, tail);
    previous.kind = previous.kind.clone().with_rich(joined);
    let previous_id = previous.id;
    list.blocks_mut().remove(index);
    Some((previous_id, caret))
}

/// Turns block `block` into `kind`, keeping its text when both are text kinds.
pub fn set_kind(list: &mut impl BlockList, block: BlockId, kind: BlockKind) -> bool {
    let Some(target) = list.block_mut(block) else {
        return false;
    };
    target.kind = match target.kind.take_rich() {
        Some(rich) if kind.is_text() => kind.with_rich(rich),
        _ => kind,
    };
    true
}

/// Turns a paragraph that starts with a Markdown marker into what the marker means: `# ` to `###### ` make a
/// heading, `- ` and `* ` a bulleted item, `1. ` a numbered one, `> ` a quote. The marker is removed. Returns whether it changed.
pub fn autoformat(list: &mut impl BlockList, block: BlockId) -> bool {
    let Some(target) = list.block_mut(block) else {
        return false;
    };
    let BlockKind::Paragraph { text } = &target.kind else {
        return false;
    };
    let Some((marker, kind)) = markdown_marker(&text.text) else {
        return false;
    };
    let mut rest = text.clone();
    let remaining = rest.text.get(marker..).unwrap_or_default().to_string();
    rest.rebase(&remaining);
    target.kind = kind.with_rich(rest);
    true
}

/// Replaces the text of block `block` with the lines of `text`, for a field that holds more than one paragraph. Every
/// line after the first becomes a block after it: one more item while the lines before it are items of a list, a
/// paragraph otherwise. A line that starts with a Markdown marker becomes what the marker means (see [`autoformat`]),
/// and an empty line only ends a list. Code keeps its lines as they are.
///
/// A text without any line removes the block, unless it is the only one. Returns the last block written, or `None`
/// when `block` is missing, holds no text or was removed.
pub fn write_lines(list: &mut impl BlockList, block: BlockId, text: &str) -> Option<BlockId> {
    let kind = &list.block_mut(block)?.kind;
    if !kind.is_text() {
        return None;
    }
    if matches!(kind, BlockKind::Code { .. }) {
        set_text(list, block, text);
        return Some(block);
    }
    if text.trim().is_empty() {
        if list.blocks().len() > 1 {
            remove_block(list, block);
            return None;
        }
        set_text(list, block, "");
        return Some(block);
    }
    let mut last = None;
    let mut item = None;
    for line in text.lines().map(str::trim_end) {
        if line.trim().is_empty() {
            item = None;
            continue;
        }
        let written = match (last, item) {
            (None, _) => {
                set_text(list, block, line);
                block
            }
            (Some(last), Some((ordered, level))) => {
                let text = RichText::new(without_item_marker(line));
                let kind = BlockKind::ListItem {
                    ordered,
                    level,
                    text,
                };
                insert_block(list, Some(last), kind)
            }
            (Some(last), None) => insert_block(list, Some(last), BlockKind::paragraph(line)),
        };
        autoformat(list, written);
        item = match list.block_mut(written).map(|b| &b.kind) {
            Some(BlockKind::ListItem { ordered, level, .. }) => Some((*ordered, *level)),
            _ => None,
        };
        last = Some(written);
    }
    last
}

/// `line` without the bullet or the number someone typed before an item of a list.
fn without_item_marker(line: &str) -> &str {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = line.get(digits..).unwrap_or_default();
    if let Some(item) = rest.strip_prefix(". ").filter(|_| digits > 0) {
        return item;
    }
    line.strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .unwrap_or(line)
}

/// The length of the Markdown marker `text` starts with and the empty block it stands for.
pub(crate) fn markdown_marker(text: &str) -> Option<(usize, BlockKind)> {
    let empty = RichText::new("");
    let hashes = text.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&hashes) && text.get(hashes..)?.starts_with(' ') {
        let level = u8::try_from(hashes).ok()?;
        return Some((hashes + 1, BlockKind::Heading { level, text: empty }));
    }
    if text.starts_with("- ") || text.starts_with("* ") {
        let kind = BlockKind::ListItem {
            ordered: false,
            level: 0,
            text: empty,
        };
        return Some((2, kind));
    }
    if text.starts_with("1. ") {
        let kind = BlockKind::ListItem {
            ordered: true,
            level: 0,
            text: empty,
        };
        return Some((3, kind));
    }
    if text.starts_with("> ") {
        return Some((2, BlockKind::Quote { text: empty }));
    }
    None
}

/// Inserts a block of `kind` after `after` (at the start when `None` or missing) and returns its id.
pub fn insert_block(list: &mut impl BlockList, after: Option<BlockId>, kind: BlockKind) -> BlockId {
    let id = list.next_block_id();
    let index = after.and_then(|a| list.index_of(a)).map_or(0, |i| i + 1);
    list.blocks_mut().insert(index, Block::new(id, kind));
    id
}

/// Removes block `block`; returns whether it was there.
pub fn remove_block(list: &mut impl BlockList, block: BlockId) -> bool {
    let before = list.blocks().len();
    list.blocks_mut().retain(|b| b.id != block);
    list.blocks().len() != before
}

fn split_rich(rich: &RichText, at: usize) -> (RichText, RichText) {
    let head_spans = rich
        .spans
        .iter()
        .filter(|s| s.start < at)
        .map(|s| Span {
            end: s.end.min(at),
            ..s.clone()
        })
        .collect();
    let tail_spans = rich
        .spans
        .iter()
        .filter(|s| s.end > at)
        .map(|s| Span {
            start: s.start.max(at) - at,
            end: s.end - at,
            ..s.clone()
        })
        .collect();
    let (head, tail) = rich.text.split_at(at);
    (
        RichText {
            text: head.to_string(),
            spans: head_spans,
        },
        RichText {
            text: tail.to_string(),
            spans: tail_spans,
        },
    )
}

fn join_rich(mut head: RichText, tail: RichText) -> RichText {
    let offset = head.text.len();
    head.text.push_str(&tail.text);
    head.spans.extend(tail.spans.into_iter().map(|s| Span {
        start: s.start + offset,
        end: s.end + offset,
        ..s
    }));
    head
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Flag;
    use crate::paper::Paper;

    #[test]
    fn typed_lines_become_blocks_and_a_list_goes_on_until_an_empty_line() {
        let (mut paper, id) = paper_with(BlockKind::heading(1, ""));
        write_lines(
            &mut paper,
            id,
            "Plan\nFirst step\n- milk\neggs\n\nThe end\n1. one\n2. two\n",
        );
        let item = |ordered, text: &str| BlockKind::ListItem {
            ordered,
            level: 0,
            text: RichText::new(text),
        };
        let kinds: Vec<_> = paper.blocks.iter().map(|b| b.kind.clone()).collect();
        assert_eq!(
            kinds,
            [
                BlockKind::heading(1, "Plan"),
                BlockKind::paragraph("First step"),
                item(false, "milk"),
                item(false, "eggs"),
                BlockKind::paragraph("The end"),
                item(true, "one"),
                item(true, "two"),
            ]
        );
    }

    #[test]
    fn an_emptied_block_goes_away_unless_it_is_the_only_one() {
        let (mut paper, first) = paper_with(BlockKind::paragraph("a"));
        let second = insert_block(&mut paper, Some(first), BlockKind::paragraph("b"));
        assert_eq!(write_lines(&mut paper, second, "  \n"), None);
        assert_eq!(write_lines(&mut paper, first, ""), Some(first));
        assert_eq!(paper.blocks.len(), 1);
        assert_eq!(write_lines(&mut paper, second, "gone"), None);
    }

    fn paper_with(kind: BlockKind) -> (Paper, BlockId) {
        let mut paper = Paper::new(ModelId("m1".into()), "doc");
        let id = paper.push(kind);
        (paper, id)
    }

    fn text_of(paper: &Paper, id: BlockId) -> &str {
        paper.block(id).unwrap().kind.text().unwrap()
    }

    #[test]
    fn typed_text_extends_the_bold_before_it() {
        let (mut paper, id) = paper_with(BlockKind::paragraph("ab cd"));
        assert!(mark(&mut paper, id, 0..2, Mark::Set(Flag::Bold, true)));
        assert!(insert_text(&mut paper, id, 2, "X"));
        let rich = paper.block(id).unwrap().kind.rich().unwrap();
        assert_eq!(rich.text, "abX cd");
        assert!(rich.has(0..3, Flag::Bold, false));
        assert!(!rich.has(3..6, Flag::Bold, false));
    }

    #[test]
    fn text_edits_refuse_offsets_inside_a_character() {
        let (mut paper, id) = paper_with(BlockKind::paragraph("é"));
        assert!(!insert_text(&mut paper, id, 1, "x"));
        assert!(!delete_text(&mut paper, id, 0..1));
        assert!(delete_text(&mut paper, id, 0..2));
        assert_eq!(text_of(&paper, id), "");
    }

    #[test]
    fn deleting_text_moves_the_spans_after_it() {
        let (mut paper, id) = paper_with(BlockKind::paragraph("one two"));
        mark(&mut paper, id, 4..7, Mark::Set(Flag::Italic, true));
        assert!(delete_text(&mut paper, id, 0..4));
        let rich = paper.block(id).unwrap().kind.rich().unwrap();
        assert_eq!(rich.text, "two");
        assert!(rich.has(0..3, Flag::Italic, false));
    }

    #[test]
    fn splitting_a_heading_continues_with_a_paragraph_and_keeps_styles() {
        let (mut paper, id) = paper_with(BlockKind::heading(1, "Title rest"));
        mark(&mut paper, id, 3..8, Mark::Set(Flag::Bold, true));
        let next = split(&mut paper, id, 6).unwrap();
        assert_eq!(text_of(&paper, id), "Title ");
        let BlockKind::Paragraph { text } = &paper.blocks[1].kind else {
            panic!("expected a paragraph");
        };
        assert_eq!(paper.blocks[1].id, next);
        assert_eq!(text.text, "rest");
        assert_eq!((text.spans[0].start, text.spans[0].end), (0, 2));
        let head = paper.block(id).unwrap().kind.rich().unwrap();
        assert_eq!((head.spans[0].start, head.spans[0].end), (3, 6));
    }

    #[test]
    fn splitting_a_list_item_makes_another_item() {
        let (mut paper, id) = paper_with(BlockKind::ListItem {
            ordered: true,
            level: 1,
            text: RichText::new("ab"),
        });
        split(&mut paper, id, 1).unwrap();
        assert!(matches!(
            &paper.blocks[1].kind,
            BlockKind::ListItem { ordered: true, level: 1, text } if text.text == "b"
        ));
    }

    #[test]
    fn merging_joins_text_and_returns_the_caret() {
        let (mut paper, first) = paper_with(BlockKind::heading(2, "Head"));
        let second = paper.push(BlockKind::paragraph("tail"));
        mark(&mut paper, second, 0..4, Mark::Set(Flag::Underline, true));
        assert_eq!(merge_with_previous(&mut paper, second), Some((first, 4)));
        assert_eq!(paper.blocks.len(), 1);
        let rich = paper.block(first).unwrap().kind.rich().unwrap();
        assert_eq!(rich.text, "Headtail");
        assert!(rich.has(4..8, Flag::Underline, false));
        assert!(matches!(
            paper.blocks[0].kind,
            BlockKind::Heading { level: 2, .. }
        ));
    }

    #[test]
    fn merging_into_a_divider_does_nothing() {
        let (mut paper, _) = paper_with(BlockKind::Divider);
        let second = paper.push(BlockKind::paragraph("x"));
        assert_eq!(merge_with_previous(&mut paper, second), None);
        assert_eq!(paper.blocks.len(), 2);
    }

    #[test]
    fn markdown_markers_become_headings_and_lists() {
        for (typed, rest) in [
            ("## Scope", "Scope"),
            ("- item", "item"),
            ("1. first", "first"),
            ("> quoted", "quoted"),
        ] {
            let (mut paper, id) = paper_with(BlockKind::paragraph(typed));
            assert!(autoformat(&mut paper, id), "{typed}");
            assert_eq!(text_of(&paper, id), rest);
        }
        let (mut paper, id) = paper_with(BlockKind::paragraph("## Scope"));
        autoformat(&mut paper, id);
        assert!(matches!(
            paper.blocks[0].kind,
            BlockKind::Heading { level: 2, .. }
        ));
        let (mut paper, id) = paper_with(BlockKind::paragraph("#hashtag"));
        assert!(!autoformat(&mut paper, id));
    }

    #[test]
    fn setting_the_kind_keeps_the_text() {
        let (mut paper, id) = paper_with(BlockKind::paragraph("quoted"));
        assert!(set_kind(
            &mut paper,
            id,
            BlockKind::Quote {
                text: RichText::new("")
            }
        ));
        assert!(
            matches!(&paper.blocks[0].kind, BlockKind::Quote { text } if text.text == "quoted")
        );
        set_kind(&mut paper, id, BlockKind::Divider);
        assert_eq!(paper.blocks[0].kind, BlockKind::Divider);
    }

    #[test]
    fn setting_the_text_keeps_the_styles_of_the_unchanged_start() {
        let (mut paper, id) = paper_with(BlockKind::paragraph("bold rest"));
        mark(&mut paper, id, 0..4, Mark::Set(Flag::Bold, true));
        assert!(set_text(&mut paper, id, "bold rest, longer"));
        let rich = paper.block(id).unwrap().kind.rich().unwrap();
        assert_eq!(rich.text, "bold rest, longer");
        assert!(rich.has(0..4, Flag::Bold, false));
        let (mut paper, divider) = paper_with(BlockKind::Divider);
        assert!(!set_text(&mut paper, divider, "x"));
    }

    #[test]
    fn aligning_changes_only_the_named_block() {
        let (mut paper, first) = paper_with(BlockKind::paragraph("a"));
        let second = paper.push(BlockKind::paragraph("b"));
        assert!(set_align(&mut paper, second, Align::Center));
        assert_eq!(paper.block(first).unwrap().align, Align::Start);
        assert_eq!(paper.block(second).unwrap().align, Align::Center);
        assert!(!set_align(&mut paper, BlockId(99), Align::End));
    }

    #[test]
    fn blocks_insert_after_the_given_one() {
        let (mut paper, first) = paper_with(BlockKind::paragraph("a"));
        paper.push(BlockKind::paragraph("c"));
        let middle = insert_block(&mut paper, Some(first), BlockKind::PageBreak);
        assert_eq!(paper.index_of(middle), Some(1));
        let top = insert_block(&mut paper, None, BlockKind::Toc);
        assert_eq!(paper.index_of(top), Some(0));
        assert!(remove_block(&mut paper, middle));
        assert!(!remove_block(&mut paper, middle));
    }

    #[test]
    fn a_diagram_width_is_clamped_and_other_blocks_refuse_it() {
        let (mut paper, id) = paper_with(BlockKind::Diagram {
            model: crate::project::ModelId("m1".into()),
            width: 1.0,
            crop: Default::default(),
        });
        assert!(set_width(&mut paper, id, 0.5));
        assert!(matches!(paper.blocks[0].kind, BlockKind::Diagram { width, .. } if width == 0.5));
        assert!(set_width(&mut paper, id, 3.0));
        assert!(matches!(paper.blocks[0].kind, BlockKind::Diagram { width, .. } if width == 1.0));
        let (mut paper, text) = paper_with(BlockKind::paragraph("a"));
        assert!(!set_width(&mut paper, text, 0.5));
    }

    #[test]
    fn a_diagram_crop_is_stored_and_survives_the_file() {
        let (mut paper, id) = paper_with(BlockKind::Diagram {
            model: crate::project::ModelId("m1".into()),
            width: 1.0,
            crop: Default::default(),
        });
        let area = DiagramCrop::Area(crate::Rect::new(10.0, 20.0, 300.0, 200.0));
        assert!(set_crop(&mut paper, id, area));
        let json = serde_json::to_string(&paper).unwrap();
        let back: crate::paper::Paper = serde_json::from_str(&json).unwrap();
        assert!(matches!(back.blocks[0].kind, BlockKind::Diagram { crop, .. } if crop == area));
        let (mut paper, text) = paper_with(BlockKind::paragraph("a"));
        assert!(!set_crop(&mut paper, text, area));
    }

    #[test]
    fn a_live_block_follows_the_model_and_dialect_it_is_given() {
        let (mut paper, id) = paper_with(BlockKind::Ddl {
            model: ModelId::default(),
            dialect: String::new(),
        });
        assert!(set_model(&mut paper, id, ModelId("m2".into())));
        assert!(set_dialect(&mut paper, id, "mysql"));
        assert!(matches!(
            &paper.blocks[0].kind,
            BlockKind::Ddl { model, dialect } if model.0 == "m2" && dialect == "mysql"
        ));
        let (mut paper, text) = paper_with(BlockKind::paragraph("a"));
        assert!(!set_model(&mut paper, text, ModelId("m2".into())));
        assert!(!set_dialect(&mut paper, text, "mysql"));
    }

    #[test]
    fn unlinking_a_diagram_keeps_its_id_and_alignment_as_an_image() {
        let (mut paper, id) = paper_with(BlockKind::Diagram {
            model: crate::project::ModelId("m1".into()),
            width: 1.0,
            crop: Default::default(),
        });
        set_align(&mut paper, id, Align::Center);
        let picture = Picture::from_bytes("image/svg+xml", b"<svg/>");
        assert!(unlink_diagram(&mut paper, id, picture, "Containers"));
        let block = paper.block(id).unwrap();
        assert_eq!(block.align, Align::Center);
        assert!(matches!(&block.kind, BlockKind::Image { caption, .. } if caption == "Containers"));
        assert!(!unlink_diagram(
            &mut paper,
            id,
            Picture::from_bytes("image/png", b""),
            "x"
        ));
    }
}
