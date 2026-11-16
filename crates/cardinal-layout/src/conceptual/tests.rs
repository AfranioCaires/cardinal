//! Tests for the conceptual layout.

use super::*;

use cardinal_core::edit;
use cardinal_core::layout;

#[test]
fn vertical_relationship_between_entities_and_attributes_beside_owner() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let a = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let b = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::connect_conceptual(&mut diagram, a, b).unwrap();
    let element_id = made[0];
    if let Some(ElementKind::Cardinality(card_label)) =
        diagram.get_mut(made[2]).map(|e| &mut e.kind)
    {
        card_label.card = Card::OneOne;
    }
    for _ in 0..3 {
        edit::attach_attribute(&mut diagram, Some(a), Point::new(500.0, 0.0), false);
    }
    layout_conceptual(&mut diagram, &vertical());
    let rb = |id| layout::drawn_bounds(diagram.get(id).unwrap());
    assert!(
        rb(a).bottom() < rb(element_id).y && rb(element_id).bottom() < rb(b).y,
        "{:?} {:?} {:?}",
        rb(a),
        rb(element_id),
        rb(b)
    );
    let attrs: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Attribute(_)))
        .collect();
    for at in &attrs {
        let ab = at.bounds;
        assert!(
            ab.x >= rb(a).right() || ab.right() <= rb(a).x,
            "attribute beside its owner"
        );
        assert!((ab.center().y - rb(a).center().y).abs() < 60.0);
    }
}

#[test]
fn vertical_specialization_below_general() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let element_id = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::specialize(&mut diagram, element_id);
    let (t, child) = (made[0], made[2]);
    let extra = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    edit::connect_conceptual(&mut diagram, extra, t).unwrap();
    layout_conceptual(&mut diagram, &vertical());
    let y = |id| diagram.get(id).unwrap().bounds;
    assert!(y(element_id).bottom() < y(t).y);
    assert!(y(t).bottom() < y(child).y && y(t).bottom() < y(extra).y);
    assert_eq!(diagram.triangle_general(t), Some(element_id));
}

fn vertical() -> LayoutOptions {
    LayoutOptions { horizontal: false }
}

#[test]
fn entities_flow_left_to_right_with_attributes_under_their_owner() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let a = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let b = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::connect_conceptual(&mut diagram, a, b).unwrap();
    let element_id = made[0];
    for _ in 0..3 {
        edit::attach_attribute(&mut diagram, Some(a), Point::new(500.0, 0.0), false);
    }
    layout_conceptual(&mut diagram, &LayoutOptions::default());
    let rb = |id| layout::drawn_bounds(diagram.get(id).unwrap());
    assert!(rb(a).right() < rb(element_id).x && rb(element_id).right() < rb(b).x);
    for at in diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Attribute(_)))
    {
        let ab = at.bounds;
        assert!(
            ab.y >= rb(a).bottom() || ab.bottom() <= rb(a).y,
            "attribute under or over its owner"
        );
        assert!(ab.x >= rb(a).x && ab.x <= rb(a).right());
    }
}

#[test]
fn specialization_right_of_general() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let element_id = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::specialize(&mut diagram, element_id);
    let (t, child) = (made[0], made[2]);
    layout_conceptual(&mut diagram, &LayoutOptions::default());
    let b = |id| diagram.get(id).unwrap().bounds;
    assert!(b(element_id).right() < b(t).x && b(t).right() < b(child).x);
}
