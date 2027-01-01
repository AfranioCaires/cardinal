use cardinal_core::project::Project;
use cardinal_core::{Diagram, DiagramKind, Point};

use super::super::Board;

/// A flowchart of "Conferir pedido", "Enviar pedido" and "Cobrar", top to bottom.
fn board() -> Board {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Pedidos");
    let process = cardinal_core::shapes::def("flow_process").unwrap();
    for (text, y) in [
        ("Conferir pedido", 0.0),
        ("Enviar pedido", 200.0),
        ("Cobrar", 400.0),
    ] {
        let id = cardinal_core::edit::create_shape(&mut diagram, process, Point::new(0.0, y));
        diagram.get_mut(id).unwrap().text = text.to_string();
    }
    let bytes = cardinal_core::format::write(&Project::single(diagram))
        .unwrap()
        .into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    board.set_room((1440.0, 900.0), (0.0, 0.0));
    board
}

fn text_of_selection(board: &Board) -> String {
    let id = board.doc().selection[0];
    board.doc().diagram.get(id).unwrap().text.clone()
}

fn texts(board: &Board) -> Vec<String> {
    board
        .doc()
        .diagram
        .elements
        .iter()
        .map(|e| e.text.clone())
        .collect()
}

#[test]
fn finding_selects_the_first_match_and_counts_them() {
    let mut board = board();
    let bar = board.find("PEDIDO", false);
    assert_eq!(bar.count, "1 of 2");
    assert_eq!(text_of_selection(&board), "Conferir pedido");
}

#[test]
fn stepping_wraps_around_the_matches() {
    let mut board = board();
    board.find("pedido", false);
    board.find_step(1);
    assert_eq!(text_of_selection(&board), "Enviar pedido");
    board.find_step(1);
    assert_eq!(text_of_selection(&board), "Conferir pedido");
    board.find_step(-1);
    assert_eq!(text_of_selection(&board), "Enviar pedido");
}

#[test]
fn nothing_typed_shows_no_count_and_no_match_says_so() {
    let mut board = board();
    assert_eq!(board.find("  ", false).count, "");
    assert_eq!(board.find("boleto", false).count, "No results");
}

#[test]
fn matches_are_lit_while_the_bar_is_open() {
    let mut board = board();
    board.find("pedido", false);
    assert_eq!(board.highlight().map(|set| set.len()), Some(2));
    board.close_find();
    assert!(board.highlight().is_none());
}

#[test]
fn replacing_one_changes_the_match_on_screen_only() {
    let mut board = board();
    board.find("pedido", false);
    board.replace_one("encomenda");
    assert_eq!(
        texts(&board),
        ["Conferir encomenda", "Enviar pedido", "Cobrar"]
    );
    assert!(board.doc().can_undo());
}

#[test]
fn replacing_all_changes_every_match_and_says_how_many() {
    let mut board = board();
    board.find("pedido", false);
    let bar = board.replace_all("encomenda");
    assert_eq!(
        texts(&board),
        ["Conferir encomenda", "Enviar encomenda", "Cobrar"]
    );
    assert_eq!(bar.count, "No results");
}

#[test]
fn a_view_made_from_the_selection_is_listed_shown_and_removed() {
    let mut board = board();
    board.find("cobrar", false);
    board.close_find();
    board.command("newView", "");
    let views = board.views();
    assert_eq!(views.len(), 1);
    assert!(views[0].on);
    assert_eq!(board.view_set().map(|set| set.len()), Some(1));
    board.set_view("");
    assert!(board.view_set().is_none());
    assert!(!board.views()[0].on);
    board.set_view(&views[0].id);
    assert!(board.remove_view());
    assert!(board.views().is_empty());
    assert!(board.highlight().is_none());
}
