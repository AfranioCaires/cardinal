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

fn cover_field(
    key: cardinal_paper::CoverKey,
    x: f32,
    y: f32,
    w: f32,
) -> cardinal_paper::CoverField {
    cardinal_paper::CoverField {
        key,
        page: 0,
        x,
        y,
        w,
        h: 20.0,
        size: 12.0,
    }
}

#[test]
fn a_click_anywhere_on_the_titles_line_edits_it_short_of_a_text_beside_it() {
    use cardinal_paper::CoverKey;
    let title = cover_field(CoverKey::Title, 100.0, 200.0, 120.0);
    let alone = props::title_span(&title, &[title], (72.0, 520.0));
    assert_eq!(alone, (72.0, 520.0));

    let code = cover_field(CoverKey::Code, 400.0, 205.0, 60.0);
    let below = cover_field(CoverKey::Date, 72.0, 300.0, 80.0);
    assert_eq!(
        props::title_span(&title, &[title, code, below], (72.0, 520.0)),
        (72.0, 400.0)
    );
}

#[test]
fn what_is_typed_over_the_cover_keeps_single_spaces_and_skips_an_unchanged_text() {
    use cardinal_paper::CoverKey;
    let paper = paper(vec![]);
    assert_eq!(
        props::typed_over(&paper, CoverKey::Code, "  CNV   7 ", "01.01.2027"),
        Some((props::Field::Code, "CNV 7".into()))
    );
    assert_eq!(
        props::typed_over(&paper, CoverKey::Date, "01.01.2027", "01.01.2027"),
        None
    );
    assert_eq!(
        props::typed_over(&paper, CoverKey::Status, "Final", "01.01.2027"),
        None
    );
}

#[test]
fn an_empty_name_leaves_the_paper_its_own() {
    let mut paper = paper(vec![]);
    assert!(!props::Field::Name.changes(&paper, ""));
    assert!(props::Field::Code.changes(&paper, "A-1"));
    props::Field::Code.set(&mut paper, "A-1".into());
    assert_eq!(props::Field::Code.value(&paper), "A-1");
    assert!(!props::Field::Code.changes(&paper, "A-1"));
}

#[test]
fn a_dragged_handle_leaves_the_diagram_at_the_nearest_width_choice() {
    assert_eq!(props::nearest_width(0.58), 0.5);
    assert_eq!(props::nearest_width(0.7), 0.75);
    assert_eq!(props::nearest_width(1.4), 1.0);
    assert_eq!(props::width_choice(0.75), 1);
    assert_eq!(props::width_choice(0.6), 2);
}

#[test]
fn a_link_to_a_heading_leads_to_it_and_one_to_nothing_is_broken() {
    let paper = paper(vec![
        BlockKind::heading(1, "Vendas"),
        BlockKind::paragraph("Veja [as vendas](#vendas) e [isto](#nada)."),
    ]);
    let project = Project::new("p");
    let text = id(&paper, 1);
    assert_eq!(
        props::follow(&paper, &project, text, Some(6)),
        Some(props::Follow::Block(id(&paper, 0)))
    );
    let Some(props::Follow::Broken { label, target, .. }) =
        props::follow(&paper, &project, text, Some(30))
    else {
        panic!("the second link leads nowhere");
    };
    assert_eq!((label.as_str(), target.as_str()), ("isto", "#nada"));
    assert_eq!(props::follow(&paper, &project, id(&paper, 0), None), None);
}

#[test]
fn the_sections_tab_lists_the_headings_whose_name_holds_the_query_and_a_link_is_written_over_the_words(
) {
    let paper = paper(vec![
        BlockKind::heading(1, "Vendas"),
        BlockKind::heading(2, "Custos"),
        BlockKind::paragraph("Veja as vendas."),
    ]);
    let project = Project::new("p");
    let sections = props::link_options(&paper, &project, props::LinkTab::Section, "VEN");
    let names: Vec<&str> = sections.iter().map(|option| option.name.as_str()).collect();
    assert_eq!(names, ["Vendas"]);
    assert_eq!(sections[0].hint, "H1");
    assert!(props::link_options(&paper, &project, props::LinkTab::Figure, "").is_empty());
    let target = sections[0].target.clone();
    assert_eq!(
        props::linked("Veja as vendas.", &(8..14), "vendas", &target),
        Some(format!("Veja as [vendas]({target})."))
    );
    assert_eq!(props::linked("curto", &(2..40), "x", "#y"), None);
}

#[test]
fn the_look_thumbnails_draw_the_documents_own_labels_and_its_first_text_blocks() {
    let mut paper = Paper::new(ModelId("m1".into()), "Incident");
    paper.props.code = "INC-1".into();
    paper.props.highlight = "47 min".into();
    paper.push(BlockKind::heading(1, "Timeline"));
    paper.push(BlockKind::Diagram {
        model: ModelId("m2".into()),
        width: 1.0,
        crop: DiagramCrop::Whole,
    });
    paper.push(BlockKind::paragraph("Text"));
    let sample = props::aesthetic_sample(&paper);
    assert_eq!(sample.props.highlight, "47 min");
    assert_eq!(sample.props.code, "INC-1");
    assert_eq!(sample.blocks.len(), 2, "the diagram is left out");
}
