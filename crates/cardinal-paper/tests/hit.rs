#![allow(clippy::unwrap_used, clippy::expect_used)] // Helpers outside #[test] build fixtures and should fail loudly.

use cardinal_core::model::RichText;
use cardinal_core::paper::selection::{Position, Selection, Target};
use cardinal_core::paper::{BlockId, BlockKind, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_paper::{compile, to_typst, Aesthetic, Date, Labels, Pages, Session, TextMap};

const TODAY: Date = Date {
    year: 2026,
    month: 12,
    day: 4,
};

fn svg(_: &ModelId, _: &DiagramCrop) -> Option<Vec<u8>> {
    None
}

fn paper(blocks: Vec<BlockKind>) -> Paper {
    let mut paper = Paper::new(ModelId("m1".into()), "Documento");
    for block in blocks {
        paper.push(block);
    }
    paper
}

fn lay_out(paper: &Paper, look: &str) -> (Pages, TextMap) {
    let aesthetic = Aesthetic::builtin(look).unwrap().unwrap();
    let markup = to_typst(
        paper,
        &Project::new("p"),
        &aesthetic,
        &Labels::default(),
        &svg,
    );
    let pages = compile(&markup, TODAY).unwrap();
    let map = pages.text_map();
    (pages, map)
}

fn id(paper: &Paper, index: usize) -> BlockId {
    paper.blocks[index].id
}

/// Clicks in the middle of the caret at `position` and returns where the click lands.
fn click_on_caret(map: &TextMap, position: Position) -> Position {
    let caret = map
        .caret(&position)
        .unwrap_or_else(|| panic!("no caret at {position:?}"));
    map.position_at(caret.page, caret.x, caret.y + caret.h / 2.0)
        .unwrap()
}

#[test]
fn a_footnote_is_written_at_the_foot_of_the_page() {
    let mut text = RichText::new("Claim here.");
    let caret = text.add_note(5..5).unwrap();
    assert!(text.replace(caret..caret, "the source", &[]));
    let tail = text.text.len();
    let empty = text.add_note(tail..tail).unwrap();
    let paper = paper(vec![
        BlockKind::Paragraph { text: text.clone() },
        BlockKind::paragraph("Below."),
    ]);
    for look in Aesthetic::builtin_slugs() {
        let (_, map) = lay_out(&paper, look);
        let target = Target::Block(id(&paper, 0));
        let notes = text.notes();
        let body = notes[0].body.clone();
        let foot = map.caret(&Position::new(target, body.start + 2)).unwrap();
        let line = map.caret(&Position::new(target, 1)).unwrap();
        assert!(foot.y > line.y + 100.0, "{look}: {foot:?} {line:?}");
        // Inside each note, both sides of its number and the plain text all click back to themselves.
        let offsets = (0..5).chain(body.start..=body.end).chain([
            notes[0].full.end,
            notes[0].full.end + 1,
            empty,
            notes[1].full.end,
        ]);
        for offset in offsets {
            let position = Position::new(target, offset);
            assert_eq!(click_on_caret(&map, position), position, "{look}: {offset}");
        }
        let below = map.caret(&Position::new(target, body.start)).unwrap();
        assert_eq!(
            map.note_at(below.page, below.x, below.y + below.h / 2.0),
            Some(Position::new(target, body.start))
        );
    }
}

/// Every character boundary of `target`'s text.
fn boundaries(text: &str) -> Vec<usize> {
    (0..=text.len())
        .filter(|i| text.is_char_boundary(*i))
        .collect()
}

fn assert_round_trips(map: &TextMap, target: Target, text: &str) {
    for offset in boundaries(text) {
        let position = Position::new(target, offset);
        assert_eq!(
            click_on_caret(map, position),
            position,
            "offset {offset} of {text:?}"
        );
    }
}

#[test]
fn every_caret_of_a_paragraph_clicks_back_to_its_offset_in_every_aesthetic() {
    let text = "Ação rápida — café, pão e 🙂 sem fim.";
    let paper = paper(vec![BlockKind::paragraph(text)]);
    for look in Aesthetic::builtin_slugs() {
        let (_, map) = lay_out(&paper, look);
        assert_round_trips(&map, Target::Block(id(&paper, 0)), text);
    }
}

#[test]
fn a_wrapped_paragraph_round_trips_across_its_lines() {
    let text = "Cada linha desta frase longa quebra em outra linha da página, e o cursor precisa achar o byte certo \
                em qualquer uma delas, inclusive nas que o Typst justifica e hifeniza conforme o idioma escolhido.";
    let paper = paper(vec![BlockKind::paragraph(text)]);
    for look in ["especime", "academico"] {
        let (_, map) = lay_out(&paper, look);
        let target = Target::Block(id(&paper, 0));
        assert!(
            map.lines().iter().filter(|l| l.target == target).count() > 1,
            "{look}"
        );
        assert_round_trips(&map, target, text);
    }
}

#[test]
fn a_heading_maps_to_its_own_line_and_not_to_the_table_of_contents() {
    let paper = paper(vec![
        BlockKind::Toc,
        BlockKind::PageBreak,
        BlockKind::heading(1, "Introdução"),
        BlockKind::paragraph("Texto."),
    ]);
    let (pages, map) = lay_out(&paper, "especime");
    let heading = id(&paper, 2);
    let mark = pages
        .block_marks()
        .into_iter()
        .find(|m| m.block == heading)
        .unwrap();
    let target = Target::Block(heading);
    let lines: Vec<_> = map.lines().iter().filter(|l| l.target == target).collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].page, mark.page);
    assert_round_trips(&map, target, "Introdução");
}

#[test]
fn empty_texts_still_have_a_caret() {
    let paper = paper(vec![
        BlockKind::heading(2, ""),
        BlockKind::paragraph(""),
        BlockKind::ListItem {
            ordered: false,
            level: 0,
            text: RichText::new(""),
        },
        BlockKind::Code {
            lang: String::new(),
            text: String::new(),
        },
        BlockKind::paragraph("fim"),
    ]);
    let (_, map) = lay_out(&paper, "especime");
    let mut last_y = f32::MIN;
    for index in 0..4 {
        let position = Position::new(Target::Block(id(&paper, index)), 0);
        let caret = map.caret(&position).unwrap();
        assert!(caret.h > 4.0, "block {index}");
        assert!(caret.y > last_y, "block {index} is below the one before");
        last_y = caret.y;
        assert_eq!(click_on_caret(&map, position), position);
    }
}

#[test]
fn table_cells_map_to_their_own_targets() {
    let rows = vec![
        vec![RichText::new("Coluna"), RichText::new("Tipo")],
        vec![RichText::new("preço"), RichText::new("")],
        vec![RichText::new("nome"), RichText::new("texto")],
    ];
    let paper = paper(vec![BlockKind::Table { rows: rows.clone() }]);
    let (_, map) = lay_out(&paper, "especime");
    let block = id(&paper, 0);
    for (row, cells) in rows.iter().enumerate() {
        for (column, cell) in cells.iter().enumerate() {
            let target = Target::Cell { block, row, column };
            assert_round_trips(&map, target, &cell.text);
        }
    }
}

#[test]
fn list_items_and_quotes_round_trip() {
    let paper = paper(vec![
        BlockKind::ListItem {
            ordered: true,
            level: 0,
            text: RichText::new("primeiro item"),
        },
        BlockKind::ListItem {
            ordered: true,
            level: 1,
            text: RichText::new("item aninhado"),
        },
        BlockKind::Quote {
            text: RichText::new("Uma citação."),
        },
    ]);
    let (_, map) = lay_out(&paper, "especime");
    assert_round_trips(&map, Target::Block(id(&paper, 0)), "primeiro item");
    assert_round_trips(&map, Target::Block(id(&paper, 1)), "item aninhado");
    assert_round_trips(&map, Target::Block(id(&paper, 2)), "Uma citação.");
}

#[test]
fn a_code_block_maps_each_line_even_past_an_empty_one() {
    let code = "fn main() {\n\n    let x = \"ç\";\n}";
    let paper = paper(vec![BlockKind::Code {
        lang: "rust".into(),
        text: code.into(),
    }]);
    let (_, map) = lay_out(&paper, "especime");
    let target = Target::Block(id(&paper, 0));
    for offset in boundaries(code) {
        // The empty line shows nothing to click on.
        if offset == 12 {
            continue;
        }
        let position = Position::new(target, offset);
        assert_eq!(click_on_caret(&map, position), position, "offset {offset}");
    }
}

#[test]
fn a_link_label_maps_to_its_bytes_and_its_syntax_stays_hidden() {
    let text = "veja [o escopo](#escopo) agora";
    let paper = paper(vec![
        BlockKind::paragraph(text),
        BlockKind::heading(1, "Escopo"),
    ]);
    let (_, map) = lay_out(&paper, "especime");
    let target = Target::Block(id(&paper, 0));
    for offset in [0, 3, 5, 7, 10, 14, 27, 30] {
        let position = Position::new(target, offset);
        assert_eq!(click_on_caret(&map, position), position, "offset {offset}");
    }
    let x = |offset| map.caret(&Position::new(target, offset)).unwrap().x;
    assert!((x(5) - x(6)).abs() < 0.01);
    assert!((x(14) - x(24)).abs() < 0.01);
    assert!(x(7) > x(6));
}

#[test]
fn clicks_beside_and_below_the_text_land_on_the_nearest_line() {
    let paper = paper(vec![
        BlockKind::heading(1, "Curto"),
        BlockKind::paragraph("Um parágrafo."),
    ]);
    let (_, map) = lay_out(&paper, "especime");
    let heading = Target::Block(id(&paper, 0));
    let body = Target::Block(id(&paper, 1));
    let line = map.caret(&Position::new(heading, 0)).unwrap();
    let middle = line.y + line.h / 2.0;
    assert_eq!(
        map.position_at(line.page, 1.0, middle),
        Some(Position::new(heading, 0))
    );
    assert_eq!(
        map.position_at(line.page, 500.0, middle),
        Some(Position::new(heading, 5))
    );
    let end = map.caret(&Position::new(body, 0)).unwrap();
    assert_eq!(
        map.position_at(end.page, 400.0, end.y + 300.0),
        Some(Position::new(body, "Um parágrafo.".len()))
    );
}

#[test]
fn a_selection_across_blocks_gets_a_box_per_line() {
    let paper = paper(vec![
        BlockKind::paragraph("primeiro bloco"),
        BlockKind::paragraph("segundo bloco"),
    ]);
    let (_, map) = lay_out(&paper, "especime");
    let first = Target::Block(id(&paper, 0));
    let second = Target::Block(id(&paper, 1));
    let selection = Selection::new(Position::new(second, 7), Position::new(first, 9));
    let boxes = map.selection(&paper, &selection);
    assert_eq!(boxes.len(), 2);
    let start = map.caret(&Position::new(first, 9)).unwrap();
    let end = map.caret(&Position::new(second, 7)).unwrap();
    assert!((boxes[0].x - start.x).abs() < 0.01);
    assert!(boxes[0].w > 0.0);
    assert!((boxes[1].x + boxes[1].w - end.x).abs() < 0.01);
    assert!(boxes[1].y > boxes[0].y);
}

#[test]
fn down_goes_to_the_next_line_and_to_the_cell_below_in_a_table() {
    let paper = paper(vec![
        BlockKind::paragraph("acima"),
        BlockKind::Table {
            rows: vec![
                vec![RichText::new("a"), RichText::new("b")],
                vec![RichText::new("c"), RichText::new("d")],
            ],
        },
    ]);
    let (_, map) = lay_out(&paper, "especime");
    let block = id(&paper, 1);
    let cell = |row, column| Target::Cell { block, row, column };
    let b = Position::new(cell(0, 1), 0);
    let x = map.caret(&b).unwrap().x;
    assert_eq!(
        map.vertical(&b, x, true),
        Some(Position::new(cell(1, 1), 0))
    );
    let c = Position::new(cell(1, 0), 1);
    let x = map.caret(&c).unwrap().x;
    assert_eq!(
        map.vertical(&c, x, false),
        Some(Position::new(cell(0, 0), 1))
    );
    let top = Position::new(Target::Block(id(&paper, 0)), 0);
    let x = map.caret(&b).unwrap().x;
    assert_eq!(map.vertical(&top, x, true), Some(b));
    let x = map.caret(&top).unwrap().x;
    assert_eq!(map.vertical(&top, x, false), None);
}

#[test]
fn clicks_in_the_right_column_of_the_academic_look_stay_in_it() {
    let mut blocks = Vec::new();
    for i in 0..80 {
        blocks.push(BlockKind::paragraph(&format!(
            "Parágrafo {i} com texto bastante para ocupar algumas linhas da coluna estreita."
        )));
    }
    let paper = paper(blocks);
    let (pages, map) = lay_out(&paper, "academico");
    let (width, _) = pages.page_size(0).unwrap();
    let right: Vec<_> = map
        .lines()
        .iter()
        .filter(|l| l.left() > width / 2.0)
        .collect();
    assert!(right.len() > 10);
    for line in right {
        let y = line.bottom + 1.0;
        let hit = map.position_at(line.page, line.left() + 5.0, y).unwrap();
        let caret = map.caret(&hit).unwrap();
        assert!(caret.x > width / 2.0, "{hit:?}");
    }
}

#[test]
fn a_session_lays_out_an_edit_like_a_fresh_compile() {
    let mut paper = paper(vec![
        BlockKind::heading(1, "Título"),
        BlockKind::paragraph("Antes"),
    ]);
    let aesthetic = Aesthetic::builtin("especime").unwrap().unwrap();
    let project = Project::new("p");
    let markup = |paper: &Paper| to_typst(paper, &project, &aesthetic, &Labels::default(), &svg);
    let mut session = Session::new(&markup(&paper), TODAY).unwrap();
    session.compile(&markup(&paper)).unwrap();
    paper.blocks[1].kind = BlockKind::paragraph("Depois de editar");
    paper.push(BlockKind::paragraph("Novo bloco"));
    let edited = markup(&paper);
    let incremental = session.compile(&edited).unwrap();
    let fresh = compile(&edited, TODAY).unwrap();
    assert_eq!(incremental.text(), fresh.text());
    assert_eq!(incremental.text_map(), fresh.text_map());
}

#[test]
fn a_session_does_not_compile_a_layout_no_longer_wanted() {
    let paper = paper(vec![BlockKind::paragraph("Antes")]);
    let aesthetic = Aesthetic::builtin("especime").unwrap().unwrap();
    let markup = to_typst(
        &paper,
        &Project::new("p"),
        &aesthetic,
        &Labels::default(),
        &svg,
    );
    let mut session = Session::new(&markup, TODAY).unwrap();
    assert!(session.compile_if(&markup, || false).is_none());
    assert!(session.compile_if(&markup, || true).unwrap().is_ok());
}

/// Widths of a monospaced font of 5 points, for edits drawn ahead of Typst.
fn five_points(text: &str, _: &cardinal_paper::Ink) -> Vec<(usize, f32)> {
    let mut stops = vec![(0, 0.0)];
    for (i, (at, c)) in text.char_indices().enumerate() {
        stops.push((at + c.len_utf8(), (i + 1) as f32 * 5.0));
    }
    stops
}

#[test]
fn typing_mid_line_moves_the_rest_of_the_line_by_the_typed_width() {
    let before = "Alpha beta gamma";
    let paper = paper(vec![BlockKind::paragraph(before)]);
    let (_, map) = lay_out(&paper, "especime");
    let target = Target::Block(id(&paper, 0));
    let after = "Alpha XYbeta gamma";
    let (edited, edit) = map.edited(target, before, after, five_points).unwrap();
    let old = |offset| map.caret(&Position::new(target, offset)).unwrap();
    let new = |offset| edited.caret(&Position::new(target, offset)).unwrap();
    assert_eq!(edit.inserted, "XY");
    assert_eq!(edit.from_x, old(6).x);
    assert!((new(8).x - old(6).x - 10.0).abs() < 0.01);
    assert!((new(after.len()).x - old(before.len()).x - 10.0).abs() < 0.01);
    assert_eq!(new(3).x, old(3).x);
    assert!(edit.ink.size > 0.0 && !edit.ink.family.is_empty());
}

#[test]
fn deleting_mid_line_pulls_the_rest_of_the_line_back() {
    let before = "Alpha beta gamma";
    let paper = paper(vec![BlockKind::paragraph(before)]);
    let (_, map) = lay_out(&paper, "especime");
    let target = Target::Block(id(&paper, 0));
    let after = "Alpha gamma";
    let (edited, edit) = map.edited(target, before, after, five_points).unwrap();
    let old = |offset| map.caret(&Position::new(target, offset)).unwrap();
    let new = |offset| edited.caret(&Position::new(target, offset)).unwrap();
    assert!(edit.inserted.is_empty());
    assert_eq!(new(6).x, old(6).x);
    let removed = old(11).x - old(6).x;
    assert!((new(after.len()).x - (old(before.len()).x - removed)).abs() < 0.01);
}

#[test]
fn an_unchanged_text_has_no_edit_to_draw() {
    let text = "Alpha beta";
    let paper = paper(vec![BlockKind::paragraph(text)]);
    let (_, map) = lay_out(&paper, "especime");
    let target = Target::Block(id(&paper, 0));
    assert!(map.edited(target, text, text, five_points).is_none());
}
