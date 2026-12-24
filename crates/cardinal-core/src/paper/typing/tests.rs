use super::*;
use crate::model::{Flag, Mark, RichText};
use crate::paper::selection::{Position, Selection, Target, Unit};
use crate::paper::{Block, BlockId, BlockKind, CalloutTone, Paper};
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

fn code(text: &str) -> BlockKind {
    BlockKind::Code {
        lang: String::new(),
        text: text.into(),
    }
}

fn item(level: u8, text: &str) -> BlockKind {
    BlockKind::ListItem {
        ordered: false,
        level,
        text: RichText::new(text),
    }
}

fn image() -> BlockKind {
    BlockKind::Image {
        picture: crate::model::Picture::from_bytes("image/png", b""),
        caption: String::new(),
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

fn caret(position: Position) -> Selection {
    Selection::caret(position)
}

fn range(from: Position, to: Position) -> Selection {
    Selection::new(from, to)
}

fn texts(paper: &Paper) -> Vec<&str> {
    paper.blocks.iter().filter_map(|b| b.kind.text()).collect()
}

fn rich(paper: &Paper, block: u32) -> &RichText {
    paper.block(BlockId(block)).unwrap().kind.rich().unwrap()
}

fn cells(paper: &Paper, block: u32) -> Vec<Vec<&str>> {
    let BlockKind::Table { rows } = &paper.block(BlockId(block)).unwrap().kind else {
        panic!("expected a table");
    };
    rows.iter()
        .map(|row| row.iter().map(|cell| cell.text.as_str()).collect())
        .collect()
}

#[test]
fn a_footnote_is_written_left_with_enter_and_removed_from_after_its_number() {
    let mut paper = paper(vec![BlockKind::paragraph("ab")]);
    let inside = insert_footnote(&mut paper, &caret(at(1, 1))).unwrap();
    let typed = insert(&mut paper, &inside, "one\ntwo", &[]).unwrap();
    let note = rich(&paper, 1).notes().remove(0);
    assert_eq!(&rich(&paper, 1).text[note.body.clone()], "one two");
    assert_eq!(insert_footnote(&mut paper, &typed), None);
    let after = enter(&mut paper, &typed).unwrap();
    assert_eq!(after, caret(at(1, note.full.end)));
    assert_eq!(paper.blocks.len(), 1);
    assert_eq!(
        selected_text(&paper, &range(at(1, 0), at(1, note.full.end + 1))),
        "aone twob"
    );
    let gone = delete_backward(&mut paper, &after, Unit::Character).unwrap();
    assert_eq!(texts(&paper), vec!["ab"]);
    assert_eq!(gone, caret(at(1, 1)));
}

#[test]
fn deleting_inside_a_footnote_stays_inside_it() {
    let mut paper = paper(vec![BlockKind::paragraph("a word b")]);
    insert_footnote(&mut paper, &range(at(1, 2), at(1, 6))).unwrap();
    let note = rich(&paper, 1).notes().remove(0);
    let start = caret(at(1, note.body.start));
    assert_eq!(delete_backward(&mut paper, &start, Unit::Word), None);
    let end = caret(at(1, note.body.end));
    assert_eq!(delete_forward(&mut paper, &end, Unit::Character), None);
    let emptied = delete_backward(&mut paper, &end, Unit::Word).unwrap();
    assert!(rich(&paper, 1).notes()[0].body.is_empty());
    delete_backward(&mut paper, &emptied, Unit::Character).unwrap();
    assert_eq!(texts(&paper), vec!["a  b"]);
}

fn bold() -> Mark {
    Mark::Set(Flag::Bold, true)
}

#[test]
fn typing_inserts_at_the_caret_and_moves_it_past_multibyte_text() {
    let mut paper = paper(vec![BlockKind::paragraph("ação")]);
    let after = insert(&mut paper, &caret(at(1, 3)), "ç😀", &[]).unwrap();
    assert_eq!(texts(&paper), vec!["açç😀ão"]);
    assert_eq!(after, caret(at(1, 3 + "ç😀".len())));
}

#[test]
fn typing_at_an_invalid_position_changes_nothing() {
    let mut paper = paper(vec![BlockKind::paragraph("ação"), BlockKind::Divider]);
    let before = paper.clone();
    assert_eq!(insert(&mut paper, &caret(at(1, 2)), "x", &[]), None);
    assert_eq!(insert(&mut paper, &caret(at(2, 0)), "x", &[]), None);
    assert_eq!(insert(&mut paper, &caret(at(9, 0)), "x", &[]), None);
    assert_eq!(insert(&mut paper, &caret(at(1, 0)), "", &[]), None);
    assert_eq!(paper, before);
}

#[test]
fn typing_over_a_selection_replaces_it_and_takes_its_look() {
    let mut paper = paper(vec![BlockKind::paragraph("um dois três")]);
    edit::mark(&mut paper, BlockId(1), 3..7, bold());
    let after = insert(&mut paper, &range(at(1, 7), at(1, 3)), "DOIS", &[]).unwrap();
    assert_eq!(texts(&paper), vec!["um DOIS três"]);
    assert_eq!(after, caret(at(1, 7)));
    assert!(rich(&paper, 1).has(3..7, Flag::Bold, false));
    assert!(!rich(&paper, 1).has(7..8, Flag::Bold, false));
}

#[test]
fn typing_with_pending_marks_applies_bold_at_an_empty_caret() {
    let mut paper = paper(vec![BlockKind::paragraph("")]);
    let mut pending = PendingMarks::default();
    let at_caret = has_flag(&paper, &caret(at(1, 0)), Flag::Bold);
    pending.toggle(Flag::Bold, at_caret);
    assert!(pending.flag(Flag::Bold, at_caret));
    let after = insert(&mut paper, &caret(at(1, 0)), "forte", pending.marks()).unwrap();
    assert!(rich(&paper, 1).has(0..5, Flag::Bold, false));
    assert!(has_flag(&paper, &after, Flag::Bold));

    pending.clear();
    pending.toggle(Flag::Bold, has_flag(&paper, &after, Flag::Bold));
    insert(&mut paper, &after, " fraco", pending.marks()).unwrap();
    assert_eq!(texts(&paper), vec!["forte fraco"]);
    assert!(!rich(&paper, 1).has(5..11, Flag::Bold, false));
}

#[test]
fn pending_marks_keep_one_entry_per_flag_or_color() {
    let mut pending = PendingMarks::default();
    pending.toggle(Flag::Italic, false);
    pending.toggle(Flag::Italic, false);
    assert_eq!(pending.marks(), [Mark::Set(Flag::Italic, false)]);
    assert!(!pending.flag(Flag::Italic, false));
    pending.set(Mark::Color(None));
    pending.set(Mark::Color(Some(crate::geom::Color(1, 2, 3, 255))));
    assert_eq!(pending.marks().len(), 2);
}

#[test]
fn deleting_a_multi_block_selection_merges_the_endpoints_and_keeps_styles() {
    let mut paper = paper(vec![
        BlockKind::heading(1, "Título"),
        BlockKind::paragraph("meio"),
        BlockKind::paragraph("fim negrito"),
    ]);
    edit::mark(&mut paper, BlockId(3), 4..11, bold());
    let after = delete_selection(&mut paper, &range(at(1, 4), at(3, 4))).unwrap();
    assert_eq!(after, caret(at(1, 4)));
    assert_eq!(texts(&paper), vec!["Títnegrito"]);
    assert!(matches!(
        paper.blocks[0].kind,
        BlockKind::Heading { level: 1, .. }
    ));
    assert!(rich(&paper, 1).has(4..11, Flag::Bold, false));
    assert!(!rich(&paper, 1).has(0..4, Flag::Bold, false));
}

#[test]
fn deleting_backwards_selections_matches_forwards_ones() {
    let kinds = vec![BlockKind::paragraph("abc"), BlockKind::paragraph("def")];
    let mut forwards = paper(kinds.clone());
    let mut backwards = paper(kinds);
    delete_selection(&mut forwards, &range(at(1, 1), at(2, 2))).unwrap();
    delete_selection(&mut backwards, &range(at(2, 2), at(1, 1))).unwrap();
    assert_eq!(forwards, backwards);
    assert_eq!(texts(&forwards), vec!["af"]);
}

#[test]
fn deleting_across_blocks_without_text_removes_them() {
    let mut paper = paper(vec![
        BlockKind::paragraph("antes"),
        BlockKind::Divider,
        image(),
        BlockKind::PageBreak,
        BlockKind::paragraph("depois"),
    ]);
    delete_selection(&mut paper, &range(at(1, 5), at(5, 0))).unwrap();
    assert_eq!(paper.blocks.len(), 1);
    assert_eq!(texts(&paper), vec!["antesdepois"]);
}

#[test]
fn deleting_into_a_table_clears_cells_and_keeps_the_table() {
    let mut paper = paper(vec![
        BlockKind::paragraph("antes"),
        table(&[&["a1", "b1"], &["a2", "b2"]]),
        BlockKind::paragraph("depois"),
    ]);
    delete_selection(&mut paper, &range(at(1, 2), in_cell(2, 1, 0, 1))).unwrap();
    assert_eq!(texts(&paper), vec!["an", "depois"]);
    assert_eq!(cells(&paper, 2), vec![vec!["", ""], vec!["2", "b2"]]);
}

#[test]
fn deleting_over_a_whole_table_removes_it() {
    let mut paper = paper(vec![
        BlockKind::paragraph("antes"),
        table(&[&["a", "b"]]),
        BlockKind::paragraph("depois"),
    ]);
    delete_selection(&mut paper, &range(at(1, 5), at(3, 0))).unwrap();
    assert_eq!(paper.blocks.len(), 1);
    assert_eq!(texts(&paper), vec!["antesdepois"]);
}

#[test]
fn table_cell_edits_and_marks_stay_within_cell_bounds() {
    let mut paper = paper(vec![table(&[&["Papel", "Dono"], &["Ana", "Rui"]])]);
    let selection = range(in_cell(1, 0, 1, 2), in_cell(1, 1, 0, 2));
    apply_mark(&mut paper, &selection, bold()).unwrap();
    let BlockKind::Table { rows } = &paper.blocks[0].kind else {
        panic!("expected a table");
    };
    assert!(!rows[0][0].has(0..5, Flag::Bold, false));
    assert!(rows[0][1].has(2..4, Flag::Bold, false));
    assert!(!rows[0][1].has(0..2, Flag::Bold, false));
    assert!(rows[1][0].has(0..2, Flag::Bold, false));
    assert!(!rows[1][0].has(2..3, Flag::Bold, false));
    assert!(rows[1][1].spans.is_empty());

    let after = delete_selection(&mut paper, &selection).unwrap();
    assert_eq!(after, caret(in_cell(1, 0, 1, 2)));
    assert_eq!(
        cells(&paper, 1),
        vec![vec!["Papel", "Do"], vec!["a", "Rui"]]
    );
}

#[test]
fn typing_in_a_cell_keeps_line_breaks_in_the_cell() {
    let mut paper = paper(vec![table(&[&["a"]])]);
    let after = insert(&mut paper, &caret(in_cell(1, 0, 0, 1)), "\r\nb", &[]).unwrap();
    assert_eq!(cells(&paper, 1), vec![vec!["a\nb"]]);
    assert_eq!(after, caret(in_cell(1, 0, 0, 3)));
    assert_eq!(paper.blocks.len(), 1);
}

#[test]
fn pasting_lines_makes_one_block_per_line() {
    let mut paper = paper(vec![BlockKind::paragraph("início fim")]);
    let after = insert(&mut paper, &caret(at(1, 8)), "um\r\ndois\ntrês ", &[]).unwrap();
    assert_eq!(texts(&paper), vec!["início um", "dois", "três fim"]);
    let last = paper.blocks[2].id;
    assert_eq!(
        after,
        caret(Position::new(Target::Block(last), "três ".len()))
    );
}

#[test]
fn pasting_lines_into_a_heading_continues_with_paragraphs() {
    let mut paper = paper(vec![BlockKind::heading(2, "")]);
    insert(&mut paper, &caret(at(1, 0)), "Título\ncorpo", &[]).unwrap();
    assert!(
        matches!(&paper.blocks[0].kind, BlockKind::Heading { level: 2, text } if text.text == "Título")
    );
    assert!(matches!(&paper.blocks[1].kind, BlockKind::Paragraph { text } if text.text == "corpo"));
}

#[test]
fn pasting_lines_into_code_keeps_them_in_the_block() {
    let mut paper = paper(vec![code("fn a() {}")]);
    insert(&mut paper, &caret(at(1, 9)), "\nfn b() {}", &[]).unwrap();
    assert_eq!(texts(&paper), vec!["fn a() {}\nfn b() {}"]);
}

#[test]
fn enter_splits_a_paragraph_at_the_caret() {
    let mut paper = paper(vec![BlockKind::paragraph("olá mundo")]);
    let after = enter(&mut paper, &caret(at(1, 4))).unwrap();
    assert_eq!(texts(&paper), vec!["olá", " mundo"]);
    assert_eq!(after, caret(at(2, 0)));
}

#[test]
fn enter_at_the_end_of_a_heading_continues_with_a_paragraph() {
    let mut paper = paper(vec![BlockKind::heading(1, "Título")]);
    enter(&mut paper, &caret(at(1, "Título".len()))).unwrap();
    assert!(matches!(paper.blocks[1].kind, BlockKind::Paragraph { .. }));
}

#[test]
fn enter_inside_or_before_a_heading_keeps_both_parts_headings() {
    let mut paper = paper(vec![BlockKind::heading(2, "Título")]);
    enter(&mut paper, &caret(at(1, 0))).unwrap();
    assert_eq!(texts(&paper), vec!["", "Título"]);
    assert!(paper
        .blocks
        .iter()
        .all(|b| matches!(b.kind, BlockKind::Heading { level: 2, .. })));
}

#[test]
fn enter_on_an_empty_list_item_steps_out_one_level_then_ends_the_list() {
    let mut paper = paper(vec![item(1, "")]);
    let after = enter(&mut paper, &caret(at(1, 0))).unwrap();
    assert_eq!(after, caret(at(1, 0)));
    assert!(matches!(
        paper.blocks[0].kind,
        BlockKind::ListItem { level: 0, .. }
    ));
    enter(&mut paper, &caret(at(1, 0))).unwrap();
    assert!(matches!(paper.blocks[0].kind, BlockKind::Paragraph { .. }));
    assert_eq!(paper.blocks.len(), 1);
}

#[test]
fn enter_on_a_list_item_makes_another_item() {
    let mut paper = paper(vec![item(2, "um")]);
    enter(&mut paper, &caret(at(1, 2))).unwrap();
    assert!(matches!(
        paper.blocks[1].kind,
        BlockKind::ListItem { level: 2, .. }
    ));
}

#[test]
fn enter_on_an_empty_quote_ends_it() {
    let mut paper = paper(vec![BlockKind::Quote {
        text: RichText::new(""),
    }]);
    enter(&mut paper, &caret(at(1, 0))).unwrap();
    assert!(matches!(paper.blocks[0].kind, BlockKind::Paragraph { .. }));
}

#[test]
fn enter_in_code_and_in_cells_types_a_line_break() {
    let mut paper = paper(vec![code("ab"), table(&[&["c"]])]);
    assert_eq!(enter(&mut paper, &caret(at(1, 1))), Some(caret(at(1, 2))));
    assert_eq!(
        enter(&mut paper, &caret(in_cell(2, 0, 0, 0))),
        Some(caret(in_cell(2, 0, 0, 1)))
    );
    assert_eq!(texts(&paper), vec!["a\nb"]);
    assert_eq!(cells(&paper, 2), vec![vec!["\nc"]]);
}

#[test]
fn enter_over_a_selection_replaces_it_with_the_split() {
    let mut paper = paper(vec![BlockKind::paragraph("ab"), BlockKind::paragraph("cd")]);
    let after = enter(&mut paper, &range(at(1, 1), at(2, 1))).unwrap();
    assert_eq!(texts(&paper), vec!["a", "d"]);
    assert_eq!(after.focus.offset, 0);
}

#[test]
fn backspace_deletes_a_whole_emoji_or_accented_letter() {
    let text = "a👨‍👩‍👧e\u{301}";
    let mut paper = paper(vec![BlockKind::paragraph(text)]);
    let after = delete_backward(&mut paper, &caret(at(1, text.len())), Unit::Character).unwrap();
    assert_eq!(texts(&paper), vec!["a👨‍👩‍👧"]);
    let after = delete_backward(&mut paper, &after, Unit::Character).unwrap();
    assert_eq!(texts(&paper), vec!["a"]);
    assert_eq!(after, caret(at(1, 1)));
}

#[test]
fn ctrl_backspace_deletes_back_to_the_start_of_the_word() {
    let mut paper = paper(vec![BlockKind::paragraph("olá mundo cão")]);
    let end = "olá mundo cão".len();
    let after = delete_backward(&mut paper, &caret(at(1, end)), Unit::Word).unwrap();
    assert_eq!(texts(&paper), vec!["olá mundo "]);
    delete_backward(&mut paper, &after, Unit::Word).unwrap();
    assert_eq!(texts(&paper), vec!["olá "]);
}

#[test]
fn backspace_at_the_start_of_a_paragraph_or_heading_joins_the_block_before() {
    let mut paper = paper(vec![
        BlockKind::paragraph("um"),
        BlockKind::heading(1, "dois"),
    ]);
    let after = delete_backward(&mut paper, &caret(at(2, 0)), Unit::Character).unwrap();
    assert_eq!(texts(&paper), vec!["umdois"]);
    assert_eq!(after, caret(at(1, 2)));
    assert!(matches!(paper.blocks[0].kind, BlockKind::Paragraph { .. }));
}

#[test]
fn backspace_at_the_start_of_a_list_item_or_quote_makes_it_a_paragraph() {
    let mut paper = paper(vec![
        BlockKind::paragraph("um"),
        item(0, "dois"),
        BlockKind::Quote {
            text: RichText::new("três"),
        },
    ]);
    delete_backward(&mut paper, &caret(at(2, 0)), Unit::Character).unwrap();
    delete_backward(&mut paper, &caret(at(3, 0)), Unit::Character).unwrap();
    assert!(paper.blocks[1..]
        .iter()
        .all(|b| matches!(b.kind, BlockKind::Paragraph { .. })));
    assert_eq!(texts(&paper), vec!["um", "dois", "três"]);
}

#[test]
fn backspace_after_a_divider_removes_it_but_stops_at_images_cells_and_the_start() {
    let mut paper = paper(vec![
        BlockKind::paragraph("a"),
        BlockKind::Divider,
        BlockKind::paragraph("b"),
        image(),
        BlockKind::paragraph("c"),
        table(&[&["x"]]),
    ]);
    assert_eq!(
        delete_backward(&mut paper, &caret(at(3, 0)), Unit::Character),
        Some(caret(at(3, 0)))
    );
    assert_eq!(paper.blocks.len(), 5);
    let before = paper.clone();
    assert_eq!(
        delete_backward(&mut paper, &caret(at(5, 0)), Unit::Character),
        None
    );
    assert_eq!(
        delete_backward(&mut paper, &caret(at(1, 0)), Unit::Character),
        None
    );
    assert_eq!(
        delete_backward(&mut paper, &caret(in_cell(6, 0, 0, 0)), Unit::Character),
        None
    );
    assert_eq!(paper, before);
}

#[test]
fn delete_removes_the_next_character_or_word_and_pulls_up_the_next_block() {
    let mut paper = paper(vec![
        BlockKind::paragraph("ção mundo"),
        BlockKind::PageBreak,
        BlockKind::paragraph("fim"),
    ]);
    delete_forward(&mut paper, &caret(at(1, 0)), Unit::Character).unwrap();
    assert_eq!(texts(&paper), vec!["ão mundo", "fim"]);
    delete_forward(&mut paper, &caret(at(1, 0)), Unit::Word).unwrap();
    assert_eq!(texts(&paper), vec!["mundo", "fim"]);
    delete_forward(&mut paper, &caret(at(1, 5)), Unit::Character).unwrap();
    assert_eq!(paper.blocks.len(), 2);
    let after = delete_forward(&mut paper, &caret(at(1, 5)), Unit::Character).unwrap();
    assert_eq!(texts(&paper), vec!["mundofim"]);
    assert_eq!(after, caret(at(1, 5)));
    assert_eq!(
        delete_forward(&mut paper, &caret(at(1, 8)), Unit::Character),
        None
    );
}

#[test]
fn delete_stops_at_the_end_of_a_cell_and_before_an_image() {
    let mut paper = paper(vec![
        BlockKind::paragraph("a"),
        image(),
        table(&[&["x", "y"]]),
    ]);
    assert_eq!(
        delete_forward(&mut paper, &caret(at(1, 1)), Unit::Character),
        None
    );
    assert_eq!(
        delete_forward(&mut paper, &caret(in_cell(3, 0, 0, 1)), Unit::Character),
        None
    );
}

#[test]
fn bold_toggles_on_then_off_over_a_range_that_spans_blocks() {
    let mut paper = paper(vec![
        BlockKind::paragraph("um"),
        code("let x;"),
        BlockKind::paragraph("dois"),
    ]);
    let selection = range(at(3, 2), at(1, 1));
    assert!(!has_flag(&paper, &selection, Flag::Bold));
    toggle_flag(&mut paper, &selection, Flag::Bold).unwrap();
    assert!(rich(&paper, 1).has(1..2, Flag::Bold, false));
    assert!(!rich(&paper, 1).has(0..1, Flag::Bold, false));
    assert!(rich(&paper, 3).has(0..2, Flag::Bold, false));
    assert!(has_flag(&paper, &selection, Flag::Bold));
    toggle_flag(&mut paper, &selection, Flag::Bold).unwrap();
    assert!(!has_flag(&paper, &selection, Flag::Bold));
    assert_eq!(toggle_flag(&mut paper, &caret(at(1, 1)), Flag::Bold), None);
}

#[test]
fn a_mark_that_changes_nothing_reports_no_change() {
    let mut paper = paper(vec![BlockKind::paragraph("ab")]);
    let selection = range(at(1, 0), at(1, 2));
    assert!(apply_mark(&mut paper, &selection, bold()).is_some());
    assert_eq!(apply_mark(&mut paper, &selection, bold()), None);
    let mut only_code = self::paper(vec![code("x")]);
    assert_eq!(
        apply_mark(&mut only_code, &range(at(1, 0), at(1, 1)), bold()),
        None
    );
}

#[test]
fn setting_the_kind_over_a_range_changes_every_text_block_and_keeps_list_levels() {
    let mut paper = paper(vec![
        item(2, "um"),
        BlockKind::paragraph("dois"),
        table(&[&["x"]]),
        BlockKind::heading(1, "três"),
    ]);
    let numbered = BlockKind::ListItem {
        ordered: true,
        level: 0,
        text: RichText::new(""),
    };
    let selection = range(at(1, 1), at(4, 1));
    assert_eq!(
        blocks_in(&paper, &selection),
        vec![BlockId(1), BlockId(2), BlockId(4)]
    );
    set_kind_in(&mut paper, &selection, &numbered).unwrap();
    assert!(matches!(
        paper.blocks[0].kind,
        BlockKind::ListItem {
            ordered: true,
            level: 2,
            ..
        }
    ));
    assert!(matches!(
        paper.blocks[1].kind,
        BlockKind::ListItem {
            ordered: true,
            level: 0,
            ..
        }
    ));
    assert!(matches!(paper.blocks[2].kind, BlockKind::Table { .. }));
    assert!(matches!(
        paper.blocks[3].kind,
        BlockKind::ListItem { ordered: true, .. }
    ));
    assert_eq!(texts(&paper), vec!["um", "dois", "três"]);
    assert_eq!(set_kind_in(&mut paper, &selection, &numbered), None);
    assert_eq!(
        set_kind_in(&mut paper, &selection, &BlockKind::Divider),
        None
    );
}

#[test]
fn autoformat_converts_markdown_prefix_even_with_trailing_text() {
    let mut paper = paper(vec![BlockKind::paragraph("## Escopo do projeto")]);
    assert_eq!(autoformat_at(&mut paper, &caret(at(1, 5))), None);
    let after = autoformat_at(&mut paper, &caret(at(1, 3))).unwrap();
    assert_eq!(after, caret(at(1, 0)));
    assert!(
        matches!(&paper.blocks[0].kind, BlockKind::Heading { level: 2, text } if text.text == "Escopo do projeto")
    );

    let mut paper = self::paper(vec![BlockKind::paragraph("> citação")]);
    autoformat_at(&mut paper, &caret(at(1, 2))).unwrap();
    assert!(matches!(&paper.blocks[0].kind, BlockKind::Quote { text } if text.text == "citação"));
}

#[test]
fn selected_text_joins_blocks_with_line_breaks_and_cells_with_tabs() {
    let paper = paper(vec![
        BlockKind::paragraph("início"),
        BlockKind::Divider,
        table(&[&["a", "b"], &["c", "d"]]),
        BlockKind::paragraph("fim"),
    ]);
    let selection = range(at(1, 4), at(4, 2));
    assert_eq!(selected_text(&paper, &selection), "cio\na\tb\nc\td\nfi");
    assert_eq!(selected_text(&paper, &caret(at(1, 0))), "");
}

#[test]
fn edits_on_an_empty_list_do_nothing() {
    let mut blocks: Vec<Block> = Vec::new();
    let nowhere = caret(at(1, 0));
    assert_eq!(insert(&mut blocks, &nowhere, "x", &[]), None);
    assert_eq!(enter(&mut blocks, &nowhere), None);
    assert_eq!(
        delete_backward(&mut blocks, &nowhere, Unit::Character),
        None
    );
    assert_eq!(delete_forward(&mut blocks, &nowhere, Unit::Character), None);
    assert!(blocks.is_empty());
}

#[test]
fn a_slide_body_is_edited_like_a_paper() {
    let mut blocks = vec![
        Block::new(BlockId(7), BlockKind::paragraph("título")),
        Block::new(BlockId(3), BlockKind::paragraph("texto")),
    ];
    let after = delete_backward(&mut blocks, &caret(at(3, 0)), Unit::Character).unwrap();
    assert_eq!(after, caret(at(7, "título".len())));
    let after = enter(&mut blocks, &after).unwrap();
    insert(&mut blocks, &after, "novo ", &[]).unwrap();
    let texts: Vec<_> = blocks.iter().filter_map(|b| b.kind.text()).collect();
    assert_eq!(texts, vec!["título", "novo texto"]);
}

fn levels(paper: &Paper) -> Vec<Option<u8>> {
    paper
        .blocks
        .iter()
        .map(|b| match b.kind {
            BlockKind::ListItem { level, .. } => Some(level),
            _ => None,
        })
        .collect()
}

#[test]
fn tab_nests_the_selected_list_items_and_shift_tab_brings_them_back() {
    let mut paper = paper(vec![
        item(0, "one"),
        BlockKind::paragraph("text"),
        item(1, "two"),
    ]);
    let all = range(at(1, 0), at(3, 1));
    assert_eq!(indent(&mut paper, &all, false), Some(all));
    assert_eq!(levels(&paper), [Some(1), None, Some(2)]);
    indent(&mut paper, &all, true);
    indent(&mut paper, &all, true);
    assert_eq!(levels(&paper), [Some(0), None, Some(0)]);
    assert_eq!(indent(&mut paper, &all, true), None);
}

#[test]
fn a_list_item_nests_no_deeper_than_the_layout_draws() {
    let mut paper = paper(vec![item(MAX_LIST_LEVEL, "deep")]);
    assert_eq!(indent(&mut paper, &caret(at(1, 0)), false), None);
    assert_eq!(levels(&paper), [Some(MAX_LIST_LEVEL)]);
}

#[test]
fn tab_in_a_paragraph_is_not_an_indent() {
    let mut paper = paper(vec![BlockKind::paragraph("text")]);
    assert_eq!(indent(&mut paper, &caret(at(1, 2)), false), None);
}

#[test]
fn tab_in_a_cell_selects_the_next_cell_and_shift_tab_the_previous_one() {
    let mut paper = paper(vec![table(&[&["a", "bb"], &["c", "d"]])]);
    let next = next_cell(&mut paper, &caret(in_cell(1, 0, 0, 1)), false);
    assert_eq!(next, Some(range(in_cell(1, 0, 1, 0), in_cell(1, 0, 1, 2))));
    let next = next_cell(&mut paper, &caret(in_cell(1, 0, 1, 0)), false);
    assert_eq!(next, Some(range(in_cell(1, 1, 0, 0), in_cell(1, 1, 0, 1))));
    let back = next_cell(&mut paper, &caret(in_cell(1, 1, 0, 0)), true);
    assert_eq!(back, Some(range(in_cell(1, 0, 1, 0), in_cell(1, 0, 1, 2))));
    assert_eq!(
        next_cell(&mut paper, &caret(in_cell(1, 0, 0, 0)), true),
        None
    );
}

#[test]
fn tab_in_the_last_cell_adds_a_row_and_goes_to_its_first_cell() {
    let mut paper = paper(vec![table(&[&["a", "b"]])]);
    let next = next_cell(&mut paper, &caret(in_cell(1, 0, 1, 1)), false);
    assert_eq!(next, Some(caret(in_cell(1, 1, 0, 0))));
    assert_eq!(cells(&paper, 1), [vec!["a", "b"], vec!["", ""]]);
}

#[test]
fn tab_outside_a_table_moves_to_no_cell() {
    let mut paper = paper(vec![BlockKind::paragraph("text")]);
    assert_eq!(next_cell(&mut paper, &caret(at(1, 0)), false), None);
}

#[test]
fn a_callout_keeps_its_text_between_tones_and_ends_like_a_quote() {
    let callout = |tone, text: &str| BlockKind::Callout {
        tone,
        text: RichText::new(text),
    };
    let mut paper = paper(vec![
        BlockKind::paragraph("aviso"),
        callout(CalloutTone::Tip, ""),
    ]);
    set_kind_in(
        &mut paper,
        &caret(at(1, 0)),
        &callout(CalloutTone::Danger, ""),
    )
    .unwrap();
    assert_eq!(paper.blocks[0].kind, callout(CalloutTone::Danger, "aviso"));
    delete_backward(&mut paper, &caret(at(1, 0)), Unit::Character).unwrap();
    assert_eq!(paper.blocks[0].kind, BlockKind::paragraph("aviso"));
    enter(&mut paper, &caret(at(2, 0))).unwrap();
    assert_eq!(paper.blocks[1].kind, BlockKind::paragraph(""));
}

#[test]
fn a_callout_is_written_as_snake_case_and_is_a_note_without_a_tone() {
    let kind: BlockKind =
        serde_json::from_str(r#"{"type":"callout","text":{"text":"a","spans":[]}}"#).unwrap();
    assert_eq!(
        kind,
        BlockKind::Callout {
            tone: CalloutTone::Note,
            text: RichText::new("a"),
        }
    );
    let written = serde_json::to_string(&kind).unwrap();
    assert!(written.starts_with(r#"{"type":"callout","tone":"note""#));
}
