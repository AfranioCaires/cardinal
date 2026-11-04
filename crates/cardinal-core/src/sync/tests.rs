//! Synchronization tests.

use super::*;
use crate::convert;
use crate::edit;

use crate::geom::Point;
use crate::project::ModelId;

fn conceptual() -> (Diagram, ElementId, ElementId) {
    let mut d = Diagram::new(DiagramKind::Conceptual, "Loja");
    let c = edit::create(&mut d, ElementKind::Entity, Point::new(100.0, 100.0));
    d.get_mut(c).unwrap().text = "Customer".into();
    let p = edit::create(&mut d, ElementKind::Entity, Point::new(500.0, 100.0));
    d.get_mut(p).unwrap().text = "Order".into();
    for (owner, name, id) in [(c, "code", true), (c, "name", false), (p, "number", true)] {
        let made = edit::attach_attribute(&mut d, Some(owner), Point::new(0.0, 0.0), id);
        d.get_mut(made[0]).unwrap().text = name.into();
    }
    edit::connect_conceptual(&mut d, c, p).unwrap();
    (d, c, p)
}

fn start() -> (Diagram, Diagram, ModelLink) {
    let (c, _, _) = conceptual();
    let opts = Options::default();
    let conv = convert::convert(&c, &opts);
    let link = link_new(ModelId("m1".into()), ModelId("m2".into()), &conv, &opts);
    (c, conv.logical.clone(), link)
}

fn table<'a>(d: &'a Diagram, name: &str) -> &'a Table {
    d.elements
        .iter()
        .find(|e| e.text.eq_ignore_ascii_case(name))
        .and_then(|e| e.table())
        .unwrap_or_else(|| panic!("no table {name}"))
}

#[test]
fn unchanged_is_noop() {
    let (c, l, link) = start();
    let p = plan(&c, &l, &link);
    assert!(p.is_noop(), "{:?}", p.changes);
}

#[test]
fn new_attribute_flows_and_manual_type_survives() {
    let (mut c, mut l, link) = start();
    let cid = l.elements.iter().find(|e| e.text == "Customer").unwrap().id;
    if let Some(ElementKind::Table(t)) = l.get_mut(cid).map(|e| &mut e.kind) {
        t.fields
            .iter_mut()
            .find(|f| f.name == "name")
            .unwrap()
            .data_type = "VARCHAR(80)".into();
    }
    let ent = c.elements.iter().find(|e| e.text == "Customer").unwrap().id;
    let made = edit::attach_attribute(&mut c, Some(ent), Point::new(0.0, 0.0), false);
    c.get_mut(made[0]).unwrap().text = "email".into();

    let p = plan(&c, &l, &link);
    let t = table(&p.result, "Customer");
    assert!(
        t.fields.iter().any(|f| f.name == "email"),
        "{:?}",
        p.changes
    );
    assert_eq!(
        t.fields
            .iter()
            .find(|f| f.name == "name")
            .unwrap()
            .data_type,
        "VARCHAR(80)"
    );
    assert_eq!(p.conflicts(), 0);
}

#[test]
fn new_entity_and_relationship_add_table_and_fk() {
    let (mut c, l, link) = start();
    let cli = c.elements.iter().find(|e| e.text == "Customer").unwrap().id;
    let cid = edit::create(&mut c, ElementKind::Entity, Point::new(100.0, 400.0));
    c.get_mut(cid).unwrap().text = "Cidade".into();
    let made = edit::attach_attribute(&mut c, Some(cid), Point::new(0.0, 0.0), true);
    c.get_mut(made[0]).unwrap().text = "id_cidade".into();
    edit::connect_conceptual(&mut c, cli, cid).unwrap();

    let p = plan(&c, &l, &link);
    assert!(
        p.result
            .elements
            .iter()
            .any(|e| e.text == "Cidade" && e.table().is_some()),
        "{:?}",
        p.changes
    );
    let fks: usize = p
        .result
        .elements
        .iter()
        .filter_map(|e| e.table())
        .map(|t| {
            t.constraints
                .iter()
                .filter(|c| c.kind == ConstraintKind::ForeignKey)
                .count()
        })
        .sum();
    let before: usize = l
        .elements
        .iter()
        .filter_map(|e| e.table())
        .map(|t| {
            t.constraints
                .iter()
                .filter(|c| c.kind == ConstraintKind::ForeignKey)
                .count()
        })
        .sum();
    assert_eq!(fks, before + 2, "{:?}", p.changes);
    let again = plan(&c, &p.result, &p.link);
    assert!(again.is_noop(), "{:?}", again.changes);
}

#[test]
fn removed_attribute_edited_in_logical_is_a_conflict() {
    let (mut c, mut l, link) = start();
    let cid = l.elements.iter().find(|e| e.text == "Customer").unwrap().id;
    if let Some(ElementKind::Table(t)) = l.get_mut(cid).map(|e| &mut e.kind) {
        t.fields
            .iter_mut()
            .find(|f| f.name == "name")
            .unwrap()
            .data_type = "TEXT".into();
    }
    let attr = c.elements.iter().find(|e| e.text == "name").unwrap().id;
    edit::delete(&mut c, &[attr]);
    let p = plan(&c, &l, &link);
    assert_eq!(p.conflicts(), 1, "{:?}", p.changes);
    assert!(table(&p.result, "Customer")
        .fields
        .iter()
        .any(|f| f.name == "name"));
}

#[test]
fn renamed_entity_renames_table() {
    let (mut c, l, link) = start();
    let e = c.elements.iter_mut().find(|e| e.text == "Order").unwrap();
    e.text = "Encomenda".into();
    let p = plan(&c, &l, &link);
    assert!(
        p.result.elements.iter().any(|e| e.text == "Encomenda"),
        "{:?}",
        p.changes
    );
    assert!(!p.result.elements.iter().any(|e| e.text == "Order"));
}
