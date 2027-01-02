//! Writing a slide's text columns as plain lines, for an interface that edits a column in one box: each line is one
//! text block, Enter splits a block and Backspace at a line's start joins two, as on the desktop's slide stage.

use std::ops::Range;

use cardinal_core::geom::{Point, Rect};
use cardinal_core::model::{Flag, Mark};
use cardinal_core::paper::{edit, Block, BlockId, BlockKind, BlockList};
use cardinal_core::presentation::navigate;
use cardinal_core::presentation::navigate::Hidden;
use cardinal_core::presentation::{SlideLayout, Transition};
use cardinal_core::{Diagram, ElementId};
use cardinal_paper::slides::{BODY, HEADINGS, SMALL};

/// The text blocks of `blocks` as lines, in order.
pub fn column_text(blocks: &[Block]) -> String {
    blocks
        .iter()
        .filter_map(|block| block.kind.text())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Sets the text blocks of `blocks` to the lines of `text`: the first lines rewrite the blocks there, keeping their
/// kind and marks where the text did not change; a line past them is a new block of the last one's kind; blocks past
/// the last line go. Blocks without text stay where they are. Returns whether anything changed.
pub fn set_column_text(blocks: &mut Vec<Block>, text: &str) -> bool {
    let before = blocks.clone();
    let lines: Vec<&str> = text.split('\n').collect();
    let texts: Vec<usize> = blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| block.kind.is_text())
        .map(|(i, _)| i)
        .collect();
    for (line, index) in lines.iter().zip(&texts) {
        let Some(id) = blocks.get(*index).map(|block| block.id) else {
            continue;
        };
        edit::set_text(blocks, id, line);
    }
    let gone: Vec<_> = texts
        .iter()
        .skip(lines.len())
        .filter_map(|i| blocks.get(*i).map(|block| block.id))
        .collect();
    blocks.retain(|block| !gone.contains(&block.id));
    let last = texts
        .get(lines.len().min(texts.len()).saturating_sub(1))
        .and_then(|i| before.get(*i))
        .map(|block| block.kind.clone());
    for line in lines.iter().skip(texts.len()) {
        let mut kind = last.clone().unwrap_or_else(|| BlockKind::paragraph(""));
        if let Some(rich) = kind.rich_mut() {
            *rich = cardinal_core::model::RichText::new(line);
        }
        let id = blocks.next_block_id();
        blocks.push(Block::new(id, kind));
    }
    *blocks != before
}

/// The transitions a slide can take, in the inspector's order: the presentation's own, a glide, a cut.
pub const TRANSITIONS: [Option<Transition>; 3] = [
    None,
    Some(Transition::Smooth { ms: 600 }),
    Some(Transition::Cut),
];

/// Where `transition` stands in [`TRANSITIONS`].
pub fn transition_index(transition: Option<Transition>) -> usize {
    match transition {
        None => 0,
        Some(Transition::Smooth { .. }) => 1,
        Some(Transition::Cut) => 2,
    }
}

/// A slide's duration as the inspector shows it: `m:ss`, or nothing when the slide has none.
pub fn duration_label(seconds: u32) -> String {
    if seconds == 0 {
        String::new()
    } else {
        navigate::clock(seconds)
    }
}

/// Whether a slide of layout `layout` has a region for a diagram, and so a choice of which one it shows.
pub fn shows_diagram(layout: SlideLayout) -> bool {
    matches!(
        layout,
        SlideLayout::DiagramTitle | SlideLayout::TwoColumns | SlideLayout::Blank
    )
}

/// The family a slide's text is set in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Display,
    Ui,
    Mono,
}

/// How a block of a slide's column is set: its size in points, family, weight, and whether it takes the muted ink
/// or italics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockLook {
    pub size: f32,
    pub face: Face,
    pub semibold: bool,
    pub muted: bool,
    pub italic: bool,
}

/// How a block of kind `kind` is set on a slide.
pub fn block_look(kind: &BlockKind) -> BlockLook {
    let plain = BlockLook {
        size: BODY,
        face: Face::Ui,
        semibold: false,
        muted: false,
        italic: false,
    };
    match kind {
        BlockKind::Heading { level, .. } => BlockLook {
            size: HEADINGS
                .get(usize::from(level.saturating_sub(1)))
                .copied()
                .unwrap_or(BODY),
            face: Face::Display,
            semibold: true,
            ..plain
        },
        BlockKind::Quote { .. } => BlockLook {
            size: HEADINGS[2],
            muted: true,
            italic: true,
            ..plain
        },
        BlockKind::Code { .. } => BlockLook {
            size: SMALL + 2.0,
            face: Face::Mono,
            ..plain
        },
        _ => plain,
    }
}

/// The marker before each of `blocks` on a slide: the number of an item of a numbered list, a dash before any other
/// item, nothing before the rest. A numbered list counts from one after any block that is not one of its items.
pub fn markers(blocks: &[Block]) -> Vec<Option<String>> {
    let mut number = 0;
    blocks
        .iter()
        .map(|block| {
            number = match &block.kind {
                BlockKind::ListItem { ordered: true, .. } => number + 1,
                _ => 0,
            };
            match &block.kind {
                BlockKind::ListItem { ordered: true, .. } => Some(format!("{number}.")),
                BlockKind::ListItem { .. } => Some("\u{2013}".to_string()),
                _ => None,
            }
        })
        .collect()
}

/// How far a block of kind `kind` is indented on a slide, in slide pixels.
pub fn indent(kind: &BlockKind) -> f32 {
    match kind {
        BlockKind::ListItem { level, .. } => f32::from(*level) * 24.0,
        _ => 0.0,
    }
}

/// The pieces of the bytes `range` of [`column_text`] that fall in each text block, as the block and the bytes of
/// its own text; the line breaks between blocks belong to none.
pub fn column_parts(blocks: &[Block], range: Range<usize>) -> Vec<(BlockId, Range<usize>)> {
    let mut start = 0;
    let mut parts = Vec::new();
    for block in blocks {
        let Some(text) = block.kind.text() else {
            continue;
        };
        let end = start + text.len();
        let (from, to) = (range.start.max(start), range.end.min(end));
        if from < to {
            parts.push((block.id, from - start..to - start));
        }
        start = end + 1;
    }
    parts
}

/// Whether every piece of the bytes `range` of [`column_text`] has `flag`; `false` for a range over no text.
pub fn column_has(blocks: &[Block], range: Range<usize>, flag: Flag) -> bool {
    let parts = column_parts(blocks, range);
    !parts.is_empty()
        && parts.iter().all(|(id, bytes)| {
            blocks
                .iter()
                .find(|block| block.id == *id)
                .and_then(|block| block.kind.rich())
                .is_some_and(|rich| rich.has(bytes.clone(), flag, false))
        })
}

/// Turns `flag` on over the bytes `range` of [`column_text`], or off where all of it has it already, as the
/// toolbar's marks do. Returns whether anything changed.
pub fn toggle_column(blocks: &mut Vec<Block>, range: Range<usize>, flag: Flag) -> bool {
    let on = !column_has(blocks, range.clone(), flag);
    let mut changed = false;
    for (id, bytes) in column_parts(blocks, range) {
        changed |= edit::mark(blocks, id, bytes, Mark::Set(flag, on));
    }
    changed
}

/// The room kept around a whole diagram on a slide, in diagram units.
pub const DIAGRAM_MARGIN: f32 = 16.0;

/// The smallest side of a chosen area of a slide's diagram, in diagram units; a smaller drag keeps the crop as it was.
const LEAST_CROP: f32 = 8.0;

/// What a slide shows of `diagram` when it shows all of it: its drawing's bounds and [`DIAGRAM_MARGIN`] around them.
pub fn diagram_frame(diagram: &Diagram) -> Rect {
    let light = cardinal_scene::Palette::light();
    let whole = cardinal_scene::scene::build(diagram, &cardinal_scene::scene::Paint::plain(light));
    cardinal_scene::scene::bounds_of(diagram, &whole).inflate(DIAGRAM_MARGIN)
}

/// The elements of `diagram` a reveal shows: those `hidden` does not name, without the lines that end on a hidden
/// one.
pub fn shown_elements(diagram: &Diagram, hidden: &Hidden) -> Vec<ElementId> {
    let hides = |id: Option<ElementId>| {
        id.and_then(|id| diagram.get(id))
            .is_some_and(|element| hidden.hides(element))
    };
    diagram
        .elements
        .iter()
        .filter(|element| !hidden.hides(element))
        .filter(|element| {
            element
                .line()
                .is_none_or(|line| !hides(line.a.element) && !hides(line.line_end.element))
        })
        .map(|element| element.id)
        .collect()
}

/// The area a drag from `from` to `to` chooses of a slide's diagram, or `None` when it is too small to show anything.
pub fn crop_area(from: Point, to: Point) -> Option<Rect> {
    let area = Rect::from_points(from, to);
    (area.w >= LEAST_CROP && area.h >= LEAST_CROP).then_some(area)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(kinds: Vec<BlockKind>) -> Vec<Block> {
        kinds
            .into_iter()
            .enumerate()
            .map(|(i, kind)| Block::new(BlockId(i as u32 + 1), kind))
            .collect()
    }

    fn bullet(text: &str) -> BlockKind {
        BlockKind::ListItem {
            ordered: false,
            level: 0,
            text: cardinal_core::model::RichText::new(text),
        }
    }

    #[test]
    fn lines_rewrite_the_blocks_and_a_new_line_takes_the_last_ones_kind() {
        let mut blocks = list(vec![bullet("Um"), bullet("Dois")]);
        assert_eq!(column_text(&blocks), "Um\nDois");
        assert!(set_column_text(&mut blocks, "Um\nDois!\nTrês"));
        assert_eq!(column_text(&blocks), "Um\nDois!\nTrês");
        assert!(matches!(
            blocks.get(2).map(|b| &b.kind),
            Some(BlockKind::ListItem { .. })
        ));
        assert_eq!(blocks.iter().map(|b| b.id.0).collect::<Vec<_>>(), [1, 2, 3]);
    }

    #[test]
    fn fewer_lines_remove_the_last_text_blocks_and_the_same_text_changes_nothing() {
        let mut blocks = list(vec![
            BlockKind::paragraph("a"),
            BlockKind::Divider,
            BlockKind::paragraph("b"),
        ]);
        assert!(!set_column_text(&mut blocks, "a\nb"));
        assert!(set_column_text(&mut blocks, "a"));
        assert_eq!(blocks.len(), 2);
        assert!(matches!(
            blocks.get(1).map(|b| &b.kind),
            Some(BlockKind::Divider)
        ));
    }

    #[test]
    fn an_empty_column_starts_with_a_paragraph() {
        let mut blocks = Vec::new();
        assert!(set_column_text(&mut blocks, "Olá"));
        assert!(matches!(
            blocks.first().map(|b| &b.kind),
            Some(BlockKind::Paragraph { .. })
        ));
    }

    #[test]
    fn a_slide_without_a_duration_shows_none() {
        assert_eq!(duration_label(0), "");
        assert_eq!(duration_label(90), "01:30");
        assert_eq!(transition_index(Some(Transition::Cut)), 2);
    }

    #[test]
    fn a_mark_over_two_lines_marks_each_block_and_a_second_press_takes_it_off() {
        let mut blocks = list(vec![bullet("Um dois"), BlockKind::Divider, bullet("Três")]);
        assert_eq!(
            column_parts(&blocks, 3..10),
            [(BlockId(1), 3..7), (BlockId(3), 0..2)]
        );
        assert!(toggle_column(&mut blocks, 3..10, Flag::Bold));
        assert!(column_has(&blocks, 3..10, Flag::Bold));
        assert!(!column_has(&blocks, 0..10, Flag::Bold));
        assert!(toggle_column(&mut blocks, 3..10, Flag::Bold));
        assert!(!column_has(&blocks, 3..10, Flag::Bold));
    }

    #[test]
    fn numbered_items_count_from_one_after_another_block() {
        let numbered = |text: &str| BlockKind::ListItem {
            ordered: true,
            level: 0,
            text: cardinal_core::model::RichText::new(text),
        };
        let blocks = list(vec![
            numbered("a"),
            numbered("b"),
            BlockKind::paragraph("c"),
            numbered("d"),
            bullet("e"),
        ]);
        let shown: Vec<_> = markers(&blocks)
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect();
        assert_eq!(shown, ["1.", "2.", "", "1.", "\u{2013}"]);
        assert_eq!(block_look(&BlockKind::paragraph("c")).size, BODY);
    }

    #[test]
    fn a_drag_chooses_an_area_only_when_it_is_large_enough() {
        let area = crop_area(Point::new(40.0, 30.0), Point::new(10.0, 10.0)).unwrap();
        assert_eq!((area.x, area.y, area.w, area.h), (10.0, 10.0, 30.0, 20.0));
        assert_eq!(crop_area(Point::new(0.0, 0.0), Point::new(5.0, 40.0)), None);
    }

    #[test]
    fn a_reveal_leaves_out_hidden_elements_and_the_lines_that_end_on_them() {
        let diagram = cardinal_interop::dsl::parse(
            "entity A; entity B; entity C;\nrelationship R (A (1,1), B (0,n));\nrelationship S (B (1,1), C (0,n));",
        )
        .unwrap()
        .diagram;
        let named = |text: &str| diagram.elements.iter().find(|e| e.text == text).unwrap().id;
        let hidden = Hidden {
            layers: Vec::new(),
            elements: vec![named("C")],
        };
        let shown = shown_elements(&diagram, &hidden);
        assert!(shown.contains(&named("A")) && shown.contains(&named("B")));
        assert!(!shown.contains(&named("C")));
        let lines = diagram
            .elements
            .iter()
            .filter(|e| e.line().is_some() && shown.contains(&e.id))
            .count();
        assert_eq!(lines, 3);
        let frame = diagram_frame(&diagram);
        assert!(frame.w > 2.0 * DIAGRAM_MARGIN && frame.h > 2.0 * DIAGRAM_MARGIN);
    }
}
