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
    let s = suggest_conceptual(&imp.diagram);
    let d = &s.diagram;
    let names = |k: fn(&ElementKind) -> bool| -> Vec<String> {
        let mut v: Vec<String> = d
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
    let ab = d.elements.iter().find(|e| e.text == "ab").unwrap().id;
    assert!(d
        .neighbors(ab)
        .iter()
        .any(|n| d.get(*n).is_some_and(|x| x.text == "qty")));
    let a = d.elements.iter().find(|e| e.text == "a").unwrap().id;
    let ident: Vec<&Element> = d
        .neighbors(a)
        .into_iter()
        .filter_map(|n| d.get(n))
        .filter(|e| matches!(&e.kind, ElementKind::Attribute(x) if x.identifier))
        .collect();
    assert_eq!(ident.len(), 1);
    assert_eq!(ident[0].text, "id");
    let r = d.elements.iter().find(|e| e.text == "a_c").unwrap().id;
    let card_at_a = d
        .lines_of(r)
        .find(|l| l.line().unwrap().a.element == Some(a) || l.line().unwrap().b.element == Some(a))
        .and_then(|l| d.card_of_line(l.id))
        .unwrap();
    assert!(matches!(&card_at_a.kind, ElementKind::Cardinality(c) if c.card == Card::ZeroOne));
    assert!(s.notes.iter().any(|n| n.contains("N:N")), "{:?}", s.notes);
}
