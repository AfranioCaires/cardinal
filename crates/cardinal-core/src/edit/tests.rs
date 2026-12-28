//! Tests for the editing helpers.

use super::*;
use crate::geom::Point;
use crate::model::*;

#[test]
fn entity_to_entity_creates_relationship_with_cards() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let first = create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let second = create(&mut diagram, ElementKind::Entity, Point::new(400.0, 0.0));
    assert_eq!(diagram.get(second).unwrap().text, "Entity2");
    let made = connect_conceptual(&mut diagram, first, second).unwrap();
    assert_eq!(made.len(), 5);
    assert!(connect_conceptual(&mut diagram, made[0], made[0]).is_err());
    let conv = crate::convert::convert(&diagram, &Default::default());
    assert!(conv.logical.elements.iter().any(|e| e.table().is_some()));
}

#[test]
fn add_attribute_balances_sides_and_never_overlaps() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let element_id = create(&mut diagram, ElementKind::Entity, Point::new(300.0, 300.0));
    for text in ["*code", "name", "email", "phone", "city"] {
        assert_eq!(add_attribute(&mut diagram, element_id, text).len(), 2);
    }
    let attrs: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|x| matches!(x.kind, ElementKind::Attribute(_)))
        .collect();
    assert_eq!(attrs.len(), 5);
    let code = attrs.iter().find(|a| a.text == "code").unwrap();
    assert!(matches!(&code.kind, ElementKind::Attribute(attribute) if attribute.identifier));
    let cx = diagram.get(element_id).unwrap().bounds.center().x;
    let left = attrs.iter().filter(|a| a.bounds.center().x < cx).count();
    assert!(left == 2 || left == 3, "{left} on the left");
    for (i, element) in attrs.iter().enumerate() {
        for other in &attrs[i + 1..] {
            assert!(
                !element.bounds.intersects(&other.bounds),
                "{} overlaps {}",
                element.text,
                other.text
            );
        }
    }
    assert!(add_attribute(&mut diagram, element_id, "  ").is_empty());
}

#[test]
fn fk_follows_field_removal() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let referenced = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let element_id = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(400.0, 0.0),
    );
    add_field(&mut diagram, referenced, false, false);
    add_field(&mut diagram, referenced, true, false);
    connect_tables(&mut diagram, element_id, referenced).unwrap();
    let fk = diagram
        .get(element_id)
        .unwrap()
        .table()
        .unwrap()
        .constraints[0]
        .clone();
    assert_eq!(fk.referenced_fields, vec![1]);
    remove_field(&mut diagram, referenced, 0);
    let fk = diagram
        .get(element_id)
        .unwrap()
        .table()
        .unwrap()
        .constraints[0]
        .clone();
    assert_eq!(fk.referenced_fields, vec![0]);
    let parent = diagram.get(referenced).unwrap().table().unwrap();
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
    let referenced = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let element_id = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(400.0, 0.0),
    );
    let k = add_field(&mut diagram, referenced, true, false).unwrap();
    if let Some(ElementKind::Table(table)) = diagram.get_mut(referenced).map(|e| &mut e.kind) {
        table.fields[k].data_type = "SmallSerial".into();
    }
    let made = connect_tables(&mut diagram, element_id, referenced).unwrap();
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
    let mut flowchart = Diagram::new(DiagramKind::Flowchart, "f");
    let def = |c| crate::shapes::def(c).unwrap();
    let process = create_shape(
        &mut flowchart,
        def("flow_process"),
        Point::new(100.0, 100.0),
    );
    let decision = create_shape(
        &mut flowchart,
        def("flow_decision"),
        Point::new(100.0, 250.0),
    );
    assert_eq!(
        flowchart.get(process).unwrap().bounds.center(),
        Point::new(100.0, 100.0)
    );
    let made = connect_shapes(&mut flowchart, process, decision).unwrap();
    let line = flowchart.get(made[0]).unwrap().line().unwrap();
    assert!(line.line_end.arrow && !line.a.arrow);
    assert!(connect_shapes(&mut flowchart, process, process).is_err());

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
    let rectangle = create_shape(
        &mut diagram,
        crate::shapes::def("sketch_rectangle").unwrap(),
        Point::new(100.0, 100.0),
    );
    let ellipse = create_shape(
        &mut diagram,
        crate::shapes::def("sketch_ellipse").unwrap(),
        Point::new(400.0, 100.0),
    );
    let line = *connect_shapes(&mut diagram, rectangle, ellipse)
        .unwrap()
        .last()
        .unwrap();
    let rect = diagram.get(rectangle).unwrap();
    assert_eq!(rect.style.fill.map(|c| c.3), Some(0));
    assert_eq!(rect.style.font.as_ref().unwrap().family, Font::HAND_FAMILY);
    assert_eq!(
        rect.extra.get(crate::extra::EDGES).map(String::as_str),
        Some("round")
    );
    assert!(!diagram
        .get(ellipse)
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
    let line = diagram.get(id).unwrap().line().unwrap();
    assert_eq!(
        (line.a.element, line.line_end.element),
        (Some(element_id), None)
    );
    assert!(line.line_end.arrow && !line.a.arrow && line.open_arrow && !line.smart);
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
    let table = diagram.get(orders).unwrap().table().unwrap();
    assert_eq!(table.fields[0].name, "_id");
    assert_eq!(table.fields[0].data_type, OBJECT_ID);
    assert!(table.fields[0].primary_key);

    let items = add_field(&mut diagram, orders, false, false).unwrap();
    let after = add_field(&mut diagram, orders, false, false).unwrap();
    let sku = add_nested_field(&mut diagram, orders, items).unwrap();
    assert_eq!(sku, items + 1, "nested fields go right under their parent");
    let depths: Vec<u8> = names_and_depths(&diagram, orders)
        .iter()
        .map(|f| f.1)
        .collect();
    assert_eq!(depths, vec![0, 0, 1, 0]);
    let table = diagram.get(orders).unwrap().table().unwrap();
    assert_eq!(table.fields[items].data_type, OBJECT);
    assert_eq!(table.fields[after + 1].depth, 0);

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
    let table = diagram.get(orders).unwrap().table().unwrap();
    let field = table.fields.last().unwrap();
    assert_eq!(
        (field.name.as_str(), field.data_type.as_str()),
        ("clients_id", OBJECT_ID)
    );
    let link = diagram.get(line).unwrap().line().unwrap();
    assert!(link.dashed && link.line_end.arrow && !is_embedded(link));

    set_embedded(&mut diagram, line, true);
    let link = diagram.get(line).unwrap().line().unwrap();
    assert!(!link.dashed && !link.line_end.arrow && is_embedded(link));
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
    let first = add_field(&mut diagram, element_id, false, false).unwrap();
    add_nested_field(&mut diagram, element_id, first).unwrap();
    let second = add_field(&mut diagram, element_id, false, false).unwrap();
    let rename = |diagram: &mut Diagram, i: usize, name: &str| {
        if let Some(ElementKind::Table(tb)) = diagram.get_mut(element_id).map(|e| &mut e.kind) {
            tb.fields[i].name = name.into();
        }
    };
    rename(&mut diagram, first, "a");
    rename(&mut diagram, first + 1, "a.x");
    rename(&mut diagram, second, "b");
    let order = |d: &Diagram| -> Vec<String> {
        names_and_depths(d, element_id)
            .into_iter()
            .map(|f| f.0)
            .collect()
    };
    assert_eq!(
        move_field_block(&mut diagram, element_id, second, true),
        Some(1)
    );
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
    let question = create_shape(&mut diagram, def("tree_question"), Point::new(0.0, 0.0));
    let texts: Vec<String> = (0..3)
        .map(|i| {
            let element_id = create_shape(
                &mut diagram,
                def("tree_result"),
                Point::new(300.0, i as f32 * 90.0),
            );
            let line = connect_shapes(&mut diagram, question, element_id).unwrap()[0];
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

fn shape(diagram: &mut Diagram, id: &str) -> ElementId {
    create(
        diagram,
        ElementKind::Shape { shape: id.into() },
        Point::new(0.0, 0.0),
    )
}

#[test]
fn a_shape_style_carries_fill_corners_and_stroke_to_another_shape() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
    let from = shape(&mut diagram, "process");
    let to = shape(&mut diagram, "decision");
    let source = diagram.get_mut(from).unwrap();
    source.style.fill = Some(crate::rgb(0xff0000));
    source.style.corner_radius = Some(6.0);
    source
        .extra
        .insert(crate::extra::STROKE_WIDTH.into(), "4".into());
    source
        .extra
        .insert(crate::extra::STROKE_STYLE.into(), "dotted".into());
    let look = style_of(source);
    let target = diagram.get_mut(to).unwrap();
    target.style.sides = Some(Sides::ALL);
    apply_style(target, &look);
    assert_eq!(target.style.fill, Some(crate::rgb(0xff0000)));
    assert_eq!(target.style.corner_radius, Some(6.0));
    assert_eq!(target.style.sides, Some(Sides::ALL));
    assert_eq!(crate::extra::stroke_width(&target.extra), Some(4.0));
    assert_eq!(
        crate::extra::StrokeStyle::of(&target.extra),
        crate::extra::StrokeStyle::Dotted
    );
}

#[test]
fn a_line_style_leaves_a_shape_its_fill_and_a_line_takes_its_arrows() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
    let target = shape(&mut diagram, "process");
    let line = diagram.add(
        ElementKind::Line(Line {
            width: 2.5,
            dashed: true,
            ..Line::default()
        }),
        Default::default(),
        "",
    );
    let other = diagram.add(ElementKind::Line(Line::default()), Default::default(), "");
    let source = diagram.get_mut(line).unwrap();
    source.line_mut().unwrap().line_end.arrow = true;
    source.style.border = Some(crate::rgb(0x00ff00));
    let look = style_of(source);

    let shape = diagram.get_mut(target).unwrap();
    shape.style.fill = Some(crate::rgb(0xff0000));
    apply_style(shape, &look);
    assert_eq!(shape.style.fill, Some(crate::rgb(0xff0000)));
    assert_eq!(shape.style.border, Some(crate::rgb(0x00ff00)));

    let line = diagram.get_mut(other).unwrap();
    apply_style(line, &look);
    let drawn = line.line().unwrap();
    assert!(drawn.dashed && drawn.line_end.arrow);
    assert_eq!(drawn.width, 2.5);
}

#[test]
fn same_kind_finds_only_unlocked_elements_of_the_same_shape() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
    let first = shape(&mut diagram, "process");
    let second = shape(&mut diagram, "process");
    let locked = shape(&mut diagram, "process");
    shape(&mut diagram, "decision");
    diagram.get_mut(locked).unwrap().locked = true;
    let look = style_of(diagram.get(first).unwrap());
    assert_eq!(same_kind(&diagram, &look), vec![first, second]);
}

#[test]
fn duplicate_copies_the_shapes_and_the_line_between_them_beside_the_originals() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
    let shape = || ElementKind::Shape {
        shape: "rect".into(),
    };
    let top = diagram.add(shape(), crate::geom::Rect::new(0.0, 0.0, 100.0, 60.0), "A");
    let bottom = diagram.add(
        shape(),
        crate::geom::Rect::new(0.0, 160.0, 100.0, 60.0),
        "B",
    );
    connect(&mut diagram, top, bottom).unwrap();
    let before = diagram.elements.len();
    let line = diagram.elements.last().unwrap().id;
    let copies = duplicate(&mut diagram, &[top, bottom, line], 24.0);
    assert_eq!(diagram.elements.len(), before * 2);
    assert_eq!(copies.len(), 3);
    let first = diagram.get(copies[0]).unwrap();
    assert_eq!(
        (first.bounds.x, first.bounds.y, first.text.as_str()),
        (24.0, 24.0, "A")
    );
    let copied_line = copies
        .iter()
        .filter_map(|id| diagram.get(*id)?.line())
        .next()
        .unwrap();
    assert!(copies.contains(&copied_line.a.element.unwrap()));
}

#[test]
fn a_field_is_written_as_its_name_and_type_and_keeps_the_type_left_out() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let table = create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let i = add_field(&mut diagram, table, false, false).unwrap();
    let shown =
        |diagram: &Diagram| field_text(&diagram.get(table).unwrap().table().unwrap().fields[i]);
    write_field(&mut diagram, table, i, " email : TEXT ");
    assert_eq!(shown(&diagram), "email: TEXT");
    write_field(&mut diagram, table, i, "login");
    assert_eq!(shown(&diagram), "login: TEXT");
    write_field(&mut diagram, table, i, " : INT");
    assert_eq!(shown(&diagram), "login: TEXT");
}
