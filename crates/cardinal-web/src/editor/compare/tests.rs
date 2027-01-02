use cardinal_core::project::Project;

use super::super::Board;

fn open(text: &str) -> Board {
    let diagram = cardinal_interop::dsl::parse(text).unwrap().diagram;
    let bytes = cardinal_core::format::write(&Project::single(diagram))
        .unwrap()
        .into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    board.set_room((1440.0, 900.0), (0.0, 0.0));
    board
}

const SHOP: &str =
    "model conceptual Loja\nentity Cliente { *Id: INT; }\nentity Pedido { *Numero: INT; }\n";

#[test]
fn an_unchanged_model_compares_with_no_differences() {
    let mut board = open(SHOP);
    assert!(board.open_compare());
    let sheet = serde_json::to_value(board.compare_sheet(false)).unwrap();
    assert!(sheet["rows"].as_array().unwrap().is_empty());
    assert_eq!(sheet["sources"].as_array().unwrap().len(), 1);
}

#[test]
fn a_deleted_element_is_listed_ringed_on_the_left_and_can_be_brought_back() {
    let mut board = open(SHOP);
    let count = board.doc.diagram.elements.len();
    let first = board.doc.diagram.elements[0].id;
    board.doc.select(vec![first]);
    board.delete();
    assert!(board.open_compare());
    board.set_compare_pane(540.0, 800.0);
    let sheet = serde_json::to_value(board.compare_sheet(false)).unwrap();
    let rows = sheet["rows"].as_array().unwrap();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|row| row["kind"] == "removed"));
    assert_eq!(sheet["left"]["marks"].as_array().unwrap().len(), rows.len());
    assert!(sheet["right"]["marks"].as_array().unwrap().is_empty());
    assert!(!board.revert_compared());
    for i in 0..rows.len() {
        assert!(board.compare_pick(i));
    }
    assert!(board.revert_compared());
    assert_eq!(board.doc.diagram.elements.len(), count);
    let sheet = serde_json::to_value(board.compare_sheet(false)).unwrap();
    assert!(sheet["rows"].as_array().unwrap().is_empty());
}

#[test]
fn another_file_is_compared_by_its_same_model() {
    let mut board = open(SHOP);
    let other = "model conceptual Loja\nentity Cliente { *Id: INT; }\n";
    let diagram = cardinal_interop::dsl::parse(other).unwrap().diagram;
    let bytes = cardinal_core::format::write(&Project::single(diagram))
        .unwrap()
        .into_bytes();
    assert!(board.open_compare());
    assert!(board.compare_file("older.cardinal", bytes));
    let sheet = serde_json::to_value(board.compare_sheet(false)).unwrap();
    assert_eq!(sheet["source"], "older.cardinal");
    assert_eq!(sheet["sources"].as_array().unwrap().len(), 2);
    assert!(sheet["rows"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["kind"] == "added"));
}

#[test]
fn data_models_offer_the_migration_script_in_each_dialect() {
    let mut board = open(SHOP);
    let first = board.doc.diagram.elements[0].id;
    board.doc.select(vec![first]);
    board.delete();
    assert!(board.open_compare());
    let sheet = serde_json::to_value(board.compare_sheet(false)).unwrap();
    assert!(sheet["migration_toggle"].is_string());
    assert!(sheet["migration"].is_null());
    assert!(board.compare_migration(true));
    let sheet = serde_json::to_value(board.compare_sheet(false)).unwrap();
    let script = sheet["migration"]["text"].as_str().unwrap().to_string();
    assert!(script.contains("DROP"), "{script}");
    assert!(board.compare_dialect("sqlite"));
    assert!(!board.compare_dialect("no such dialect"));
    assert_eq!(
        board.compare_script(true).as_deref().map(str::is_empty),
        Some(false)
    );
}

#[test]
fn the_comparison_opens_on_the_marked_version_when_there_is_one() {
    let mut board = open(SHOP);
    cardinal_editor::sql::mark_version(&mut board.doc);
    let first = board.doc.diagram.elements[0].id;
    board.doc.select(vec![first]);
    board.delete();
    assert!(board.open_compare());
    let sheet = serde_json::to_value(board.compare_sheet(false)).unwrap();
    let sources = sheet["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[1]["chosen"], true);
    assert!(!sheet["rows"].as_array().unwrap().is_empty());
}
