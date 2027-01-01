use cardinal_core::paper::BlockKind;
use cardinal_core::{Diagram, DiagramKind, ElementKind, RichText};

use super::*;

const TODAY: Date = Date {
    year: 2027,
    month: 1,
    day: 1,
};

/// A project with an ER model of one entity and a document that shows it under a heading.
fn file() -> Vec<u8> {
    let mut project = Project::new("Escola");
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "Alunos");
    diagram.add(
        ElementKind::Entity,
        Rect::new(100.0, 100.0, 140.0, 60.0),
        "Aluno",
    );
    let model = project.add_model(diagram);
    let paper = project.add_paper("Relatório");
    let document = project.paper_mut(&paper).unwrap();
    document.push(BlockKind::Heading {
        level: 1,
        text: RichText::new("Matrícula"),
    });
    document.push(BlockKind::Diagram {
        model,
        width: 1.0,
        crop: Default::default(),
    });
    cardinal_core::format::write(&project).unwrap().into_bytes()
}

fn texts(shapes: &[Shape]) -> Vec<String> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text { pieces, .. } => {
                Some(pieces.iter().map(|piece| piece.text.as_str()).collect())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_file_lists_its_diagrams_then_its_documents() {
    let library = Library::open(&file()).unwrap();
    let entries = library.entries();
    let kinds: Vec<_> = entries.iter().map(|entry| entry.kind.as_str()).collect();
    assert_eq!(kinds, ["conceptual", "paper"]);
    assert_eq!(entries[0].name, "Alunos");
    assert_eq!(entries[1].name, "Relatório");
    assert_eq!(library.name(), "Escola");
}

#[test]
fn bytes_that_are_not_a_cardinal_file_do_not_open() {
    assert!(Library::open(b"not a diagram").is_err());
    assert!(Library::open(&[0xff, 0xfe, 0x00]).is_err());
}

#[test]
fn a_scene_in_view_holds_the_entity_name() {
    let mut library = Library::open(&file()).unwrap();
    let model = library.entries()[0].id.clone();
    let view = Rect::new(0.0, 0.0, 400.0, 300.0);
    let shapes = library.scene(&model, view, 1.0, false);
    assert!(texts(&shapes).contains(&"Aluno".to_string()));
}

#[test]
fn a_scene_leaves_out_what_is_outside_the_view() {
    let mut library = Library::open(&file()).unwrap();
    let model = library.entries()[0].id.clone();
    let far = Rect::new(5000.0, 5000.0, 100.0, 100.0);
    let shapes = library.scene(&model, far, 1.0, false);
    assert!(shapes
        .iter()
        .all(|shape| matches!(shape, Shape::Clip { .. } | Shape::Unclip)));
}

#[test]
fn text_too_small_to_read_becomes_a_bar() {
    let mut library = Library::open(&file()).unwrap();
    let model = library.entries()[0].id.clone();
    let view = Rect::new(0.0, 0.0, 400.0, 300.0);
    let shapes = library.scene(&model, view, 0.1, false);
    assert!(texts(&shapes).is_empty());
    assert!(shapes
        .iter()
        .any(|shape| matches!(shape, Shape::Bar { .. })));
}

#[test]
fn the_dark_scene_is_drawn_in_the_dark_palette() {
    let mut library = Library::open(&file()).unwrap();
    let model = library.entries()[0].id.clone();
    let view = Rect::new(0.0, 0.0, 400.0, 300.0);
    let ink = |shapes: &[Shape]| {
        shapes.iter().find_map(|shape| match shape {
            Shape::Text { pieces, .. } => pieces.first().map(|piece| piece.color.clone()),
            _ => None,
        })
    };
    let light = ink(&library.scene(&model, view, 1.0, false));
    let dark = ink(&library.scene(&model, view, 1.0, true));
    assert_eq!(light, Some(css(Palette::light().ink)));
    assert_eq!(dark, Some(css(Palette::dark().ink)));
}

#[test]
fn the_bounds_hold_the_entity() {
    let mut library = Library::open(&file()).unwrap();
    let model = library.entries()[0].id.clone();
    let bounds = library.bounds(&model, false).unwrap();
    assert!(bounds.x <= 100.0 && bounds.right() >= 240.0);
    assert!(bounds.y <= 100.0 && bounds.bottom() >= 160.0);
    assert!(library.bounds("nowhere", false).is_none());
}

#[test]
fn a_document_lays_out_into_svg_pages() {
    let mut library = Library::open(&file()).unwrap();
    let paper = library.entries()[1].id.clone();
    let count = library.lay_out(&paper, false, TODAY).unwrap();
    assert!(count >= 1);
    let page = library.page(0).unwrap();
    assert!(page.starts_with("<svg"));
    let (w, h) = library.page_size(0).unwrap();
    assert!(w > 0.0 && h > w);
    assert!(library.page(count).is_none());
}

#[test]
fn an_unknown_document_is_an_error() {
    let mut library = Library::open(&file()).unwrap();
    assert!(library.lay_out("nowhere", false, TODAY).is_err());
}

#[test]
fn colors_are_written_as_hex_with_alpha() {
    let half = Rgba {
        r: 1.0,
        g: 0.0,
        b: 0.5,
        a: 0.5,
    };
    assert_eq!(css(half), "#ff008080");
}
