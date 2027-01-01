use cardinal_core::project::Project;
use cardinal_core::{edit, Diagram, DiagramKind, ElementKind, Point, Table};

use super::*;

fn logical() -> (Document, ElementId) {
    let mut diagram = Diagram::new(DiagramKind::Logical, "Loja");
    let id = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let mut doc = Document::from_project(1, Project::single(diagram));
    doc.select(vec![id]);
    (doc, id)
}

fn names(doc: &Document) -> Vec<String> {
    let (_, table) = table(doc).unwrap();
    table.fields.iter().map(|f| f.name.clone()).collect()
}

#[test]
fn adding_picks_the_new_field_and_a_key_is_a_key() {
    let (mut doc, id) = logical();
    assert_eq!(add(&mut doc, true), Some(0));
    assert_eq!(doc.field, Some((id, 0)));
    assert_eq!(add(&mut doc, false), Some(1));
    let (_, table) = table(&doc).unwrap();
    assert!(table.fields[0].primary_key);
    assert!(!table.fields[1].primary_key);
    assert_eq!(picked(&doc), Some(1));
}

#[test]
fn picking_twice_unpicks_and_nothing_acts_without_a_pick() {
    let (mut doc, _) = logical();
    add(&mut doc, false);
    assert!(pick(&mut doc, 0));
    assert_eq!(picked(&doc), None);
    assert!(!remove(&mut doc));
    assert!(!set_key(&mut doc, true));
    assert!(!pick(&mut doc, 5));
    assert!(pick(&mut doc, 0));
    assert_eq!(picked(&doc), Some(0));
}

#[test]
fn moving_keeps_the_field_picked_and_stops_at_the_ends() {
    let (mut doc, _) = logical();
    add(&mut doc, false);
    add(&mut doc, false);
    write(&mut doc, Part::Name, "preco");
    assert!(shift(&mut doc, true));
    assert_eq!(picked(&doc), Some(0));
    assert_eq!(names(&doc)[0], "preco");
    assert!(!shift(&mut doc, true));
    assert!(doc.undo().is_some());
    assert_eq!(names(&doc)[1], "preco");
}

#[test]
fn writing_sets_each_part_and_flags_toggle() {
    let (mut doc, _) = logical();
    add(&mut doc, false);
    write(&mut doc, Part::Name, "email");
    write(&mut doc, Part::Type, "TEXT");
    write(&mut doc, Part::Complement, "NOT NULL");
    write(&mut doc, Part::Dictionary, "Endereço de contato");
    set_unique(&mut doc, true);
    set_key(&mut doc, true);
    let (_, table) = table(&doc).unwrap();
    let field = &table.fields[0];
    assert_eq!(
        (
            field.name.as_str(),
            field.data_type.as_str(),
            field.complement.as_str(),
            field.dictionary.as_str()
        ),
        ("email", "TEXT", "NOT NULL", "Endereço de contato")
    );
    assert!(field.unique && field.primary_key);
    assert!(remove(&mut doc));
    assert!(names(&doc).is_empty());
    assert_eq!(doc.field, None);
}
