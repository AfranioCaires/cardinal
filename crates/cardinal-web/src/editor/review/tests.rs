use cardinal_core::project::Project;
use cardinal_core::{Diagram, DiagramKind};

use super::super::Board;

/// A conceptual model of Cliente making Pedido, one to many.
fn conceptual() -> Board {
    open(parsed(
        "model conceptual Loja\nentity Cliente { *Id: INT; Nome; }\nentity Pedido { *Numero: INT; }\n\
         relationship Faz (Cliente (1,1), Pedido (0,n));\n",
    ))
}

fn parsed(text: &str) -> Diagram {
    cardinal_interop::dsl::parse(text).unwrap().diagram
}

fn open(diagram: Diagram) -> Board {
    let bytes = cardinal_core::format::write(&Project::single(diagram))
        .unwrap()
        .into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    board.set_room((1440.0, 900.0), (0.0, 0.0));
    board
}

#[test]
fn a_conceptual_model_offers_conversion_and_a_logical_one_sql() {
    let board = conceptual();
    assert_eq!(
        board.primary_label(false).as_deref(),
        Some("Convert to logical")
    );
    let logical = open(Diagram::new(DiagramKind::Logical, "Vendas"));
    assert_eq!(
        logical.primary_label(false).as_deref(),
        Some("Generate SQL")
    );
    assert_eq!(logical.primary_label(true).as_deref(), Some("Close SQL"));
    assert_eq!(
        open(Diagram::new(DiagramKind::Flowchart, "Fluxo")).primary_label(false),
        None
    );
}

#[test]
fn a_model_without_entities_has_nothing_to_review() {
    let mut board = open(Diagram::new(DiagramKind::Conceptual, "Vazio"));
    assert!(!board.open_review());
    assert!(!board.reviewing());
}

#[test]
fn the_review_shows_both_sides_and_the_rules_applied() {
    let mut board = conceptual();
    assert!(board.open_review());
    board.set_review_pane(540.0, 800.0);
    let sheet = serde_json::to_value(board.review_sheet(false)).unwrap();
    assert!(!sheet["left"]["shapes"].as_array().unwrap().is_empty());
    assert!(!sheet["right"]["shapes"].as_array().unwrap().is_empty());
    assert!(!sheet["steps"].as_array().unwrap().is_empty());
    assert!(sheet["sync"].is_null());
}

#[test]
fn applying_the_review_adds_a_linked_logical_model_and_shows_it() {
    let mut board = conceptual();
    let source = board.doc().active_model.clone();
    assert!(board.open_review());
    assert!(board.apply_review());
    assert!(!board.reviewing());
    assert_eq!(board.doc().diagram.kind, DiagramKind::Logical);
    let project = board.doc().project();
    assert_eq!(project.models.len(), 2);
    assert_eq!(project.derived_from(&source).count(), 1);
}

#[test]
fn reviewing_again_merges_into_the_logical_model_converted_before() {
    let mut board = conceptual();
    let source = board.doc().active_model.clone();
    assert!(board.open_review());
    assert!(board.apply_review());
    board.doc.switch_model(&source);
    assert!(board.open_review());
    board.set_review_pane(540.0, 800.0);
    let sheet = serde_json::to_value(board.review_sheet(false)).unwrap();
    assert!(!sheet["sync"].is_null());
    assert!(board.apply_review());
    assert_eq!(board.doc().project().models.len(), 2);
}

#[test]
fn closing_the_review_leaves_the_project_alone() {
    let mut board = conceptual();
    assert!(board.open_review());
    board.close_review();
    assert!(!board.reviewing());
    assert_eq!(board.doc().project().models.len(), 1);
}

#[test]
fn hovering_an_entity_lights_the_rules_that_converted_it() {
    let mut board = conceptual();
    assert!(board.open_review());
    board.set_review_pane(540.0, 800.0);
    let sheet = serde_json::to_value(board.review_sheet(false)).unwrap();
    let view = &sheet["left"]["view"];
    let [ox, oy, zoom] = [0, 1, 2].map(|i| view[i].as_f64().unwrap() as f32);
    let cliente = board
        .doc()
        .diagram
        .elements
        .iter()
        .find(|e| e.text == "Cliente")
        .unwrap()
        .id;
    let middle =
        cardinal_core::layout::drawn_bounds(board.doc().diagram.get(cliente).unwrap()).center();
    assert!(board.review_hover(true, ox + middle.x * zoom, oy + middle.y * zoom));
    let sheet = serde_json::to_value(board.review_sheet(false)).unwrap();
    let steps = sheet["steps"].as_array().unwrap();
    assert!(steps.iter().any(|step| step["lit"] == true));
}

#[test]
fn choosing_another_option_counts_as_changed() {
    let mut board = open(parsed(
        "model conceptual Escola\nentity Aluno { *Id: INT; }\nentity Carteira { *Id: INT; }\n\
         relationship Tem (Aluno (0,1), Carteira (0,1));\n",
    ));
    assert!(board.open_review());
    let sheet = serde_json::to_value(board.review_sheet(false)).unwrap();
    let decisions = sheet["decisions"].as_array().unwrap();
    let first = decisions
        .first()
        .expect("a one-to-one relationship asks how to convert it");
    let other = first["choices"]
        .as_array()
        .unwrap()
        .iter()
        .position(|choice| choice["chosen"] == false && choice["enabled"] == true)
        .unwrap();
    assert!(board.review_choose(0, other));
    let sheet = serde_json::to_value(board.review_sheet(false)).unwrap();
    assert_eq!(sheet["decisions"][0]["choices"][other]["chosen"], true);
}
