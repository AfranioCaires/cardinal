use super::*;
use crate::model::{Flag, Mark};
use crate::paper::selection::Position;
use crate::paper::{typing, BlockId, Paper};
use crate::project::ModelId;

fn paper(kinds: Vec<BlockKind>) -> Paper {
    let mut paper = Paper::new(ModelId("m1".into()), "doc");
    for kind in kinds {
        paper.push(kind);
    }
    paper
}

#[test]
fn a_footnote_survives_a_copy_and_paste() {
    let mut text = RichText::new("claim");
    let caret = text.add_note(5..5).unwrap();
    text.replace(caret..caret, "source", &[]);
    let mut source = Paper::new(ModelId("m1".into()), "doc");
    let block = source.push(BlockKind::Paragraph { text: text.clone() });
    let selection = Selection::new(
        Position::new(Target::Block(block), 0),
        Position::new(Target::Block(block), text.text.len()),
    );
    assert_eq!(
        from_html(&to_html(&source, &selection)),
        vec![BlockKind::Paragraph { text }]
    );
}

fn bold(text: &str, range: Range<usize>) -> RichText {
    let mut rich = RichText::new(text);
    rich.mark(range, Mark::Set(Flag::Bold, true));
    rich
}

fn item(ordered: bool, level: u8, text: &str) -> BlockKind {
    BlockKind::ListItem {
        ordered,
        level,
        text: RichText::new(text),
    }
}

fn all(paper: &Paper) -> Selection {
    typing_all(paper)
}

fn typing_all(paper: &Paper) -> Selection {
    super::super::selection::select_all(paper).unwrap()
}

#[test]
fn a_selection_copies_as_html_with_its_headings_lists_and_styles() {
    let paper = paper(vec![
        BlockKind::heading(2, "Title"),
        BlockKind::Paragraph {
            text: bold("one two", 4..7),
        },
        item(false, 0, "a"),
        item(false, 1, "b"),
        item(true, 0, "c"),
    ]);
    assert_eq!(
        to_html(&paper, &all(&paper)),
        "<h2>Title</h2><p>one <b>two</b></p><ul><li>a</li><ul><li>b</li></ul></ul><ol><li>c</li></ol>"
    );
}

#[test]
fn a_partial_selection_copies_only_the_selected_bytes_escaped() {
    let paper = paper(vec![BlockKind::paragraph("a <b> & c")]);
    let selection = Selection::new(
        Position::new(Target::Block(BlockId(1)), 2),
        Position::new(Target::Block(BlockId(1)), 7),
    );
    assert_eq!(to_html(&paper, &selection), "<p>&lt;b&gt; &amp;</p>");
}

#[test]
fn a_link_to_a_figure_copies_as_an_anchor() {
    let paper = paper(vec![BlockKind::paragraph(
        "see [the model](#fig:Sales) now",
    )]);
    assert_eq!(
        to_html(&paper, &all(&paper)),
        "<p>see <a href=\"#fig:Sales\">the model</a> now</p>"
    );
}

#[test]
fn table_cells_copy_as_a_table() {
    let paper = paper(vec![BlockKind::Table {
        rows: vec![
            vec![RichText::new("a"), RichText::new("b")],
            vec![RichText::new("c"), RichText::new("d")],
        ],
    }]);
    assert_eq!(
        to_html(&paper, &all(&paper)),
        "<table><tr><td>a</td><td>b</td></tr><tr><td>c</td><td>d</td></tr></table>"
    );
}

#[test]
fn google_docs_html_pastes_as_headings_paragraphs_and_styled_text() {
    let html = r#"<meta charset="utf-8"><b style="font-weight:normal;" id="docs-internal-guid-1"><h1 dir="ltr"><span style="font-size:20pt;color:#000000;font-weight:400">Plan</span></h1><p dir="ltr"><span style="color:#000000;font-weight:700;">Bold</span><span style="color:#000000;font-weight:400;"> and </span><span style="font-style:italic;color:#ff0000;">red</span></p></b>"#;
    let blocks = from_html(html);
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0], BlockKind::heading(1, "Plan"));
    let BlockKind::Paragraph { text } = &blocks[1] else {
        panic!("expected a paragraph: {:?}", blocks[1]);
    };
    assert_eq!(text.text, "Bold and red");
    assert!(text.has(0..4, Flag::Bold, false));
    assert!(!text.has(4..9, Flag::Bold, false));
    assert!(text.has(9..12, Flag::Italic, false));
    assert_eq!(text.color(9..12), Some(Color(255, 0, 0, 255)));
    assert_eq!(text.color(0..4), None);
}

#[test]
fn nested_lists_paste_with_their_levels_and_numbering() {
    let html = "<ul><li>a</li><ul><li>b</li></ul></ul><ol><li aria-level=\"3\">c</li></ol>";
    assert_eq!(
        from_html(html),
        vec![item(false, 0, "a"), item(false, 1, "b"), item(true, 2, "c")]
    );
}

#[test]
fn scripts_styles_and_unknown_markup_are_dropped() {
    let html = "<html><head><style>p{color:red}</style><title>x</title></head><body>\
        <script>alert(1)</script><p onclick=\"evil()\" class=\"c\">safe <img src=x onerror=y>text</p>\
        <!-- note --></body></html>";
    assert_eq!(from_html(html), vec![BlockKind::paragraph("safe text")]);
}

#[test]
fn only_links_inside_the_project_are_kept() {
    let html =
        "<p><a href=\"https://example.com\">site</a> and <a href=\"#fig:Sales\">figure</a></p>";
    assert_eq!(
        from_html(html),
        vec![BlockKind::paragraph("site and [figure](#fig:Sales)")]
    );
}

#[test]
fn entities_and_white_space_read_as_a_browser_shows_them() {
    let html = "<p>  a&nbsp;&amp;\n  b &#233;&#x41;</p><pre>x  y\nz</pre>";
    assert_eq!(
        from_html(html),
        vec![
            BlockKind::paragraph("a & b éA"),
            BlockKind::Code {
                lang: String::new(),
                text: "x  y\nz".into()
            }
        ]
    );
}

#[test]
fn copied_html_pastes_back_as_the_same_blocks() {
    let kinds = vec![
        BlockKind::heading(2, "Title"),
        BlockKind::Paragraph {
            text: bold("one two", 4..7),
        },
        item(true, 1, "b"),
        BlockKind::Quote {
            text: RichText::new("said"),
        },
        BlockKind::Callout {
            tone: crate::paper::CalloutTone::Warning,
            text: RichText::new("careful"),
        },
    ];
    let source = paper(kinds.clone());
    assert_eq!(from_html(&to_html(&source, &all(&source))), kinds);
}

#[test]
fn pasted_blocks_split_the_paragraph_at_the_caret_and_keep_their_kinds() {
    let mut target = paper(vec![BlockKind::paragraph("startend")]);
    let caret = Selection::caret(Position::new(Target::Block(BlockId(1)), 5));
    let pasted = vec![
        BlockKind::Paragraph {
            text: bold("Bold", 0..4),
        },
        BlockKind::heading(2, "Head"),
    ];
    let after = typing::insert_blocks(&mut target, &caret, &pasted).unwrap();
    let texts: Vec<_> = target.blocks.iter().filter_map(|b| b.kind.text()).collect();
    assert_eq!(texts, ["startBold", "Headend"]);
    assert!(matches!(
        target.blocks[1].kind,
        BlockKind::Heading { level: 2, .. }
    ));
    let first = target.blocks[0].kind.rich().unwrap();
    assert!(first.has(5..9, Flag::Bold, false));
    assert!(!first.has(0..5, Flag::Bold, false));
    assert_eq!(
        after,
        Selection::caret(Position::new(Target::Block(target.blocks[1].id), 4))
    );
}

#[test]
fn a_pasted_heading_turns_an_empty_paragraph_into_a_heading() {
    let mut target = paper(vec![BlockKind::paragraph("")]);
    let caret = Selection::caret(Position::new(Target::Block(BlockId(1)), 0));
    typing::insert_blocks(&mut target, &caret, &[BlockKind::heading(1, "Title")]).unwrap();
    assert_eq!(target.blocks[0].kind, BlockKind::heading(1, "Title"));
}

#[test]
fn blocks_pasted_in_a_table_cell_go_in_as_lines_of_text() {
    let mut target = paper(vec![BlockKind::Table {
        rows: vec![vec![RichText::new("")]],
    }]);
    let cell = Target::Cell {
        block: BlockId(1),
        row: 0,
        column: 0,
    };
    let caret = Selection::caret(Position::new(cell, 0));
    let pasted = vec![BlockKind::paragraph("a"), BlockKind::heading(1, "b")];
    typing::insert_blocks(&mut target, &caret, &pasted).unwrap();
    assert_eq!(super::super::selection::text(&target, cell), Some("a\nb"));
}
