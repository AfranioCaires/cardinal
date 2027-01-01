use cardinal_core::project::Project;
use cardinal_core::{Diagram, DiagramKind};
use cardinal_editor::sql::DIALECT_KEY;

use super::super::Board;
use super::*;

fn open(diagram: Diagram) -> Board {
    let bytes = cardinal_core::format::write(&Project::single(diagram))
        .unwrap()
        .into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    board.set_room((1440.0, 900.0), (0.0, 0.0));
    board
}

fn drawn() -> Board {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Pedidos");
    let process = cardinal_core::shapes::def("flow_process").unwrap();
    cardinal_core::edit::create_shape(&mut diagram, process, cardinal_core::Point::new(0.0, 0.0));
    open(diagram)
}

fn widest_stroke(board: &mut Board) -> f64 {
    let scene = serde_json::to_value(board.scene(false)).unwrap();
    let mut widest: f64 = 0.0;
    let mut stack = vec![scene];
    while let Some(value) = stack.pop() {
        match value {
            serde_json::Value::Object(map) => {
                if let Some(width) = map
                    .get("stroke")
                    .and_then(|stroke| stroke.get("width"))
                    .and_then(serde_json::Value::as_f64)
                {
                    widest = widest.max(width);
                }
                stack.extend(map.into_iter().map(|(_, v)| v));
            }
            serde_json::Value::Array(items) => stack.extend(items),
            _ => {}
        }
    }
    widest
}

fn dialect(board: &Board) -> Option<String> {
    board
        .doc()
        .project()
        .settings
        .get(DIALECT_KEY)
        .and_then(|value| value.as_str().map(str::to_string))
}

#[test]
fn thick_lines_draw_strokes_twice_as_wide() {
    let mut board = drawn();
    let thin = widest_stroke(&mut board);
    assert!(board.set_access(true, "standard"));
    assert!(thin > 0.0);
    assert!((widest_stroke(&mut board) - thin * 2.0).abs() < 1e-3);
}

#[test]
fn setting_the_same_access_again_changes_nothing() {
    let mut board = drawn();
    assert!(!board.set_access(false, "standard"));
    assert!(board.set_access(false, "tritanopia"));
    assert!(!board.set_access(false, "tritanopia"));
}

#[test]
fn an_unknown_colour_vision_is_the_standard_one() {
    assert_eq!(vision_named("sepia"), ColorVision::Standard);
    assert_eq!(vision_named("deuteranopia"), ColorVision::Deuteranopia);
}

#[test]
fn set_snap_turns_snapping_off_and_back_on() {
    let mut board = drawn();
    board.set_snap(false);
    assert!(!board.snaps());
    board.set_snap(false);
    assert!(!board.snaps());
    board.set_snap(true);
    assert!(board.snaps());
}

#[test]
fn a_blank_project_takes_the_dialect_from_the_settings() {
    let mut board = open(Diagram::new(DiagramKind::Logical, "Vendas"));
    assert!(board.seed_dialect("mysql"));
    assert_eq!(dialect(&board).as_deref(), Some("mysql"));
}

#[test]
fn a_project_already_drawn_in_keeps_its_dialect() {
    let mut board = drawn();
    assert!(!board.seed_dialect("mysql"));
    assert_eq!(dialect(&board), None);
}

#[test]
fn an_unknown_dialect_is_not_seeded() {
    let mut board = open(Diagram::new(DiagramKind::Logical, "Vendas"));
    assert!(!board.seed_dialect("cobol"));
    assert_eq!(dialect(&board), None);
}
