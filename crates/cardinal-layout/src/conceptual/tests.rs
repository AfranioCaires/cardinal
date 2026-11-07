//! Tests for the conceptual layout.

use super::*;

use cardinal_core::edit;
use cardinal_core::layout;

#[test]
fn relationship_between_entities_and_attributes_beside_owner() {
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
    layout_conceptual(&mut d, &LayoutOptions::default());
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
fn specialization_below_general() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let g = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    let made = edit::specialize(&mut d, g);
    let (t, child) = (made[0], made[2]);
    let extra = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    edit::connect_conceptual(&mut d, extra, t).unwrap();
    layout_conceptual(&mut d, &LayoutOptions::default());
    let y = |id| d.get(id).unwrap().bounds;
    assert!(y(g).bottom() < y(t).y);
    assert!(y(t).bottom() < y(child).y && y(t).bottom() < y(extra).y);
    assert_eq!(d.triangle_general(t), Some(g));
}
