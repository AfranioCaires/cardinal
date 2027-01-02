use cardinal_core::project::Project;
use cardinal_core::{Diagram, DiagramKind};

use super::super::Board;

/// A file with two diagrams, the first with a view, and a document.
fn open() -> Board {
    let mut project = Project::new("Loja");
    let first = project.add_model(Diagram::new(DiagramKind::Conceptual, "Vendas"));
    project.add_model(Diagram::new(DiagramKind::Flowchart, "Entrega"));
    project.add_paper("Relatório");
    let bytes = cardinal_core::format::write(&project).unwrap().into_bytes();
    let mut board = Board::open(&bytes, &first.0).unwrap();
    board.set_room((1440.0, 900.0), (0.0, 0.0));
    board
}

fn rows(board: &Board) -> Vec<(String, String, bool)> {
    board
        .project_rows()
        .into_iter()
        .map(|row| (row.row.to_string(), row.label, row.open))
        .collect()
}

#[test]
fn the_panel_lists_the_diagrams_then_the_documents_then_the_presentations() {
    let board = open();
    let listed: Vec<(String, String)> = rows(&board)
        .into_iter()
        .map(|(row, label, _)| (row, label))
        .collect();
    let labels: Vec<&str> = listed.iter().map(|(_, label)| label.as_str()).collect();
    assert_eq!(labels.len(), 6);
    assert_eq!(labels[1], "Vendas");
    assert_eq!(labels[2], "Entrega");
    assert_eq!(labels[4], "Relatório");
    assert_eq!(listed.iter().filter(|(row, _)| row == "section").count(), 3);
    assert!(rows(&board)[1].2);
}

#[test]
fn picking_another_diagram_shows_it_and_a_document_is_left_to_the_page() {
    let mut board = open();
    let second = board.doc.models()[1].0.clone();
    let paper = board.doc.papers()[0].0.clone();
    assert!(board.open_model(&second.0, ""));
    assert_eq!(board.doc.active_model, second);
    assert_eq!(board.doc.diagram.kind, DiagramKind::Flowchart);
    assert!(!board.open_model(&paper.0, ""));
    assert_eq!(board.doc.active_model, second);
}

#[test]
fn a_renamed_diagram_keeps_its_new_name_and_a_blank_name_is_refused() {
    let mut board = open();
    let second = board.doc.models()[1].0.clone();
    assert!(board.rename_item(&second.0, "  Frete "));
    assert!(!board.rename_item(&second.0, "   "));
    assert_eq!(board.doc.models()[1].2, "Frete");
    let shown = board.doc.active_model.clone();
    assert!(board.rename_item(&shown.0, "Pedidos"));
    assert_eq!(board.doc.diagram.name, "Pedidos");
}

#[test]
fn an_added_diagram_is_shown_and_an_added_document_is_not() {
    let mut board = open();
    let id = board.add_item("state").unwrap();
    assert_eq!(board.doc.active_model.0, id);
    assert_eq!(board.doc.diagram.kind, DiagramKind::State);
    let paper = board.add_item("paper").unwrap();
    assert_eq!(board.doc.papers().len(), 2);
    assert_eq!(board.doc.open_item().0, id);
    assert!(board
        .doc
        .project_ref()
        .paper(&cardinal_core::project::ModelId(paper))
        .is_some());
    assert!(board.add_item("no such kind").is_none());
}

#[test]
fn a_duplicated_diagram_is_a_copy_shown_after_the_others() {
    let mut board = open();
    let first = board.doc.active_model.clone();
    let copy = board.duplicate_item(&first.0).unwrap();
    assert_eq!(board.doc.models().len(), 3);
    assert_eq!(board.doc.active_model.0, copy);
    assert_ne!(board.doc.diagram.name, "Vendas");
}

#[test]
fn removing_asks_first_and_the_last_diagram_stays() {
    let mut board = open();
    let first = board.doc.active_model.clone();
    let second = board.doc.models()[1].0.clone();
    assert!(board.removal(&first.0).is_some());
    assert!(board.remove_item(&first.0));
    assert_eq!(board.doc.active_model, second);
    assert!(board.removal(&second.0).is_none());
    assert!(!board.remove_item(&second.0));
    assert_eq!(board.doc.models().len(), 1);
}
