//! Tests for the conceptual layout.

use super::*;

use cardinal_core::edit;
use cardinal_core::layout;

#[test]
fn vertical_relationship_between_entities_and_attributes_beside_owner() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let owner = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let other = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::connect_conceptual(&mut diagram, owner, other).unwrap();
    let relationship = made[0];
    if let Some(ElementKind::Cardinality(card_label)) =
        diagram.get_mut(made[2]).map(|e| &mut e.kind)
    {
        card_label.card = Card::OneOne;
    }
    for _ in 0..3 {
        edit::attach_attribute(&mut diagram, Some(owner), Point::new(500.0, 0.0), false);
    }
    layout_conceptual(&mut diagram, &vertical());
    let rb = |id| layout::drawn_bounds(diagram.get(id).unwrap());
    assert!(
        rb(owner).bottom() < rb(relationship).y && rb(relationship).bottom() < rb(other).y,
        "{:?} {:?} {:?}",
        rb(owner),
        rb(relationship),
        rb(other)
    );
    let attrs: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Attribute(_)))
        .collect();
    for at in &attrs {
        let ab = at.bounds;
        assert!(
            ab.x >= rb(owner).right() || ab.right() <= rb(owner).x,
            "attribute beside its owner"
        );
        assert!((ab.center().y - rb(owner).center().y).abs() < 60.0);
    }
}

#[test]
fn vertical_specialization_below_general() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let general = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::specialize(&mut diagram, general);
    let (triangle, child) = (made[0], made[2]);
    let extra = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    edit::connect_conceptual(&mut diagram, extra, triangle).unwrap();
    layout_conceptual(&mut diagram, &vertical());
    let bounds = |id| diagram.get(id).unwrap().bounds;
    assert!(bounds(general).bottom() < bounds(triangle).y);
    assert!(
        bounds(triangle).bottom() < bounds(child).y && bounds(triangle).bottom() < bounds(extra).y
    );
    assert_eq!(diagram.triangle_general(triangle), Some(general));
}

fn vertical() -> LayoutOptions {
    LayoutOptions { horizontal: false }
}

#[test]
fn entities_flow_left_to_right_with_attributes_under_their_owner() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let owner = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let other = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::connect_conceptual(&mut diagram, owner, other).unwrap();
    let relationship = made[0];
    for _ in 0..3 {
        edit::attach_attribute(&mut diagram, Some(owner), Point::new(500.0, 0.0), false);
    }
    layout_conceptual(&mut diagram, &LayoutOptions::default());
    let rb = |id| layout::drawn_bounds(diagram.get(id).unwrap());
    assert!(rb(owner).right() < rb(relationship).x && rb(relationship).right() < rb(other).x);
    for at in diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Attribute(_)))
    {
        let ab = at.bounds;
        assert!(
            ab.y >= rb(owner).bottom() || ab.bottom() <= rb(owner).y,
            "attribute under or over its owner"
        );
        assert!(ab.x >= rb(owner).x && ab.x <= rb(owner).right());
    }
}

#[test]
fn specialization_right_of_general() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let general = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::specialize(&mut diagram, general);
    let (triangle, child) = (made[0], made[2]);
    layout_conceptual(&mut diagram, &LayoutOptions::default());
    let bounds = |id| diagram.get(id).unwrap().bounds;
    assert!(
        bounds(general).right() < bounds(triangle).x && bounds(triangle).right() < bounds(child).x
    );
}
