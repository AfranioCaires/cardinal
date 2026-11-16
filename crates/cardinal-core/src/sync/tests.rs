//! Synchronization tests.

use super::*;
use crate::convert;
use crate::edit;

use crate::geom::Point;
use crate::project::ModelId;

fn conceptual() -> (Diagram, ElementId, ElementId) {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "Loja");
    let customer = edit::create(&mut diagram, ElementKind::Entity, Point::new(100.0, 100.0));
    diagram.get_mut(customer).unwrap().text = "Customer".into();
    let order = edit::create(&mut diagram, ElementKind::Entity, Point::new(500.0, 100.0));
    diagram.get_mut(order).unwrap().text = "Order".into();
    for (owner, name, id) in [
        (customer, "code", true),
        (customer, "name", false),
        (order, "number", true),
    ] {
        let made = edit::attach_attribute(&mut diagram, Some(owner), Point::new(0.0, 0.0), id);
        diagram.get_mut(made[0]).unwrap().text = name.into();
    }
    edit::connect_conceptual(&mut diagram, customer, order).unwrap();
    (diagram, customer, order)
}

fn start() -> (Diagram, Diagram, ModelLink) {
    let (diagram, _, _) = conceptual();
    let opts = Options::default();
    let conv = convert::convert(&diagram, &opts);
    let link = link_new(ModelId("m1".into()), ModelId("m2".into()), &conv, &opts);
    (diagram, conv.logical, link)
}

fn table<'a>(diagram: &'a Diagram, name: &str) -> &'a Table {
    diagram
        .elements
        .iter()
        .find(|e| e.text.eq_ignore_ascii_case(name))
        .and_then(|e| e.table())
        .unwrap_or_else(|| panic!("no table {name}"))
}

#[test]
fn unchanged_is_noop() {
    let (conceptual_diagram, diagram, link) = start();
    let sync_plan = plan(&conceptual_diagram, &diagram, &link);
    assert!(sync_plan.is_noop(), "{:?}", sync_plan.changes);
}

#[test]
fn new_attribute_flows_and_manual_type_survives() {
    let (mut conceptual_diagram, mut diagram, link) = start();
    let cid = diagram
        .elements
        .iter()
        .find(|e| e.text == "Customer")
        .unwrap()
        .id;
    if let Some(ElementKind::Table(customer)) = diagram.get_mut(cid).map(|e| &mut e.kind) {
        customer
            .fields
            .iter_mut()
            .find(|f| f.name == "name")
            .unwrap()
            .data_type = "VARCHAR(80)".into();
    }
    let ent = conceptual_diagram
        .elements
        .iter()
        .find(|e| e.text == "Customer")
        .unwrap()
        .id;
    let made = edit::attach_attribute(
        &mut conceptual_diagram,
        Some(ent),
        Point::new(0.0, 0.0),
        false,
    );
    conceptual_diagram.get_mut(made[0]).unwrap().text = "email".into();

    let sync_plan = plan(&conceptual_diagram, &diagram, &link);
    let customer = table(&sync_plan.result, "Customer");
    assert!(
        customer.fields.iter().any(|f| f.name == "email"),
        "{:?}",
        sync_plan.changes
    );
    assert_eq!(
        customer
            .fields
            .iter()
            .find(|f| f.name == "name")
            .unwrap()
            .data_type,
        "VARCHAR(80)"
    );
    assert_eq!(sync_plan.conflicts(), 0);
}

#[test]
fn new_entity_and_relationship_add_table_and_fk() {
    let (mut conceptual_diagram, diagram, link) = start();
    let cli = conceptual_diagram
        .elements
        .iter()
        .find(|e| e.text == "Customer")
        .unwrap()
        .id;
    let cid = edit::create(
        &mut conceptual_diagram,
        ElementKind::Entity,
        Point::new(100.0, 400.0),
    );
    conceptual_diagram.get_mut(cid).unwrap().text = "Cidade".into();
    let made = edit::attach_attribute(
        &mut conceptual_diagram,
        Some(cid),
        Point::new(0.0, 0.0),
        true,
    );
    conceptual_diagram.get_mut(made[0]).unwrap().text = "id_cidade".into();
    edit::connect_conceptual(&mut conceptual_diagram, cli, cid).unwrap();

    let sync_plan = plan(&conceptual_diagram, &diagram, &link);
    assert!(
        sync_plan
            .result
            .elements
            .iter()
            .any(|e| e.text == "Cidade" && e.table().is_some()),
        "{:?}",
        sync_plan.changes
    );
    let fks: usize = sync_plan
        .result
        .elements
        .iter()
        .filter_map(|e| e.table())
        .map(|customer| {
            customer
                .constraints
                .iter()
                .filter(|conceptual_diagram| conceptual_diagram.kind == ConstraintKind::ForeignKey)
                .count()
        })
        .sum();
    let before: usize = diagram
        .elements
        .iter()
        .filter_map(|e| e.table())
        .map(|customer| {
            customer
                .constraints
                .iter()
                .filter(|conceptual_diagram| conceptual_diagram.kind == ConstraintKind::ForeignKey)
                .count()
        })
        .sum();
    assert_eq!(fks, before + 2, "{:?}", sync_plan.changes);
    let again = plan(&conceptual_diagram, &sync_plan.result, &sync_plan.link);
    assert!(again.is_noop(), "{:?}", again.changes);
}

#[test]
fn removed_attribute_edited_in_logical_is_a_conflict() {
    let (mut conceptual_diagram, mut diagram, link) = start();
    let cid = diagram
        .elements
        .iter()
        .find(|e| e.text == "Customer")
        .unwrap()
        .id;
    if let Some(ElementKind::Table(customer)) = diagram.get_mut(cid).map(|e| &mut e.kind) {
        customer
            .fields
            .iter_mut()
            .find(|f| f.name == "name")
            .unwrap()
            .data_type = "TEXT".into();
    }
    let attr = conceptual_diagram
        .elements
        .iter()
        .find(|e| e.text == "name")
        .unwrap()
        .id;
    edit::delete(&mut conceptual_diagram, &[attr]);
    let sync_plan = plan(&conceptual_diagram, &diagram, &link);
    assert_eq!(sync_plan.conflicts(), 1, "{:?}", sync_plan.changes);
    assert!(table(&sync_plan.result, "Customer")
        .fields
        .iter()
        .any(|f| f.name == "name"));
}

#[test]
fn renamed_entity_renames_table() {
    let (mut conceptual_diagram, diagram, link) = start();
    let element = conceptual_diagram
        .elements
        .iter_mut()
        .find(|e| e.text == "Order")
        .unwrap();
    element.text = "Encomenda".into();
    let sync_plan = plan(&conceptual_diagram, &diagram, &link);
    assert!(
        sync_plan
            .result
            .elements
            .iter()
            .any(|e| e.text == "Encomenda"),
        "{:?}",
        sync_plan.changes
    );
    assert!(!sync_plan.result.elements.iter().any(|e| e.text == "Order"));
}
