use super::*;
use cardinal_core::model::*;

fn col(n: &str, t: &str, nullable: bool) -> SchemaColumn {
    SchemaColumn {
        nullable,
        ..SchemaColumn::new(n, t)
    }
}

#[test]
fn builds_tables_keys_and_lines() {
    let s = Schema {
        name: "x".into(),
        tables: vec![
            SchemaTable {
                name: "customer".into(),
                columns: vec![col("id", "INT", false), col("email", "VARCHAR(80)", false)],
                primary_key: Some(KeyDef {
                    name: String::new(),
                    columns: vec!["id".into()],
                }),
                uniques: vec![KeyDef {
                    name: String::new(),
                    columns: vec!["email".into()],
                }],
                ..Default::default()
            },
            SchemaTable {
                name: "order".into(),
                columns: vec![
                    col("id", "INT", false),
                    SchemaColumn {
                        default: Some("1".into()),
                        ..col("customer_id", "INT", true)
                    },
                ],
                primary_key: Some(KeyDef {
                    name: "pk_order".into(),
                    columns: vec!["id".into()],
                }),
                foreign_keys: vec![
                    ForeignKeyDef {
                        columns: vec!["customer_id".into()],
                        ref_table: "Customer".into(),
                        on_delete: "CASCADE".into(),
                        ..Default::default()
                    },
                    ForeignKeyDef {
                        columns: vec!["x".into()],
                        ref_table: "nothing".into(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
        ],
    };
    let mut imp = schema_to_imported(&s);
    cardinal_layout::arrange(&mut imp.diagram, &cardinal_layout::LayoutOptions::default());
    let d = &imp.diagram;
    assert_eq!(imp.warnings.len(), 1, "{:?}", imp.warnings);
    let ord = d.elements.iter().find(|e| e.text == "order").unwrap();
    let t = ord.table().unwrap();
    assert!(t.fields[1].foreign_key && !t.fields[0].foreign_key && t.fields[0].primary_key);
    assert_eq!(t.fields[1].complement, "DEFAULT 1");
    let fk = t
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey)
        .unwrap();
    assert_eq!(fk.referenced_fields, vec![0]);
    assert_eq!(fk.on_delete, "CASCADE");
    let line = d.get(fk.line.unwrap()).unwrap().line().unwrap();
    assert_eq!(line.a.element, Some(ord.id));
    assert!(line.b.arrow);
    let cards: Vec<(Card, bool)> = d
        .elements
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Cardinality(c) => Some((c.card, c.at_b)),
            _ => None,
        })
        .collect();
    assert_eq!(cards, vec![(Card::ZeroMany, false), (Card::ZeroOne, true)]);
    let cust = d
        .elements
        .iter()
        .find(|e| e.text == "customer")
        .unwrap()
        .table()
        .unwrap();
    assert!(cust.fields[1].unique && cust.fields[1].complement == "NOT NULL");
    assert!(
        d.elements
            .iter()
            .find(|e| e.text == "customer")
            .unwrap()
            .bounds
            .x
            < ord.bounds.x
    );
}
