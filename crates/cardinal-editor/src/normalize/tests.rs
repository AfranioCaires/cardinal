use cardinal_core::project::Project;
use cardinal_core::{edit, DiagramKind, Point, Table};

use super::*;

#[test]
fn transitive_dependency_is_reported_and_decomposed() {
    let report =
        analyse("Order(number, date, ssn, name, city)\nnumber -> date, ssn\nssn -> name, city")
            .unwrap();
    assert_eq!(report.form.label(), "2NF");
    assert_eq!(report.keys, [["number"]]);
    assert_eq!(report.problems.len(), 1);
    assert_eq!(report.problems[0].chain, "number → ssn → name, city");
    assert_eq!(report.rels.as_ref().map(Vec::len), Some(2));
}

#[test]
fn parse_errors_come_back_as_text() {
    assert!(analyse("a b c").is_err());
}

#[test]
fn a_table_starts_from_its_columns_keeps_what_is_typed_and_splits() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "Loja");
    let id = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    diagram.get_mut(id).unwrap().text = "Order".into();
    let mut doc = Document::from_project(1, Project::single(diagram));
    doc.select(vec![id]);
    for (key, name) in [(true, "number"), (false, "ssn"), (false, "name")] {
        let i = edit::add_field(&mut doc.diagram, id, key, false).unwrap();
        let ElementKind::Table(table) = &mut doc.diagram.get_mut(id).unwrap().kind else {
            unreachable!()
        };
        table.fields[i].name = name.into();
    }
    assert_eq!(
        table_fds(&doc.diagram, id).unwrap(),
        "Order(number, ssn, name)\nnumber -> ssn, name\n"
    );
    let text = "Order(number, ssn, name)\nnumber -> ssn\nssn -> name\n";
    save(&mut doc, id, text);
    assert_eq!(table_fds(&doc.diagram, id).unwrap(), text);
    let rels = analyse(text).unwrap().rels.unwrap();
    assert_eq!(apply(&mut doc, id, &rels), Ok(2));
    assert_eq!(doc.selection.len(), 2);
    assert!(!doc.diagram.get(id).unwrap().extra.contains_key(FDS_KEY));
}
