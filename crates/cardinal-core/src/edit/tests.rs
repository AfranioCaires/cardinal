//! Tests for the editing helpers.

use super::*;
use crate::geom::Point;
use crate::model::*;

#[test]
fn entity_to_entity_creates_relationship_with_cards() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let a = create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let element_id = create(&mut diagram, ElementKind::Entity, Point::new(400.0, 0.0));
    assert_eq!(diagram.get(element_id).unwrap().text, "Entity2");
    let made = connect_conceptual(&mut diagram, a, element_id).unwrap();
    assert_eq!(made.len(), 5);
    assert!(connect_conceptual(&mut diagram, made[0], made[0]).is_err());
    let conv = crate::convert::convert(&diagram, &Default::default());
    assert!(conv.logical.elements.iter().any(|e| e.table().is_some()));
}

#[test]
fn add_attribute_balances_sides_and_never_overlaps() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let element_id = create(&mut diagram, ElementKind::Entity, Point::new(300.0, 300.0));
    for n in ["*code", "name", "email", "phone", "city"] {
        assert_eq!(add_attribute(&mut diagram, element_id, n).len(), 2);
    }
    let attrs: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|x| matches!(x.kind, ElementKind::Attribute(_)))
        .collect();
    assert_eq!(attrs.len(), 5);
    let code = attrs.iter().find(|a| a.text == "code").unwrap();
    assert!(matches!(&code.kind, ElementKind::Attribute(a) if a.identifier));
    let cx = diagram.get(element_id).unwrap().bounds.center().x;
    let left = attrs.iter().filter(|a| a.bounds.center().x < cx).count();
    assert!(left == 2 || left == 3, "{left} on the left");
    for (i, element) in attrs.iter().enumerate() {
        for b in &attrs[i + 1..] {
            assert!(
                !element.bounds.intersects(&b.bounds),
                "{} overlaps {}",
                element.text,
                b.text
            );
        }
    }
    assert!(add_attribute(&mut diagram, element_id, "  ").is_empty());
}

#[test]
fn fk_follows_field_removal() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let p = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let element_id = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(400.0, 0.0),
    );
    add_field(&mut diagram, p, false, false);
    add_field(&mut diagram, p, true, false);
    connect_tables(&mut diagram, element_id, p).unwrap();
    let fk = diagram
        .get(element_id)
        .unwrap()
        .table()
        .unwrap()
        .constraints[0]
        .clone();
    assert_eq!(fk.referenced_fields, vec![1]);
    remove_field(&mut diagram, p, 0);
    let fk = diagram
        .get(element_id)
        .unwrap()
        .table()
        .unwrap()
        .constraints[0]
        .clone();
    assert_eq!(fk.referenced_fields, vec![0]);
    let parent = diagram.get(p).unwrap().table().unwrap();
    assert_eq!(parent.fields[fk.referenced_fields[0]].name, "id");
    let line = fk.line.unwrap();
    delete(&mut diagram, &[line]);
    assert!(diagram
        .get(element_id)
        .unwrap()
        .table()
        .unwrap()
        .constraints
        .is_empty());
}

#[test]
fn a_foreign_key_to_a_serial_key_is_a_plain_integer() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let p = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let element_id = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(400.0, 0.0),
    );
    let k = add_field(&mut diagram, p, true, false).unwrap();
    if let Some(ElementKind::Table(t)) = diagram.get_mut(p).map(|e| &mut e.kind) {
        t.fields[k].data_type = "SmallSerial".into();
    }
    let made = connect_tables(&mut diagram, element_id, p).unwrap();
    assert_eq!(made.len(), 3);
    let table = diagram.get(element_id).unwrap().table().unwrap();
    assert_eq!(table.fields.last().unwrap().data_type, "SMALLINT");
    assert!(table.fields.last().unwrap().foreign_key);
    assert_eq!(table.constraints[0].line, Some(made[0]));
    assert_eq!(referencing_type("serial8"), "BIGINT");
    assert_eq!(referencing_type("SERIAL"), "INTEGER");
    assert_eq!(referencing_type("NUMERIC(5)"), "NUMERIC(5)");
}

#[test]
fn flowchart_links_are_arrows_and_eap_packages_meet_at_a_bar() {
    let mut d = Diagram::new(DiagramKind::Flowchart, "f");
    let def = |c| crate::shapes::def(c).unwrap();
    let a = create_shape(&mut d, def("flow_process"), Point::new(100.0, 100.0));
    let element_id = create_shape(&mut d, def("flow_decision"), Point::new(100.0, 250.0));
    assert_eq!(d.get(a).unwrap().bounds.center(), Point::new(100.0, 100.0));
    let made = connect_shapes(&mut d, a, element_id).unwrap();
    let line = d.get(made[0]).unwrap().line().unwrap();
    assert!(line.line_end.arrow && !line.a.arrow);
    assert!(connect_shapes(&mut d, a, a).is_err());

    let mut diagram = Diagram::new(DiagramKind::Wbs, "e");
    let p1 = create_shape(&mut diagram, def("wbs_package"), Point::new(100.0, 50.0));
    let p2 = create_shape(&mut diagram, def("wbs_package"), Point::new(100.0, 250.0));
    let made = connect_shapes(&mut diagram, p1, p2).unwrap();
    assert_eq!(made.len(), 3);
    assert!(
        matches!(&diagram.get(made[0]).unwrap().kind, ElementKind::Shape { shape } if shape == "wbs_bar")
    );
    assert_eq!(diagram.get(made[0]).unwrap().kind.label(), "Connector bar");
}

#[test]
fn excalidraw_boards_start_elements_with_excalidraw_defaults() {
    let mut diagram = Diagram::new(DiagramKind::Excalidraw, "");
    let a = create_shape(
        &mut diagram,
        crate::shapes::def("sketch_rectangle").unwrap(),
        Point::new(100.0, 100.0),
    );
    let element_id = create_shape(
        &mut diagram,
        crate::shapes::def("sketch_ellipse").unwrap(),
        Point::new(400.0, 100.0),
    );
    let line = *connect_shapes(&mut diagram, a, element_id)
        .unwrap()
        .last()
        .unwrap();
    let rect = diagram.get(a).unwrap();
    assert_eq!(rect.style.fill.map(|c| c.3), Some(0));
    assert_eq!(rect.style.font.as_ref().unwrap().family, Font::HAND_FAMILY);
    assert_eq!(
        rect.extra.get(crate::extra::EDGES).map(String::as_str),
        Some("round")
    );
    assert!(!diagram
        .get(element_id)
        .unwrap()
        .extra
        .contains_key(crate::extra::EDGES));
    assert!(diagram.get(line).unwrap().line().unwrap().open_arrow);
}

#[test]
fn drawn_lines_glue_to_the_shapes_at_their_ends_and_stay_free_elsewhere() {
    let mut diagram = Diagram::new(DiagramKind::Excalidraw, "");
    let element_id = create_shape(
        &mut diagram,
        crate::shapes::def("sketch_rectangle").unwrap(),
        Point::new(100.0, 100.0),
    );
    let (inside, open) = (Point::new(100.0, 100.0), Point::new(500.0, 300.0));
    let id = draw_line(&mut diagram, (inside, Some(element_id)), (open, None), true).unwrap();
    let l = diagram.get(id).unwrap().line().unwrap();
    assert_eq!((l.a.element, l.line_end.element), (Some(element_id), None));
    assert!(l.line_end.arrow && !l.a.arrow && l.open_arrow && !l.smart);
    let route = crate::layout::route(&diagram, diagram.get(id).unwrap());
    assert_eq!(
        *route.last().unwrap(),
        open,
        "a free end stays where it was let go"
    );
    assert!(draw_line(
        &mut diagram,
        (inside, Some(element_id)),
        (inside, Some(element_id)),
        true
    )
    .is_none());

    let mut free = Diagram::new(DiagramKind::Free, "");
    let id = draw_line(&mut free, (inside, None), (open, None), false).unwrap();
    let line = free.get(id).unwrap().line().unwrap();
    assert!(!line.a.arrow && !line.line_end.arrow);
}

fn names_and_depths(diagram: &Diagram, element_id: ElementId) -> Vec<(String, u8)> {
    diagram
        .get(element_id)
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
    let mut diagram = Diagram::new(DiagramKind::Document, "");
    let orders = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let t = diagram.get(orders).unwrap().table().unwrap();
    assert_eq!(t.fields[0].name, "_id");
    assert_eq!(t.fields[0].data_type, OBJECT_ID);
    assert!(t.fields[0].primary_key);

    let items = add_field(&mut diagram, orders, false, false).unwrap();
    let after = add_field(&mut diagram, orders, false, false).unwrap();
    let sku = add_nested_field(&mut diagram, orders, items).unwrap();
    assert_eq!(sku, items + 1, "nested fields go right under their parent");
    let depths: Vec<u8> = names_and_depths(&diagram, orders)
        .iter()
        .map(|f| f.1)
        .collect();
    assert_eq!(depths, vec![0, 0, 1, 0]);
    let t = diagram.get(orders).unwrap().table().unwrap();
    assert_eq!(t.fields[items].data_type, OBJECT);
    assert_eq!(t.fields[after + 1].depth, 0);

    toggle_collapsed(&mut diagram, orders, items);
    let table = diagram.get(orders).unwrap().table().unwrap();
    assert_eq!(
        table.rows(),
        vec![0, 1, 3],
        "a collapsed field hides what is nested under it"
    );

    indent_field(&mut diagram, orders, 3, true);
    let depths: Vec<u8> = names_and_depths(&diagram, orders)
        .iter()
        .map(|f| f.1)
        .collect();
    assert_eq!(depths, vec![0, 0, 1, 1]);
    indent_field(&mut diagram, orders, 1, false);
    assert_eq!(
        names_and_depths(&diagram, orders)[1].1,
        0,
        "top-level fields cannot move out"
    );
    indent_field(&mut diagram, orders, 0, true);
    assert_eq!(
        names_and_depths(&diagram, orders)[0].1,
        0,
        "the first field has nothing to nest under"
    );

    remove_field(&mut diagram, orders, items);
    assert_eq!(
        names_and_depths(&diagram, orders).len(),
        1,
        "removing a field removes what it holds"
    );
}

#[test]
fn collections_reference_or_embed_each_other() {
    let mut diagram = Diagram::new(DiagramKind::Document, "");
    let orders = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let clients = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(400.0, 0.0),
    );
    rename_for_test(&mut diagram, clients, "clients");
    let line = connect_collections(&mut diagram, orders, clients).unwrap()[0];
    let t = diagram.get(orders).unwrap().table().unwrap();
    let field = t.fields.last().unwrap();
    assert_eq!(
        (field.name.as_str(), field.data_type.as_str()),
        ("clients_id", OBJECT_ID)
    );
    let l = diagram.get(line).unwrap().line().unwrap();
    assert!(l.dashed && l.line_end.arrow && !is_embedded(l));

    set_embedded(&mut diagram, line, true);
    let l = diagram.get(line).unwrap().line().unwrap();
    assert!(!l.dashed && !l.line_end.arrow && is_embedded(l));
    let table = diagram.get(orders).unwrap().table().unwrap();
    assert_eq!(table.fields.last().unwrap().data_type, OBJECT);
}

fn rename_for_test(diagram: &mut Diagram, id: ElementId, name: &str) {
    diagram.get_mut(id).unwrap().text = name.into();
}

#[test]
fn nested_fields_move_together() {
    let mut diagram = Diagram::new(DiagramKind::Document, "");
    let element_id = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let a = add_field(&mut diagram, element_id, false, false).unwrap();
    add_nested_field(&mut diagram, element_id, a).unwrap();
    let b = add_field(&mut diagram, element_id, false, false).unwrap();
    let rename = |d: &mut Diagram, i: usize, n: &str| {
        if let Some(ElementKind::Table(tb)) = d.get_mut(element_id).map(|e| &mut e.kind) {
            tb.fields[i].name = n.into();
        }
    };
    rename(&mut diagram, a, "a");
    rename(&mut diagram, a + 1, "a.x");
    rename(&mut diagram, b, "b");
    let order = |d: &Diagram| -> Vec<String> {
        names_and_depths(d, element_id)
            .into_iter()
            .map(|f| f.0)
            .collect()
    };
    assert_eq!(move_field_block(&mut diagram, element_id, b, true), Some(1));
    assert_eq!(order(&diagram), vec!["_id", "b", "a", "a.x"]);
    assert_eq!(
        move_field_block(&mut diagram, element_id, 1, false),
        Some(3)
    );
    assert_eq!(order(&diagram), vec!["_id", "a", "a.x", "b"]);
    assert_eq!(
        move_field_block(&mut diagram, element_id, 2, true),
        None,
        "a nested field stays inside its parent"
    );
}

#[test]
fn branches_out_of_a_tree_question_start_as_yes_then_no() {
    let mut diagram = Diagram::new(DiagramKind::Tree, "t");
    let def = |id| crate::shapes::def(id).unwrap();
    let q = create_shape(&mut diagram, def("tree_question"), Point::new(0.0, 0.0));
    let texts: Vec<String> = (0..3)
        .map(|i| {
            let element_id = create_shape(
                &mut diagram,
                def("tree_result"),
                Point::new(300.0, i as f32 * 90.0),
            );
            let line = connect_shapes(&mut diagram, q, element_id).unwrap()[0];
            diagram.get(line).unwrap().text.clone()
        })
        .collect();
    assert_eq!(texts, ["yes", "no", ""]);
    assert!(diagram
        .elements
        .iter()
        .filter_map(|e| e.line())
        .all(|l| !l.line_end.arrow));
}
