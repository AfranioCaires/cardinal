//! Tests for the editing helpers.

use super::*;
use crate::geom::Point;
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
    let parent = d.get(p).unwrap().table().unwrap();
    assert_eq!(parent.fields[fk.referenced_fields[0]].name, "id");
    let line = fk.line.unwrap();
    delete(&mut d, &[line]);
    assert!(d.get(c).unwrap().table().unwrap().constraints.is_empty());
}

#[test]
fn a_foreign_key_to_a_serial_key_is_a_plain_integer() {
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
    let k = add_field(&mut d, p, true, false).unwrap();
    if let Some(ElementKind::Table(t)) = d.get_mut(p).map(|e| &mut e.kind) {
        t.fields[k].data_type = "SmallSerial".into();
    }
    let made = connect_tables(&mut d, c, p).unwrap();
    assert_eq!(made.len(), 3);
    let t = d.get(c).unwrap().table().unwrap();
    assert_eq!(t.fields.last().unwrap().data_type, "SMALLINT");
    assert!(t.fields.last().unwrap().foreign_key);
    assert_eq!(t.constraints[0].line, Some(made[0]));
    assert_eq!(referencing_type("serial8"), "BIGINT");
    assert_eq!(referencing_type("SERIAL"), "INTEGER");
    assert_eq!(referencing_type("NUMERIC(5)"), "NUMERIC(5)");
}

#[test]
fn flowchart_links_are_arrows_and_eap_packages_meet_at_a_bar() {
    let mut d = Diagram::new(DiagramKind::Flowchart, "f");
    let def = |c| crate::shapes::def(c).unwrap();
    let a = create_shape(&mut d, def("flow_process"), Point::new(100.0, 100.0));
    let b = create_shape(&mut d, def("flow_decision"), Point::new(100.0, 250.0));
    assert_eq!(d.get(a).unwrap().bounds.center(), Point::new(100.0, 100.0));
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

fn names_and_depths(d: &Diagram, t: ElementId) -> Vec<(String, u8)> {
    d.get(t)
        .unwrap()
        .table()
        .unwrap()
        .fields
        .iter()
        .map(|f| (f.name.clone(), f.depth))
        .collect()
}

#[test]
fn collections_start_with_an_object_id_and_nest_fields() {
    let mut d = Diagram::new(DiagramKind::Document, "");
    let orders = create(
        &mut d,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let t = d.get(orders).unwrap().table().unwrap();
    assert_eq!(t.fields[0].name, "_id");
    assert_eq!(t.fields[0].data_type, OBJECT_ID);
    assert!(t.fields[0].primary_key);

    let items = add_field(&mut d, orders, false, false).unwrap();
    let after = add_field(&mut d, orders, false, false).unwrap();
    let sku = add_nested_field(&mut d, orders, items).unwrap();
    assert_eq!(sku, items + 1, "nested fields go right under their parent");
    let depths: Vec<u8> = names_and_depths(&d, orders).iter().map(|f| f.1).collect();
    assert_eq!(depths, vec![0, 0, 1, 0]);
    let t = d.get(orders).unwrap().table().unwrap();
    assert_eq!(t.fields[items].data_type, OBJECT);
    assert_eq!(t.fields[after + 1].depth, 0);

    toggle_collapsed(&mut d, orders, items);
    let t = d.get(orders).unwrap().table().unwrap();
    assert_eq!(
        t.rows(),
        vec![0, 1, 3],
        "a collapsed field hides what is nested under it"
    );

    indent_field(&mut d, orders, 3, true);
    let depths: Vec<u8> = names_and_depths(&d, orders).iter().map(|f| f.1).collect();
    assert_eq!(depths, vec![0, 0, 1, 1]);
    indent_field(&mut d, orders, 1, false);
    assert_eq!(
        names_and_depths(&d, orders)[1].1,
        0,
        "top-level fields cannot move out"
    );
    indent_field(&mut d, orders, 0, true);
    assert_eq!(
        names_and_depths(&d, orders)[0].1,
        0,
        "the first field has nothing to nest under"
    );

    remove_field(&mut d, orders, items);
    assert_eq!(
        names_and_depths(&d, orders).len(),
        1,
        "removing a field removes what it holds"
    );
}

#[test]
fn collections_reference_or_embed_each_other() {
    let mut d = Diagram::new(DiagramKind::Document, "");
    let orders = create(
        &mut d,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let clients = create(
        &mut d,
        ElementKind::Table(Table::default()),
        Point::new(400.0, 0.0),
    );
    rename_for_test(&mut d, clients, "clients");
    let line = connect_collections(&mut d, orders, clients).unwrap()[0];
    let t = d.get(orders).unwrap().table().unwrap();
    let f = t.fields.last().unwrap();
    assert_eq!(
        (f.name.as_str(), f.data_type.as_str()),
        ("clients_id", OBJECT_ID)
    );
    let l = d.get(line).unwrap().line().unwrap();
    assert!(l.dashed && l.b.arrow && !is_embedded(l));

    set_embedded(&mut d, line, true);
    let l = d.get(line).unwrap().line().unwrap();
    assert!(!l.dashed && !l.b.arrow && is_embedded(l));
    let t = d.get(orders).unwrap().table().unwrap();
    assert_eq!(t.fields.last().unwrap().data_type, OBJECT);
}

fn rename_for_test(d: &mut Diagram, id: ElementId, name: &str) {
    d.get_mut(id).unwrap().text = name.into();
}

#[test]
fn nested_fields_move_together() {
    let mut d = Diagram::new(DiagramKind::Document, "");
    let t = create(
        &mut d,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let a = add_field(&mut d, t, false, false).unwrap();
    add_nested_field(&mut d, t, a).unwrap();
    let b = add_field(&mut d, t, false, false).unwrap();
    let rename = |d: &mut Diagram, i: usize, n: &str| {
        if let Some(ElementKind::Table(tb)) = d.get_mut(t).map(|e| &mut e.kind) {
            tb.fields[i].name = n.into();
        }
    };
    rename(&mut d, a, "a");
    rename(&mut d, a + 1, "a.x");
    rename(&mut d, b, "b");
    let order =
        |d: &Diagram| -> Vec<String> { names_and_depths(d, t).into_iter().map(|f| f.0).collect() };
    assert_eq!(move_field_block(&mut d, t, b, true), Some(1));
    assert_eq!(order(&d), vec!["_id", "b", "a", "a.x"]);
    assert_eq!(move_field_block(&mut d, t, 1, false), Some(3));
    assert_eq!(order(&d), vec!["_id", "a", "a.x", "b"]);
    assert_eq!(
        move_field_block(&mut d, t, 2, true),
        None,
        "a nested field stays inside its parent"
    );
}

#[test]
fn branches_out_of_a_tree_question_start_as_yes_then_no() {
    let mut d = Diagram::new(DiagramKind::Tree, "t");
    let def = |id| crate::shapes::def(id).unwrap();
    let q = create_shape(&mut d, def("tree_question"), Point::new(0.0, 0.0));
    let texts: Vec<String> = (0..3)
        .map(|i| {
            let r = create_shape(
                &mut d,
                def("tree_result"),
                Point::new(300.0, i as f32 * 90.0),
            );
            let line = connect_shapes(&mut d, q, r).unwrap()[0];
            d.get(line).unwrap().text.clone()
        })
        .collect();
    assert_eq!(texts, ["yes", "no", ""]);
    assert!(d
        .elements
        .iter()
        .filter_map(|e| e.line())
        .all(|l| !l.b.arrow));
}
