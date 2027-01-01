use cardinal_core::project::Project;
use cardinal_core::{Diagram, DiagramKind, Point};
use cardinal_editor::library::Item;
use cardinal_editor::services::service_shape;

use super::super::Board;

/// A board on a `kind` diagram holding one storage bucket, named `name`.
fn board(kind: DiagramKind, name: &str) -> Board {
    let mut diagram = Diagram::new(kind, "d");
    let bucket = cardinal_core::shapes::def("sys_bucket").unwrap();
    let id = cardinal_core::edit::create_shape(&mut diagram, bucket, Point::new(0.0, 0.0));
    diagram.get_mut(id).unwrap().text = name.to_string();
    let bytes = cardinal_core::format::write(&Project::single(diagram))
        .unwrap()
        .into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    board.set_room((1440.0, 900.0), (0.0, 0.0));
    board
}

#[test]
fn only_kinds_with_services_offer_the_icons_drawer() {
    assert_eq!(
        board(DiagramKind::SystemDesign, "").drawers(),
        ["library", "icons"]
    );
    assert_eq!(board(DiagramKind::Free, "").drawers(), ["library", "icons"]);
    assert_eq!(board(DiagramKind::Flowchart, "").drawers(), ["library"]);
}

#[test]
fn the_icons_sheet_counts_every_set_and_filters_by_the_picked_one() {
    let board = board(DiagramKind::SystemDesign, "");
    let all = board.icons("", 0, &[]);
    assert_eq!(all.chips.len(), 7);
    assert!(all.chips[0].on);
    let sum: usize = all.chips[1..].iter().map(|chip| chip.count).sum();
    assert_eq!(all.chips[0].count, sum);
    assert_eq!(all.cells.len(), sum);
    assert!(all.project.is_some());
    let aws = board.icons("fila", 2, &[]);
    assert!(aws.chips[2].on);
    assert!(aws.cells.iter().all(|cell| cell.id.starts_with("aws/")));
    assert!(aws.cells.iter().any(|cell| cell.id == "aws/sqs"));
    assert!(aws.project.is_none());
    assert!(board.icons("zzzzqqqq", 0, &[]).none);
}

#[test]
fn recent_icons_show_only_while_browsing_and_skip_unknown_ids() {
    let board = board(DiagramKind::SystemDesign, "");
    let recent = vec!["aws/s3".to_string(), "nope/none".to_string()];
    let browsing = board.icons("", 0, &recent);
    assert_eq!(browsing.recent.len(), 1);
    assert_eq!(browsing.recent[0].id, "aws/s3");
    assert!(board.icons("s3", 0, &recent).recent.is_empty());
}

#[test]
fn an_icon_lands_in_the_middle_of_the_canvas_as_one_undo_step() {
    let mut board = board(DiagramKind::SystemDesign, "");
    let before = board.doc().diagram.elements.len();
    assert!(board.insert_icon("aws/s3"));
    let id = board.doc().selection[0];
    let element = board.doc().diagram.get(id).unwrap();
    assert_eq!(service_shape(element), Some("sys_bucket"));
    assert_eq!(board.doc().diagram.elements.len(), before + 1);
    assert!(!board.insert_icon("nope/none"));
    assert!(board.undo());
    assert_eq!(board.doc().diagram.elements.len(), before);
}

#[test]
fn a_picked_shape_takes_the_next_icon_as_its_service() {
    let mut board = board(DiagramKind::SystemDesign, "");
    let id = board.doc().diagram.elements[0].id;
    board.pick_service(id);
    let picking = board.icons("", 0, &[]).picking.unwrap();
    assert!(!picking.is_empty());
    assert!(!board.insert_icon("aws/s3"));
    assert_eq!(board.doc().diagram.elements.len(), 1);
    assert_eq!(board.doc().diagram.get(id).unwrap().text, "Amazon S3");
    assert!(board.icons("", 0, &[]).picking.is_none());
}

#[test]
fn cancelling_the_pick_places_icons_again() {
    let mut board = board(DiagramKind::SystemDesign, "");
    let id = board.doc().diagram.elements[0].id;
    board.pick_service(id);
    board.cancel_pick_service();
    assert!(board.insert_icon("aws/s3"));
    assert_eq!(board.doc().diagram.elements.len(), 2);
}

#[test]
fn the_icon_svg_is_the_bundled_source() {
    let board = board(DiagramKind::SystemDesign, "");
    assert!(board.icon_svg("aws/s3").unwrap().contains("<svg"));
    assert!(board.icon_svg("nope/none").is_none());
}

fn library(board: &Board) -> String {
    let diagram = &board.doc().diagram;
    let ids: Vec<_> = diagram.elements.iter().map(|e| e.id).collect();
    let item = Item::from_selection(diagram, &ids, "Balde".into()).unwrap();
    serde_json::to_string(&vec![item]).unwrap()
}

#[test]
fn library_rows_fit_each_item_in_its_preview() {
    let board = board(DiagramKind::SystemDesign, "Fotos");
    let rows = board.library_rows(&library(&board), false);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Balde");
    assert!(rows[0].view[2] > 0.0 && rows[0].view[2] <= 1.0);
    assert!(!rows[0].shapes.is_empty());
    assert!(board.library_rows("not json", true).is_empty());
}

#[test]
fn a_library_item_lands_as_fresh_elements_selected_in_one_undo_step() {
    let mut board = board(DiagramKind::SystemDesign, "Fotos");
    let text = library(&board);
    assert!(board.insert_library(&text, 0));
    let diagram = &board.doc().diagram;
    assert_eq!(diagram.elements.len(), 2);
    let copy = board.doc().selection[0];
    assert_ne!(copy, diagram.elements[0].id);
    assert_eq!(diagram.get(copy).unwrap().text, "Fotos");
    assert!(!board.insert_library(&text, 5));
    assert!(board.undo());
    assert_eq!(board.doc().diagram.elements.len(), 1);
}

#[test]
fn the_inspector_names_the_service_and_the_format_bar_offers_to_pick_it() {
    let mut board = board(DiagramKind::SystemDesign, "");
    let id = board.doc().diagram.elements[0].id;
    board.doc.select(vec![id]);
    let sections = serde_json::to_value(board.sections(false)).unwrap();
    assert_eq!(sections["service"]["bound"], false);
    board.pick_service(id);
    board.insert_icon("aws/s3");
    let sections = serde_json::to_value(board.sections(false)).unwrap();
    assert_eq!(sections["service"]["name"], "Amazon S3");
    assert_eq!(sections["service"]["bound"], true);
    let bar = serde_json::to_value(board.desk_overlay(false)).unwrap();
    assert_eq!(bar["bar"]["offer"]["service"], id.0);
    board.command("serviceAs", "icon");
    let sections = serde_json::to_value(board.sections(false)).unwrap();
    assert_eq!(sections["service"]["card"], true);
    board.command("serviceAs", "card");
    board.command("serviceUnbind", "");
    let sections = serde_json::to_value(board.sections(false)).unwrap();
    assert_eq!(sections["service"]["bound"], false);
}

const SQUARE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg>";

#[test]
fn imported_svg_files_become_the_projects_own_icons_and_bad_ones_are_refused() {
    let mut board = board(DiagramKind::SystemDesign, "");
    let names = ["Acme.svg".to_string(), "notes.svg".to_string()];
    let texts = vec![SQUARE.to_string(), "plain text".to_string()];
    assert!(board.import_icons(&names, texts));
    assert_eq!(board.doc.project_ref().icons.len(), 1);
    let said = board.desk.said.as_ref().map(|said| format!("{said:?}"));
    assert!(said.is_some_and(|said| said.contains("notes.svg")));
    let sheet = serde_json::to_value(board.icons("acme", 0, &[])).unwrap();
    let mine = sheet["project"].as_array().unwrap();
    assert_eq!(mine.len(), 1);
    assert!(board.icon_svg(mine[0]["id"].as_str().unwrap()).is_some());
}
