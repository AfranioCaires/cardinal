//! Tests for the conceptual layout.

use super::*;

use cardinal_core::edit;
use cardinal_core::layout;

#[test]
fn vertical_relationship_between_entities_and_attributes_beside_owner() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let a = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    let b = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::connect_conceptual(&mut d, a, b).unwrap();
    let r = made[0];
    if let Some(ElementKind::Cardinality(c)) = d.get_mut(made[2]).map(|e| &mut e.kind) {
        c.card = Card::OneOne;
    }
    for _ in 0..3 {
        edit::attach_attribute(&mut d, Some(a), Point::new(500.0, 0.0), false);
    }
    layout_conceptual(&mut d, &vertical());
    let rb = |id| layout::drawn_bounds(d.get(id).unwrap());
    assert!(
        rb(a).bottom() < rb(r).y && rb(r).bottom() < rb(b).y,
        "{:?} {:?} {:?}",
        rb(a),
        rb(r),
        rb(b)
    );
    let attrs: Vec<&Element> = d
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
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let g = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::specialize(&mut d, g);
    let (t, child) = (made[0], made[2]);
    let extra = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    edit::connect_conceptual(&mut d, extra, t).unwrap();
    layout_conceptual(&mut d, &vertical());
    let y = |id| d.get(id).unwrap().bounds;
    assert!(y(g).bottom() < y(t).y);
    assert!(y(t).bottom() < y(child).y && y(t).bottom() < y(extra).y);
    assert_eq!(d.triangle_general(t), Some(g));
}

fn vertical() -> LayoutOptions {
    LayoutOptions {
        horizontal: false,
        ..LayoutOptions::default()
    }
}

#[test]
fn entities_flow_left_to_right_with_attributes_under_their_owner() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let a = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    let b = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::connect_conceptual(&mut d, a, b).unwrap();
    let r = made[0];
    for _ in 0..3 {
        edit::attach_attribute(&mut d, Some(a), Point::new(500.0, 0.0), false);
    }
    layout_conceptual(&mut d, &LayoutOptions::default());
    let rb = |id| layout::drawn_bounds(d.get(id).unwrap());
    assert!(rb(a).right() < rb(r).x && rb(r).right() < rb(b).x);
    for at in d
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
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let g = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::specialize(&mut d, g);
    let (t, child) = (made[0], made[2]);
    layout_conceptual(&mut d, &LayoutOptions::default());
    let b = |id| d.get(id).unwrap().bounds;
    assert!(b(g).right() < b(t).x && b(t).right() < b(child).x);
}
