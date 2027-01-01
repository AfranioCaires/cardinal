use cardinal_core::project::Project;
use cardinal_core::{Diagram, DiagramKind};

use super::*;

const SIZE: (f32, f32) = (390.0, 844.0);
const COVERED: (f32, f32) = (52.0, 92.0);

/// A flowchart of two processes, "Conferir" over "Enviar", opened on a phone-sized canvas.
fn board() -> Board {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Pedidos");
    let process = cardinal_core::shapes::def("flow_process").unwrap();
    for (text, y) in [("Conferir", 0.0), ("Enviar", 200.0)] {
        let id = edit::create_shape(&mut diagram, process, Point::new(0.0, y));
        diagram.get_mut(id).unwrap().text = text.to_string();
    }
    let bytes = format::write(&Project::single(diagram))
        .unwrap()
        .into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    board.set_room(SIZE, COVERED);
    board
}

fn id_of(board: &Board, text: &str) -> ElementId {
    board
        .doc()
        .diagram
        .elements
        .iter()
        .find(|e| e.text == text)
        .unwrap()
        .id
}

/// The middle of the element with text `text`, in canvas pixels.
fn middle(board: &Board, text: &str) -> (f32, f32) {
    let element = board.doc().diagram.get(id_of(board, text)).unwrap();
    let center = board.on_canvas(layout::drawn_bounds(element).center());
    (center.x, center.y)
}

fn tap(board: &mut Board, (x, y): (f32, f32), now: f64) -> Lifted {
    board.down(x, y);
    board.up(x, y, now)
}

fn tap_on(board: &mut Board, text: &str, now: f64) -> Lifted {
    let at = middle(board, text);
    tap(board, at, now)
}

#[test]
fn the_first_room_fits_the_diagram_between_the_bars() {
    let board = board();
    let (_, top) = middle(&board, "Conferir");
    let (_, bottom) = middle(&board, "Enviar");
    assert!(top > COVERED.0 && bottom < SIZE.1 - COVERED.1);
}

#[test]
fn a_stylus_tap_that_wobbles_a_few_pixels_still_clears_the_selection_without_moving_the_view() {
    let mut board = board();
    tap_on(&mut board, "Enviar", 0.0);
    let before = middle(&board, "Enviar");
    board.down(20.0, 400.0);
    board.drag(22.0, 403.0);
    board.up(22.0, 403.0, 1000.0);
    assert!(board.doc().selection.is_empty());
    assert_eq!(middle(&board, "Enviar"), before);
}

#[test]
fn a_stylus_tap_that_wobbles_on_a_shape_does_not_move_it() {
    let mut board = board();
    let before = middle(&board, "Enviar");
    let (x, y) = before;
    board.down(x, y);
    board.drag(x + 3.0, y - 2.0);
    board.up(x + 3.0, y - 2.0, 0.0);
    assert_eq!(board.doc().selection, vec![id_of(&board, "Enviar")]);
    assert_eq!(middle(&board, "Enviar"), before);
}

#[test]
fn a_press_that_travels_past_the_tap_slop_pans_the_whole_way() {
    let mut board = board();
    let (x, y) = middle(&board, "Enviar");
    board.down(20.0, 400.0);
    board.drag(20.0, 430.0);
    board.up(20.0, 430.0, 0.0);
    assert_eq!(middle(&board, "Enviar"), (x, y + 30.0));
}

#[test]
fn a_tap_selects_a_shape_and_shows_the_row_over_it() {
    let mut board = board();
    tap_on(&mut board, "Enviar", 0.0);
    assert_eq!(board.doc().selection, vec![id_of(&board, "Enviar")]);
    let overlay = board.overlay();
    let row = overlay.row.unwrap();
    assert!(row.edit_text && row.link && row.duplicate);
    assert_eq!(overlay.rings.len(), 1);
    assert_eq!(overlay.grips.len(), 4);
    tap(&mut board, (20.0, 400.0), 1000.0);
    assert!(board.doc().selection.is_empty());
}

#[test]
fn dragging_a_shape_moves_it_in_one_undo_step() {
    let mut board = board();
    let id = id_of(&board, "Conferir");
    let before = board.doc().diagram.get(id).unwrap().bounds;
    let (x, y) = middle(&board, "Conferir");
    board.down(x, y);
    board.drag(x + 30.0, y + 10.0);
    board.drag(x + 60.0, y + 20.0);
    assert_eq!(board.up(x + 60.0, y + 20.0, 0.0), Lifted::Nothing);
    let after = board.doc().diagram.get(id).unwrap().bounds;
    assert!(after.x > before.x && after.y > before.y);
    assert!(board.undo());
    assert_eq!(board.doc().diagram.get(id).unwrap().bounds, before);
    assert!(!board.doc().can_undo());
}

#[test]
fn a_pinch_puts_a_moved_shape_back_and_leaves_no_undo_step() {
    let mut board = board();
    let id = id_of(&board, "Conferir");
    let before = board.doc().diagram.get(id).unwrap().bounds;
    let (x, y) = middle(&board, "Conferir");
    board.down(x, y);
    board.drag(x + 40.0, y);
    board.cancel();
    assert_eq!(board.doc().diagram.get(id).unwrap().bounds, before);
    assert!(!board.doc().can_undo());
}

#[test]
fn two_quick_taps_on_a_shape_ask_for_its_text_and_typing_keeps_it_in_one_step() {
    let mut board = board();
    let at = middle(&board, "Enviar");
    assert_eq!(tap(&mut board, at, 0.0), Lifted::Nothing);
    assert_eq!(tap(&mut board, at, 200.0), Lifted::Write);
    assert!(board.write());
    assert_eq!(board.field().unwrap().text, "Enviar");
    board.typed("Separar e enviar");
    assert!(board.overlay().writing);
    assert_eq!(board.finish("Separar e enviar"), Written::Kept);
    assert!(board
        .doc()
        .diagram
        .elements
        .iter()
        .any(|e| e.text == "Separar e enviar"));
    assert!(board.undo());
    assert!(board
        .doc()
        .diagram
        .elements
        .iter()
        .any(|e| e.text == "Enviar"));
}

#[test]
fn two_slow_taps_do_not_ask_for_the_text() {
    let mut board = board();
    let at = middle(&board, "Enviar");
    tap(&mut board, at, 0.0);
    assert_eq!(tap(&mut board, at, 1000.0), Lifted::Nothing);
}

#[test]
fn a_shape_from_the_sheet_lands_in_view_selected_in_one_step() {
    let mut board = board();
    let offered = board.offered();
    let decision = offered
        .iter()
        .position(|shape| {
            shape.label == cardinal_core::shapes::def("flow_decision").unwrap().label()
        })
        .unwrap();
    assert!(!board.place(Some(decision)));
    let [id] = board.doc().selection.as_slice() else {
        panic!("one shape is selected");
    };
    let element = board.doc().diagram.get(*id).unwrap();
    let on = board.on_canvas_rect(layout::drawn_bounds(element));
    assert!(on.y >= COVERED.0 && on.bottom() <= SIZE.1 - COVERED.1);
    assert!(board.undo());
    assert_eq!(board.doc().diagram.elements.len(), 2);
}

#[test]
fn a_note_left_empty_goes_away_with_no_step() {
    let mut board = board();
    assert!(board.place(None));
    assert!(board.field().is_some_and(|field| field.fresh));
    assert_eq!(board.finish("  "), Written::Dropped);
    assert_eq!(board.doc().diagram.elements.len(), 2);
    assert!(!board.doc().can_undo());
}

#[test]
fn the_link_tool_joins_the_two_shapes_tapped_after_it() {
    let mut board = board();
    board.toggle_link();
    tap_on(&mut board, "Conferir", 0.0);
    assert!(board.overlay().linking);
    tap_on(&mut board, "Enviar", 1000.0);
    assert_eq!(board.doc().diagram.elements.len(), 3);
    assert!(!board.overlay().link_tool);
    let [line] = board.doc().selection.as_slice() else {
        panic!("the new line is selected");
    };
    assert!(board.doc().diagram.get(*line).unwrap().kind.is_line());
}

#[test]
fn link_on_the_row_starts_from_the_selected_shape_and_a_drag_draws_the_line() {
    let mut board = board();
    tap_on(&mut board, "Conferir", 0.0);
    board.toggle_link();
    assert!(board.overlay().linking);
    let (x, y) = middle(&board, "Conferir");
    let (to_x, to_y) = middle(&board, "Enviar");
    board.down(x, y);
    board.drag(x, y + 40.0);
    board.drag(to_x, to_y);
    assert!(board
        .overlay()
        .new_line
        .is_some_and(|line| line.ring.is_some()));
    board.up(to_x, to_y, 0.0);
    assert_eq!(board.doc().diagram.elements.len(), 3);
}

#[test]
fn duplicate_selects_the_copy_and_delete_removes_it_each_in_one_step() {
    let mut board = board();
    tap_on(&mut board, "Enviar", 0.0);
    board.duplicate();
    assert_eq!(board.doc().diagram.elements.len(), 3);
    assert_ne!(board.doc().selection, vec![id_of(&board, "Enviar")]);
    board.delete();
    assert_eq!(board.doc().diagram.elements.len(), 2);
    assert!(board.undo() && board.undo());
    assert_eq!(board.doc().diagram.elements.len(), 2);
    assert!(board.redo());
    assert_eq!(board.doc().diagram.elements.len(), 3);
}

#[test]
fn the_sheet_of_properties_changes_the_selection_at_once() {
    let mut board = board();
    tap_on(&mut board, "Enviar", 0.0);
    let properties = board.properties(false).unwrap();
    assert_eq!(properties.fill.as_deref(), Some("default"));
    assert_eq!(properties.text.as_deref(), Some("Enviar"));
    let green = properties.fills.unwrap()[6].value.clone();
    assert!(board.set("fill", &green));
    let id = id_of(&board, "Enviar");
    assert_eq!(
        board
            .doc()
            .diagram
            .get(id)
            .unwrap()
            .style
            .fill
            .map(|c| c.to_hex()),
        Some(green.clone())
    );
    assert_eq!(board.properties(false).unwrap().fill, Some(green));
    assert!(board.set("dash", "1"));
    assert!(board.set("w", "200"));
    assert_eq!(board.doc().diagram.get(id).unwrap().bounds.w, 200.0);
    assert!(!board.set("fill", "not a colour"));
    assert!(board.undo());
    assert!(board.undo() && board.undo());
    assert_eq!(board.doc().diagram.get(id).unwrap().style.fill, None);
}

#[test]
fn a_resting_finger_opens_the_held_sheet_and_puts_the_move_back() {
    let mut board = board();
    let (x, y) = middle(&board, "Conferir");
    board.down(x, y);
    assert!(board.holds(x, y));
    assert!(board.hold(x, y));
    let held = board.held().unwrap();
    assert_eq!(held.title, "Conferir");
    assert!(held.edit_text && held.link && held.lock);
    board.lock();
    assert!(board.doc().selection.is_empty());
    assert!(
        board
            .doc()
            .diagram
            .get(id_of(&board, "Conferir"))
            .unwrap()
            .locked
    );
}

#[test]
fn saving_gives_back_a_file_that_opens_with_the_changes() {
    let mut board = board();
    tap_on(&mut board, "Enviar", 0.0);
    board.delete();
    assert!(board.dirty());
    let bytes = board.save().unwrap();
    let again = Board::open(&bytes, "").unwrap();
    assert_eq!(again.doc().diagram.elements.len(), 1);
}

#[test]
fn the_scene_draws_the_diagram_in_view() {
    let mut board = board();
    let drawn = board.scene(false);
    let texts: Vec<&str> = drawn
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text { pieces, .. } => pieces.first().map(|piece| piece.text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"Conferir") && texts.contains(&"Enviar"));
}

#[test]
fn the_sheet_says_how_the_text_is_edited() {
    let mut board = board();
    tap_on(&mut board, "Enviar", 0.0);
    assert_eq!(board.properties(false).unwrap().naming, Some("name"));

    let mut diagram = Diagram::new(DiagramKind::Class, "Classes");
    let class = cardinal_core::shapes::def("uml_class").unwrap();
    let id = edit::create_shape(&mut diagram, class, Point::new(0.0, 0.0));
    let element = diagram.get(id).unwrap();
    assert_eq!(naming(element, &diagram), Some("class"));
}
