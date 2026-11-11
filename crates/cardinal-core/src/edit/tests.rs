//! Tests for the editing helpers.

use super::*;
use crate::geom::{Point, Rect};
use crate::model::*;

#[test]
fn entity_to_entity_creates_relationship_with_cards() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let a = create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    let b = create(&mut d, ElementKind::Entity, Point::new(400.0, 0.0));
    assert_eq!(d.get(b).unwrap().text, "Entity2");
    let made = connect_conceptual(&mut d, a, b).unwrap();
    assert_eq!(made.len(), 5);
    assert!(connect_conceptual(&mut d, made[0], made[0]).is_err());
    let conv = crate::convert::convert(&d, &Default::default());
    assert!(conv.logical.elements.iter().any(|e| e.table().is_some()));
}

#[test]
fn add_attribute_balances_sides_and_never_overlaps() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let e = create(&mut d, ElementKind::Entity, Point::new(300.0, 300.0));
    for n in ["*code", "name", "email", "phone", "city"] {
        assert_eq!(add_attribute(&mut d, e, n).len(), 2);
    }
    let attrs: Vec<&Element> = d
        .elements
        .iter()
        .filter(|x| matches!(x.kind, ElementKind::Attribute(_)))
        .collect();
    assert_eq!(attrs.len(), 5);
    let code = attrs.iter().find(|a| a.text == "code").unwrap();
    assert!(matches!(&code.kind, ElementKind::Attribute(a) if a.identifier));
    let cx = d.get(e).unwrap().bounds.center().x;
    let left = attrs.iter().filter(|a| a.bounds.center().x < cx).count();
    assert!(left == 2 || left == 3, "{left} on the left");
    for (i, a) in attrs.iter().enumerate() {
        for b in &attrs[i + 1..] {
            assert!(
                !a.bounds.intersects(&b.bounds),
                "{} overlaps {}",
                a.text,
                b.text
            );
        }
    }
    assert!(add_attribute(&mut d, e, "  ").is_empty());
}

#[test]
fn fk_follows_field_removal() {
    let mut d = Diagram::new(DiagramKind::Logical, "t");
    let p = create(
        &mut d,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let c = create(
        &mut d,
        ElementKind::Table(Table::default()),
        Point::new(400.0, 0.0),
    );
    add_field(&mut d, p, false, false);
    add_field(&mut d, p, true, false);
    connect_tables(&mut d, c, p).unwrap();
    let fk = d.get(c).unwrap().table().unwrap().constraints[0].clone();
    assert_eq!(fk.referenced_fields, vec![1]);
    remove_field(&mut d, p, 0);
    let fk = d.get(c).unwrap().table().unwrap().constraints[0].clone();
    assert_eq!(fk.referenced_fields, vec![0]);
    let sql = crate::sql::generate(&d);
    assert!(sql.text.contains("REFERENCES Table (id)"), "{}", sql.text);
    let line = fk.line.unwrap();
    delete(&mut d, &[line]);
    assert!(d.get(c).unwrap().table().unwrap().constraints.is_empty());
}

#[test]
fn flowchart_links_are_arrows_and_eap_packages_meet_at_a_bar() {
    let mut d = Diagram::new(DiagramKind::Flowchart, "f");
    let def = |c| crate::shapes::def(c).unwrap();
    let a = create_shape(&mut d, def("flow_process"), Point::new(100.0, 100.0));
    let b = create_shape(&mut d, def("flow_decision"), Point::new(100.0, 250.0));
    assert_eq!(d.get(a).unwrap().bounds, Rect::new(40.0, 71.0, 120.0, 58.0));
    let made = connect_shapes(&mut d, a, b).unwrap();
    let l = d.get(made[0]).unwrap().line().unwrap();
    assert!(l.b.arrow && !l.a.arrow);
    assert!(connect_shapes(&mut d, a, a).is_err());

    let mut e = Diagram::new(DiagramKind::Wbs, "e");
    let p1 = create_shape(&mut e, def("wbs_package"), Point::new(100.0, 50.0));
    let p2 = create_shape(&mut e, def("wbs_package"), Point::new(100.0, 250.0));
    let made = connect_shapes(&mut e, p1, p2).unwrap();
    assert_eq!(made.len(), 3);
    assert!(
        matches!(&e.get(made[0]).unwrap().kind, ElementKind::Shape { shape } if shape == "wbs_bar")
    );
    assert_eq!(e.get(made[0]).unwrap().kind.label(), "Connector bar");
}

#[test]
fn excalidraw_boards_start_elements_with_excalidraw_defaults() {
    let mut d = Diagram::new(DiagramKind::Excalidraw, "");
    let a = create_shape(
        &mut d,
        crate::shapes::def("sketch_rectangle").unwrap(),
        Point::new(100.0, 100.0),
    );
    let b = create_shape(
        &mut d,
        crate::shapes::def("sketch_ellipse").unwrap(),
        Point::new(400.0, 100.0),
    );
    let line = *connect_shapes(&mut d, a, b).unwrap().last().unwrap();
    let rect = d.get(a).unwrap();
    assert_eq!(rect.style.fill.map(|c| c.3), Some(0));
    assert_eq!(rect.style.font.as_ref().unwrap().family, Font::HAND_FAMILY);
    assert_eq!(
        rect.extra.get(crate::extra::EDGES).map(String::as_str),
        Some("round")
    );
    assert!(d.get(b).unwrap().extra.get(crate::extra::EDGES).is_none());
    assert!(d.get(line).unwrap().line().unwrap().open_arrow);
}

#[test]
fn drawn_lines_glue_to_the_shapes_at_their_ends_and_stay_free_elsewhere() {
    let mut d = Diagram::new(DiagramKind::Excalidraw, "");
    let a = create_shape(
        &mut d,
        crate::shapes::def("sketch_rectangle").unwrap(),
        Point::new(100.0, 100.0),
    );
    let (inside, open) = (Point::new(100.0, 100.0), Point::new(500.0, 300.0));
    let id = draw_line(&mut d, (inside, Some(a)), (open, None), true).unwrap();
    let l = d.get(id).unwrap().line().unwrap();
    assert_eq!((l.a.element, l.b.element), (Some(a), None));
    assert!(l.b.arrow && !l.a.arrow && l.open_arrow && !l.smart);
    let route = crate::layout::route(&d, d.get(id).unwrap());
    assert_eq!(
        *route.last().unwrap(),
        open,
        "a free end stays where it was let go"
    );
    assert!(draw_line(&mut d, (inside, Some(a)), (inside, Some(a)), true).is_none());

    let mut free = Diagram::new(DiagramKind::Free, "");
    let id = draw_line(&mut free, (inside, None), (open, None), false).unwrap();
    let l = free.get(id).unwrap().line().unwrap();
    assert!(!l.a.arrow && !l.b.arrow);
}
