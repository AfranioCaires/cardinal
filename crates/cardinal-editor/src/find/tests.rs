use cardinal_core::{DiagramKind, Rect};

use super::*;

fn diagram(texts: &[(&str, f32, f32)]) -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "test");
    for (text, x, y) in texts {
        diagram.add(ElementKind::Entity, Rect::new(*x, *y, 100.0, 40.0), *text);
    }
    diagram
}

fn texts(diagram: &Diagram, query: &str) -> Vec<String> {
    matches(diagram, query)
        .into_iter()
        .map(|id| diagram.get(id).unwrap().text.clone())
        .collect()
}

#[test]
fn matching_ignores_case_and_accents_and_needs_every_word() {
    let diagram = diagram(&[
        ("Order Item", 0.0, 0.0),
        ("Ação", 0.0, 100.0),
        ("Order", 0.0, 200.0),
    ]);
    assert_eq!(texts(&diagram, "item order"), ["Order Item"]);
    assert_eq!(texts(&diagram, "ACAO"), ["Ação"]);
    assert_eq!(texts(&diagram, "order").len(), 2);
    assert!(texts(&diagram, "   ").is_empty());
}

#[test]
fn matches_come_in_reading_order() {
    let diagram = diagram(&[
        ("box b", 300.0, 0.0),
        ("box c", 0.0, 100.0),
        ("box a", 0.0, 0.0),
    ]);
    assert_eq!(texts(&diagram, "box"), ["box a", "box b", "box c"]);
}

#[test]
fn rewriting_touches_labels_and_line_ends() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let entity = diagram.add(
        ElementKind::Entity,
        Rect::new(0.0, 0.0, 10.0, 10.0),
        "Cliente",
    );
    let other = diagram.add(
        ElementKind::Entity,
        Rect::new(0.0, 0.0, 10.0, 10.0),
        "Pedido",
    );
    assert!(rewrite(
        diagram.get_mut(entity).unwrap(),
        "cliente",
        "Comprador"
    ));
    assert_eq!(diagram.get(entity).unwrap().text, "Comprador");
    assert!(!rewrite(diagram.get_mut(other).unwrap(), "cliente", "x"));
    assert_eq!(count_in(&diagram, "pedido"), 1);
}

#[test]
fn hits_search_the_other_models_only_when_asked() {
    let mut project = cardinal_core::project::Project::single(diagram(&[("Cliente", 0.0, 0.0)]));
    project.add_model(diagram(&[("Cliente final", 0.0, 0.0)]));
    let doc = Document::from_project(1, project);
    assert_eq!(hits(&doc, "cliente", false).len(), 1);
    assert_eq!(hits(&doc, "cliente", true).len(), 2);
}
