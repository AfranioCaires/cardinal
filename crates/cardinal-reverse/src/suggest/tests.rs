use super::helpers::name_from_fk_column;
use super::*;

#[test]
fn fk_column_names_reveal_relationships() {
    assert_eq!(
        name_from_fk_column("fk_Employee_Manages_Id", "Employee", "Id").as_deref(),
        Some("Manages")
    );
    assert_eq!(
        name_from_fk_column("fk_Customer_Id", "Customer", "Id"),
        None
    );
}

#[test]
fn association_table_becomes_nn_with_attribute() {
    let imp = crate::import_sql(
        "CREATE TABLE a (id INT PRIMARY KEY, name VARCHAR(10));
         CREATE TABLE b (id INT PRIMARY KEY);
         CREATE TABLE c (id INT PRIMARY KEY, a_id INT REFERENCES a(id));
         CREATE TABLE ab (a_id INT REFERENCES a(id), b_id INT REFERENCES b(id), qty INT, PRIMARY KEY (a_id, b_id));",
        cardinal_sql::Dialect::Generic,
    )
    .unwrap();
    let suggestion = suggest_conceptual(&imp.diagram);
    let diagram = &suggestion.diagram;
    let names = |k: fn(&ElementKind) -> bool| -> Vec<String> {
        let mut v: Vec<String> = diagram
            .elements
            .iter()
            .filter(|e| k(&e.kind))
            .map(|e| e.text.clone())
            .collect();
        v.sort();
        v
    };
    assert_eq!(
        names(|k| matches!(k, ElementKind::Entity)),
        vec!["a", "b", "c"]
    );
    assert_eq!(
        names(|k| matches!(k, ElementKind::Relationship)),
        vec!["a_c", "ab"]
    );
    let ab = diagram.elements.iter().find(|e| e.text == "ab").unwrap().id;
    assert!(diagram
        .neighbors(ab)
        .iter()
        .any(|n| diagram.get(*n).is_some_and(|x| x.text == "qty")));
    let entity_a = diagram.elements.iter().find(|e| e.text == "a").unwrap().id;
    let ident: Vec<&Element> = diagram
        .neighbors(entity_a)
        .into_iter()
        .filter_map(|n| diagram.get(n))
        .filter(|e| matches!(&e.kind, ElementKind::Attribute(x) if x.identifier))
        .collect();
    assert_eq!(ident.len(), 1);
    assert_eq!(ident[0].text, "id");
    let element_id = diagram
        .elements
        .iter()
        .find(|e| e.text == "a_c")
        .unwrap()
        .id;
    let card_at_a = diagram
        .lines_of(element_id)
        .find(|l| {
            l.line().unwrap().a.element == Some(entity_a)
                || l.line().unwrap().line_end.element == Some(entity_a)
        })
        .and_then(|l| diagram.card_of_line(l.id))
        .unwrap();
    assert!(
        matches!(&card_at_a.kind, ElementKind::Cardinality(cardinality) if cardinality.card == Card::ZeroOne)
    );
    assert!(
        suggestion.notes.iter().any(|n| n.contains("N:N")),
        "{:?}",
        suggestion.notes
    );
}
