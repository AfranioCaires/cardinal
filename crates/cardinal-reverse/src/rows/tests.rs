use super::*;
use cardinal_core::model::*;

fn col(table: &str, text: &str, ty: &str, nullable: bool, pos: i64) -> ColumnRow {
    ColumnRow {
        table: table.into(),
        name: text.into(),
        data_type: ty.into(),
        nullable,
        position: pos,
        ..Default::default()
    }
}

fn key(
    table: &str,
    name: &str,
    kind: KeyKind,
    text: &str,
    pos: i64,
    reference: Option<(&str, &str)>,
) -> ConstraintRow {
    ConstraintRow {
        table: table.into(),
        name: name.into(),
        kind,
        column: text.into(),
        position: pos,
        ref_table: reference.map(|x| x.0.to_string()),
        ref_column: reference.map(|x| x.1.to_string()),
        on_delete: if reference.is_some() {
            "CASCADE".into()
        } else {
            String::new()
        },
        on_update: if reference.is_some() {
            "NO ACTION".into()
        } else {
            String::new()
        },
    }
}

#[test]
fn fake_mysql_rows_map_to_schema_and_diagram() {
    let tables = vec![
        TableRow {
            name: "order".into(),
            comment: "Orders".into(),
        },
        TableRow {
            name: "customer".into(),
            comment: String::new(),
        },
    ];
    let columns = vec![
        col("order", "customer_id", "int", true, 2),
        col("order", "id", "int", false, 1),
        col("customer", "id", "int", false, 1),
        ColumnRow {
            extra: "auto_increment".into(),
            default: Some("".into()),
            ..col("customer", "code", "int", false, 2)
        },
        col("item", "x", "int", false, 1),
    ];
    let cons = vec![
        key("order", "PRIMARY", KeyKind::Primary, "id", 1, None),
        key("customer", "PRIMARY", KeyKind::Primary, "id", 1, None),
        key("customer", "uq_code", KeyKind::Unique, "code", 1, None),
        key(
            "order",
            "fk_ord_cust",
            KeyKind::Foreign,
            "customer_id",
            1,
            Some(("customer", "id")),
        ),
    ];
    let schema = schema_from_rows("shop", &tables, &columns, &cons);
    assert_eq!(
        schema
            .tables
            .iter()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>(),
        vec!["customer", "order"]
    );
    let schema_table = &schema.tables[1];
    assert_eq!(schema_table.columns[0].name, "id");
    assert_eq!(schema_table.primary_key.as_ref().unwrap().name, "");
    assert_eq!(schema_table.foreign_keys[0].on_delete, "CASCADE");
    assert_eq!(schema_table.foreign_keys[0].on_update, "");
    assert_eq!(schema_table.comment, "Orders");
    let diagram = crate::schema_to_imported(&schema).diagram;
    let ord = diagram.elements.iter().find(|e| e.text == "order").unwrap();
    assert_eq!(ord.dictionary, "Orders");
    let table = ord.table().unwrap();
    assert!(table.fields[1].foreign_key);
    let cust = diagram
        .elements
        .iter()
        .find(|e| e.text == "customer")
        .unwrap()
        .table()
        .unwrap();
    assert_eq!(cust.fields[1].complement, "NOT NULL auto_increment");
    assert!(cust.fields[1].unique);
    assert!(cust
        .constraints
        .iter()
        .any(|c| c.kind == ConstraintKind::Unique && c.name == "uq_code"));
}

#[test]
fn composite_keys_keep_column_order() {
    let tables = vec![
        TableRow {
            name: "a".into(),
            ..Default::default()
        },
        TableRow {
            name: "b".into(),
            ..Default::default()
        },
    ];
    let columns = vec![
        col("a", "x", "int", false, 1),
        col("a", "y", "int", false, 2),
        col("b", "p", "int", false, 1),
        col("b", "q", "int", false, 2),
    ];
    let cons = vec![
        key("a", "pk_a", KeyKind::Primary, "y", 2, None),
        key("a", "pk_a", KeyKind::Primary, "x", 1, None),
        key("b", "fk", KeyKind::Foreign, "q", 2, Some(("a", "y"))),
        key("b", "fk", KeyKind::Foreign, "p", 1, Some(("a", "x"))),
    ];
    let schema = schema_from_rows("t", &tables, &columns, &cons);
    assert_eq!(
        schema.tables[0].primary_key.as_ref().unwrap().columns,
        vec!["x", "y"]
    );
    assert_eq!(schema.tables[1].foreign_keys[0].columns, vec!["p", "q"]);
    assert_eq!(schema.tables[1].foreign_keys[0].ref_columns, vec!["x", "y"]);
}
