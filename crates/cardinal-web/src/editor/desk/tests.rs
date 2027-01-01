use cardinal_core::project::Project;
use cardinal_core::{format, Diagram, DiagramKind};

use super::*;

const SIZE: (f32, f32) = (1100.0, 800.0);
const NONE: Keys = Keys {
    shift: false,
    ctrl: false,
    alt: false,
};
const SHIFT: Keys = Keys {
    shift: true,
    ctrl: false,
    alt: false,
};
const CTRL: Keys = Keys {
    shift: false,
    ctrl: true,
    alt: false,
};

/// A flowchart of two processes, "Conferir" left of "Enviar", opened on a desktop-sized canvas at 100%.
fn board() -> Board {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Pedidos");
    let process = cardinal_core::shapes::def("flow_process").unwrap();
    for (text, x) in [("Conferir", 0.0), ("Enviar", 300.0)] {
        let id = edit::create_shape(&mut diagram, process, Point::new(x, 0.0));
        diagram.get_mut(id).unwrap().text = text.to_string();
    }
    let bytes = format::write(&Project::single(diagram))
        .unwrap()
        .into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    board.set_room(SIZE, (0.0, 0.0));
    board.doc.zoom = 1.0;
    board.doc.ox = 200.0;
    board.doc.oy = 300.0;
    board
}

fn id_of(board: &Board, text: &str) -> ElementId {
    board
        .doc
        .diagram
        .elements
        .iter()
        .find(|e| e.text == text)
        .unwrap()
        .id
}

fn middle(board: &Board, text: &str) -> (f32, f32) {
    let element = board.doc.diagram.get(id_of(board, text)).unwrap();
    let center = board.on_canvas(layout::drawn_bounds(element).center());
    (center.x, center.y)
}

fn click(board: &mut Board, (x, y): (f32, f32), keys: Keys) -> Pressed {
    let pressed = board.press(x, y, 0, keys, 1);
    board.let_go(x, y, keys);
    pressed
}

fn drag(board: &mut Board, (x, y): (f32, f32), (to_x, to_y): (f32, f32), keys: Keys) {
    board.press(x, y, 0, keys, 1);
    for step in 1..=8 {
        let share = step as f32 / 8.0;
        board.pointer(x + (to_x - x) * share, y + (to_y - y) * share, keys);
    }
    board.let_go(to_x, to_y, keys);
}

#[test]
fn a_click_selects_and_shift_adds_to_the_selection() {
    let mut board = board();
    let at = middle(&board, "Conferir");
    click(&mut board, at, NONE);
    assert_eq!(board.doc.selection, vec![id_of(&board, "Conferir")]);
    let at = middle(&board, "Enviar");
    click(&mut board, at, SHIFT);
    assert_eq!(board.doc.selection.len(), 2);
    let at = middle(&board, "Enviar");
    click(&mut board, at, CTRL);
    assert_eq!(board.doc.selection, vec![id_of(&board, "Conferir")]);
    click(&mut board, (1000.0, 700.0), NONE);
    assert!(board.doc.selection.is_empty());
}

#[test]
fn a_band_selects_what_it_covers() {
    let mut board = board();
    drag(&mut board, (150.0, 250.0), (1000.0, 500.0), NONE);
    assert_eq!(board.doc.selection.len(), 2);
}

#[test]
fn dragging_moves_the_shape_in_one_undo_step() {
    let mut board = board();
    let id = id_of(&board, "Conferir");
    let before = board.doc.diagram.get(id).unwrap().bounds;
    let (x, y) = middle(&board, "Conferir");
    drag(
        &mut board,
        (x, y),
        (x + 40.0, y + 120.0),
        Keys { alt: true, ..NONE },
    );
    let after = board.doc.diagram.get(id).unwrap().bounds;
    assert_eq!((after.x - before.x, after.y - before.y), (40.0, 120.0));
    board.undo();
    assert_eq!(board.doc.diagram.get(id).unwrap().bounds, before);
}

#[test]
fn a_corner_handle_resizes_the_one_selected_shape() {
    let mut board = board();
    let id = id_of(&board, "Conferir");
    let at = middle(&board, "Conferir");
    click(&mut board, at, NONE);
    let element = board.doc.diagram.get(id).unwrap();
    let before = element.bounds;
    let corner = board.on_canvas(handle_points(element, 1.0)[4]);
    board.pointer(corner.x, corner.y, NONE);
    assert_eq!(board.cursor(), "nwse-resize");
    drag(
        &mut board,
        (corner.x, corner.y),
        (corner.x + 30.0, corner.y + 20.0),
        NONE,
    );
    let after = board.doc.diagram.get(id).unwrap().bounds;
    assert_eq!((after.w - before.w, after.h - before.h), (30.0, 20.0));
}

#[test]
fn dragging_from_a_port_links_two_shapes() {
    let mut board = board();
    let from = board.doc.diagram.get(id_of(&board, "Conferir")).unwrap();
    let right = ports(layout::drawn_bounds(from), 1.0)[1];
    let port = board.on_canvas(right);
    board.pointer(port.x, port.y, NONE);
    assert_eq!(board.cursor(), "crosshair");
    let lines = |board: &Board| {
        board
            .doc
            .diagram
            .elements
            .iter()
            .filter(|e| e.kind.is_line())
            .count()
    };
    let to = middle(&board, "Enviar");
    drag(&mut board, (port.x, port.y), to, NONE);
    assert_eq!(lines(&board), 1);
    assert!(board.doc.can_undo());
}

#[test]
fn a_rail_tool_places_its_shape_where_clicked_then_goes_back_to_select() {
    let mut board = board();
    let rail = board.rail();
    assert_eq!(rail.first().map(|tool| tool.id.as_str()), Some("select"));
    assert!(rail.iter().any(|tool| tool.group == 2));
    let decision = rail
        .iter()
        .find(|tool| tool.label == cardinal_core::shapes::def("flow_decision").unwrap().label())
        .unwrap()
        .id
        .clone();
    assert!(board.set_tool(&decision));
    let count = board.doc.diagram.elements.len();
    click(&mut board, (700.0, 600.0), NONE);
    assert_eq!(board.doc.diagram.elements.len(), count + 1);
    assert_eq!(board.doc.selection.len(), 1);
    assert_eq!(board.desk_overlay(false).tool, "select");
}

#[test]
fn ctrl_keeps_the_tool_for_another_shape() {
    let mut board = board();
    let rail = board.rail();
    let shape = rail
        .iter()
        .find(|tool| tool.id.starts_with("shape:"))
        .unwrap();
    board.set_tool(&shape.id.clone());
    click(&mut board, (700.0, 600.0), CTRL);
    assert_eq!(board.desk_overlay(false).tool, shape.id);
}

#[test]
fn keys_delete_undo_redo_select_all_and_nudge() {
    let mut board = board();
    assert_eq!(board.key("a", "", CTRL), "done");
    assert_eq!(board.doc.selection.len(), 2);
    let id = id_of(&board, "Conferir");
    let x = board.doc.diagram.get(id).unwrap().bounds.x;
    board.key("ArrowRight", "", NONE);
    board.key("ArrowRight", "", SHIFT);
    assert_eq!(board.doc.diagram.get(id).unwrap().bounds.x, x + 13.0);
    board.key("Delete", "", NONE);
    assert!(board.doc.diagram.elements.is_empty());
    board.key("z", "", CTRL);
    assert_eq!(board.doc.diagram.elements.len(), 2);
    board.key(
        "z",
        "",
        Keys {
            shift: true,
            ..CTRL
        },
    );
    assert!(board.doc.diagram.elements.is_empty());
}

#[test]
fn a_letter_picks_its_tool_and_escape_goes_back() {
    let mut board = board();
    assert_eq!(board.key("h", "", NONE), "done");
    assert_eq!(board.desk_overlay(false).tool, "hand");
    board.key("Escape", "", NONE);
    assert_eq!(board.desk_overlay(false).tool, "select");
}

#[test]
fn copy_then_paste_adds_the_copies_beside_them_selected() {
    let mut board = board();
    let at = middle(&board, "Enviar");
    click(&mut board, at, NONE);
    let text = board.copy(false).unwrap();
    assert!(text.starts_with(CLIP_MARK));
    assert!(board.paste(&text, PASTE_STEP));
    let copies: Vec<_> = board
        .doc
        .diagram
        .elements
        .iter()
        .filter(|e| e.text == "Enviar")
        .collect();
    assert_eq!(copies.len(), 2);
    assert_eq!(copies[1].bounds.x - copies[0].bounds.x, PASTE_STEP);
    assert_eq!(board.doc.selection, vec![copies[1].id]);
    assert!(!board.paste("plain words", PASTE_STEP));
}

#[test]
fn a_double_click_on_a_shape_opens_its_text() {
    let mut board = board();
    let (x, y) = middle(&board, "Conferir");
    click(&mut board, (x, y), NONE);
    assert_eq!(board.press(x, y, 0, NONE, 2), Pressed::Write);
    board.let_go(x, y, NONE);
    assert_eq!(board.field().unwrap().text, "Conferir");
}

#[test]
fn a_right_click_selects_what_it_is_on_for_the_menu() {
    let mut board = board();
    let (x, y) = middle(&board, "Enviar");
    assert_eq!(board.press(x, y, 2, NONE, 1), Pressed::Menu);
    assert_eq!(board.doc.selection, vec![id_of(&board, "Enviar")]);
}

#[test]
fn ctrl_wheel_zooms_at_the_pointer_and_the_wheel_pans() {
    let mut board = board();
    let (x, y) = middle(&board, "Enviar");
    board.wheel(x, y, (0.0, -100.0), CTRL);
    assert!(board.doc.zoom > 1.0);
    let (after_x, after_y) = middle(&board, "Enviar");
    assert!((after_x - x).abs() < 0.5 && (after_y - y).abs() < 0.5);
    let oy = board.doc.oy;
    board.wheel(x, y, (0.0, 50.0), NONE);
    assert_eq!(board.doc.oy, oy - 50.0);
}

#[test]
fn the_overlay_draws_the_handles_of_one_selected_shape() {
    let mut board = board();
    let at = middle(&board, "Conferir");
    click(&mut board, at, NONE);
    let overlay = board.desk_overlay(true);
    // The outline, the knob's stem and knob, and eight handles.
    assert!(overlay.shapes.len() >= 11);
    let kind = board
        .doc
        .diagram
        .get(id_of(&board, "Conferir"))
        .unwrap()
        .kind
        .label();
    assert_eq!(overlay.status.selected, Some(format!("{kind} Conferir")));
}

#[test]
fn the_inspector_sets_the_turn_the_link_and_the_notes() {
    let mut board = board();
    let at = middle(&board, "Conferir");
    click(&mut board, at, NONE);
    let id = id_of(&board, "Conferir");
    assert!(board.set("notes", "Checar estoque"));
    assert!(board.set("link", "https://example.com"));
    let element = board.doc.diagram.get(id).unwrap();
    assert_eq!(element.notes, "Checar estoque");
    assert_eq!(element.link, "https://example.com");
    let properties = board.properties(false).unwrap();
    assert_eq!(properties.notes.as_deref(), Some("Checar estoque"));
}
