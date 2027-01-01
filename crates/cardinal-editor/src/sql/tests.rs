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
    diagram.get_mut(id).unwrap().text = "pedido".into();
    (Document::from_project(1, Project::single(diagram)), id)
}

fn table(doc: &Document, id: ElementId) -> &Table {
    doc.diagram.get(id).unwrap().table().unwrap()
}

#[test]
fn an_empty_table_gets_a_picked_field_then_a_key() {
    let (mut doc, id) = logical();
    add_first_field(&mut doc, id);
    assert_eq!(doc.selection, vec![id]);
    assert_eq!(doc.field, Some((id, 0)));
    add_key(&mut doc, id);
    assert!(table(&doc, id).fields.iter().any(|f| f.primary_key));
}

#[test]
fn a_field_takes_a_type_and_is_shown_by_name() {
    let (mut doc, id) = logical();
    add_first_field(&mut doc, id);
    let name = table(&doc, id).fields[0].name.clone();
    set_field_type(&mut doc, id, &name, "DATE");
    assert_eq!(table(&doc, id).fields[0].data_type, "DATE");
    doc.select(Vec::new());
    show_field(&mut doc, id, &name);
    assert_eq!(doc.field, Some((id, 0)));
}

#[test]
fn marking_a_version_turns_the_script_into_a_migration() {
    let (mut doc, id) = logical();
    add_key(&mut doc, id);
    assert!(last_snapshot(&doc).is_none());
    let label = mark_version(&mut doc);
    assert_eq!(
        last_snapshot(&doc).map(|s| s.label.as_str()),
        Some(label.as_str())
    );
    add_first_field(&mut doc, id);
    let migration = script(&doc, true).text;
    assert!(migration.contains("ALTER TABLE"), "{migration}");
    assert!(script(&doc, false).text.contains("CREATE TABLE"));
}

#[test]
fn the_migration_adds_and_drops_columns_and_warns_about_the_drop() {
    let parse = |text: &str| cardinal_interop::dsl::parse(text).unwrap().diagram;
    let before = parse("model logical \"m\"\ntable clients { id: INT pk; phone: VARCHAR(20); }\n");
    let now = parse("model logical \"m\"\ntable clients { id: INT pk; email: VARCHAR(120); }\n");
    assert!(migratable(&before, &now));
    let ddl = migration(&before, &now, Dialect::PostgreSql);
    assert!(ddl.text.contains("ADD COLUMN"), "{}", ddl.text);
    assert!(ddl.text.contains("DROP COLUMN"), "{}", ddl.text);
    assert!(!ddl.problems.is_empty());
    assert_ne!(migration(&before, &now, Dialect::Sqlite).text, ddl.text);
    assert!(!migratable(
        &before,
        &Diagram::new(DiagramKind::Flowchart, "f")
    ));
}
