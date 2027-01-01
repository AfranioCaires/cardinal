use cardinal_core::model::{DiagramKind, RichText};
use cardinal_core::paper::selection::{Position, Selection, Target, Unit};
use cardinal_core::paper::{BlockId, BlockKind, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_paper::{compile, to_typst, Aesthetic, BlockMark, Date, Labels, TextMap};

use super::*;

fn paper(blocks: Vec<BlockKind>) -> Paper {
    let mut paper = Paper::new(ModelId("m1".into()), "Documento");
    for block in blocks {
        paper.push(block);
    }
    paper
}

fn id(paper: &Paper, index: usize) -> BlockId {
    paper.blocks[index].id
}

fn at(paper: &Paper, index: usize, offset: usize) -> Position {
    Position::new(Target::Block(id(paper, index)), offset)
}

fn laid_out(paper: &Paper) -> TextMap {
    let svg = |_: &ModelId, _: &DiagramCrop| None;
    let aesthetic = Aesthetic::builtin("academico").unwrap().unwrap();
    let markup = to_typst(
        paper,
        &Project::new("p"),
        &aesthetic,
        &Labels::default(),
        &svg,
    );
    let today = Date {
        year: 2027,
        month: 1,
        day: 1,
    };
    compile(&markup, today).unwrap().text_map()
}

#[test]
fn left_without_shift_collapses_a_selection_to_its_start() {
    let paper = paper(vec![BlockKind::paragraph("one two")]);
    let selection = Selection::new(at(&paper, 0, 6), at(&paper, 0, 2));
    let (moved, _) = move_selection(
        &paper,
        None,
        selection,
        Motion::Back(Unit::Character),
        false,
        None,
    )
    .unwrap();
    assert_eq!(moved, Selection::caret(at(&paper, 0, 2)));
}

#[test]
fn shift_right_grows_the_selection_by_one_character() {
    let paper = paper(vec![BlockKind::paragraph("one")]);
    let (moved, _) = move_selection(
        &paper,
        None,
        Selection::caret(at(&paper, 0, 1)),
        Motion::Forward(Unit::Character),
        true,
        None,
    )
    .unwrap();
    assert_eq!(moved, Selection::new(at(&paper, 0, 1), at(&paper, 0, 2)));
}

#[test]
fn down_goes_to_the_next_block_and_keeps_its_column() {
    let paper = paper(vec![
        BlockKind::paragraph("first line"),
        BlockKind::paragraph("second line"),
    ]);
    let map = laid_out(&paper);
    let (to, goal) = moved(&paper, Some(&map), at(&paper, 0, 3), Motion::Down, None).unwrap();
    assert_eq!(to.target, Target::Block(id(&paper, 1)));
    assert!(goal.is_some());
    let (back, _) = moved(&paper, Some(&map), to, Motion::Up, goal).unwrap();
    assert_eq!(back, at(&paper, 0, 3));
}

#[test]
fn end_without_a_layout_goes_to_the_end_of_the_text() {
    let paper = paper(vec![BlockKind::paragraph("hello")]);
    let (to, _) = moved(&paper, None, at(&paper, 0, 1), Motion::LineEnd, None).unwrap();
    assert_eq!(to, at(&paper, 0, 5));
}

#[test]
fn a_double_click_selects_the_word_and_a_drag_grows_it_by_words() {
    let paper = paper(vec![BlockKind::paragraph("alpha beta gamma")]);
    let (drag, selection) = pressed(&paper, at(&paper, 0, 7), 2, None, false);
    assert_eq!(
        selection,
        Selection::new(at(&paper, 0, 6), at(&paper, 0, 10))
    );
    let grown = dragged(&paper, &drag, at(&paper, 0, 13)).unwrap();
    assert_eq!(grown, Selection::new(at(&paper, 0, 6), at(&paper, 0, 16)));
}

#[test]
fn shift_click_extends_the_current_selection() {
    let paper = paper(vec![BlockKind::paragraph("alpha beta")]);
    let current = Selection::caret(at(&paper, 0, 2));
    let (_, selection) = pressed(&paper, at(&paper, 0, 8), 1, Some(current), true);
    assert_eq!(
        selection,
        Selection::new(at(&paper, 0, 2), at(&paper, 0, 8))
    );
}

#[test]
fn a_click_below_a_block_start_belongs_to_that_block() {
    let marks = [
        BlockMark {
            block: BlockId(1),
            page: 0,
            x: 50.0,
            y: 100.0,
        },
        BlockMark {
            block: BlockId(2),
            page: 0,
            x: 50.0,
            y: 200.0,
        },
        BlockMark {
            block: BlockId(3),
            page: 1,
            x: 50.0,
            y: 80.0,
        },
    ];
    assert_eq!(block_at(&marks, 0, 150.0), Some(BlockId(1)));
    assert_eq!(block_at(&marks, 0, 250.0), Some(BlockId(2)));
    assert_eq!(block_at(&marks, 1, 10.0), Some(BlockId(2)));
}

#[test]
fn an_inserted_divider_replaces_the_empty_block_and_leaves_a_paragraph_after() {
    let mut paper = paper(vec![BlockKind::paragraph("kept"), BlockKind::paragraph("")]);
    let empty = id(&paper, 1);
    let next = put(&mut paper, BlockKind::Divider, Some(empty), Some(empty));
    assert_eq!(paper.blocks.len(), 3);
    assert!(matches!(paper.blocks[1].kind, BlockKind::Divider));
    assert_eq!(paper.blocks[2].id, next);
}

#[test]
fn an_inserted_heading_goes_after_the_selected_block_and_is_written_in() {
    let mut paper = paper(vec![
        BlockKind::paragraph("one"),
        BlockKind::paragraph("two"),
    ]);
    let first = id(&paper, 0);
    let next = put(
        &mut paper,
        BlockKind::heading(1, ""),
        Some(first),
        Some(first),
    );
    assert_eq!(paper.blocks[1].id, next);
    assert!(matches!(
        paper.blocks[1].kind,
        BlockKind::Heading { level: 1, .. }
    ));
}

#[test]
fn a_click_on_a_table_writes_in_its_first_cell() {
    let paper = paper(vec![BlockKind::Table {
        rows: vec![vec![RichText::new("a"), RichText::new("b")]],
    }]);
    let block = id(&paper, 0);
    let caret = caret_in(&paper, block, None).unwrap();
    assert_eq!(
        caret.focus.target,
        Target::Cell {
            block,
            row: 0,
            column: 0
        }
    );
    assert_eq!(caret.focus.offset, 1);
}

#[test]
fn a_divider_takes_no_caret() {
    let paper = paper(vec![BlockKind::Divider]);
    assert_eq!(caret_in(&paper, id(&paper, 0), None), None);
}

#[test]
fn a_slash_at_the_start_of_a_paragraph_opens_the_menu_until_a_space() {
    let open = paper(vec![BlockKind::paragraph("/tab")]);
    let caret = Selection::caret(at(&open, 0, 4));
    assert_eq!(slash_query(&open, Some(caret)).as_deref(), Some("tab"));
    let closed = paper(vec![BlockKind::paragraph("/tab le")]);
    assert_eq!(
        slash_query(&closed, Some(Selection::caret(at(&closed, 0, 7)))),
        None
    );
}

#[test]
fn the_slash_menu_keeps_the_items_whose_name_holds_the_query() {
    let shown = filtered(SlashItem::all(), &SlashItem::Divider.label().to_uppercase());
    assert_eq!(shown, [SlashItem::Divider]);
}

#[test]
fn selected_words_leave_out_lone_punctuation() {
    let paper = paper(vec![BlockKind::paragraph("one - two three")]);
    let selection = Selection::new(at(&paper, 0, 0), at(&paper, 0, 9));
    assert_eq!(selected_words(&paper, &selection), 2);
}

#[test]
fn the_style_of_a_numbered_item_is_named_as_numbers() {
    let kind = PaperStyle::Numbers.kind();
    assert_eq!(style_name(Some(&kind)), tr!("paper.style.numbers"));
    assert_eq!(style_name(None), tr!("paper.style.paragraph"));
}

#[test]
fn tab_in_the_last_cell_is_not_a_plain_step() {
    let paper = paper(vec![BlockKind::Table {
        rows: vec![vec![RichText::new("a"), RichText::new("b")]],
    }]);
    let block = id(&paper, 0);
    let cell = |column| Target::Cell {
        block,
        row: 0,
        column,
    };
    let first = Selection::caret(Position::new(cell(0), 0));
    let step = cell_step(&paper, &first, false).unwrap();
    assert_eq!(step.focus.target, cell(1));
    let last = Selection::caret(Position::new(cell(1), 0));
    assert_eq!(cell_step(&paper, &last, false), None);
}

#[test]
fn a_dictionary_reads_the_active_logical_model_before_others() {
    let models = [
        (ModelId("a".into()), DiagramKind::Logical),
        (ModelId("b".into()), DiagramKind::Conceptual),
        (ModelId("c".into()), DiagramKind::Logical),
    ];
    let active = ModelId("c".into());
    assert_eq!(LiveBlock::Dictionary.model_among(&models, &active), active);
    let other = ModelId("b".into());
    assert_eq!(
        LiveBlock::Dictionary.model_among(&models, &other),
        ModelId("a".into())
    );
}

#[test]
fn a_footnote_from_the_slash_menu_clears_the_slash() {
    let mut paper = paper(vec![BlockKind::paragraph("/foot")]);
    let caret = Selection::caret(at(&paper, 0, 5));
    footnote(&mut paper, &caret, true).unwrap();
    let text = paper.blocks[0].kind.rich().unwrap();
    assert!(!text.text.contains('/'));
}

#[test]
fn a_block_reaches_down_to_the_next_block_on_its_page() {
    let mark = |block, page, y| BlockMark {
        block: BlockId(block),
        page,
        x: 60.0,
        y,
    };
    let marks = [mark(1, 0, 100.0), mark(2, 0, 180.0), mark(3, 1, 80.0)];
    let pages = [(600.0, 800.0), (600.0, 800.0)];
    let first = block_rect(&marks, &pages, (40.0, 50.0), BlockId(1)).unwrap();
    assert_eq!((first.y, first.h, first.w), (100.0, 80.0, 500.0));
    let second = block_rect(&marks, &pages, (40.0, 50.0), BlockId(2)).unwrap();
    assert_eq!(second.h, 800.0 - 50.0 - 180.0);
}
