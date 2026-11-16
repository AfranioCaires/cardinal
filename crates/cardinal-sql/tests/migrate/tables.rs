use super::*;

#[test]
fn no_changes() {
    let start = base();
    assert!(diff(&start.d, &start.d).is_empty());
    for dialect in Dialect::ALL {
        let ddl = migration_script(&[], &start.d, &start.d, dialect, &Options::default());
        assert_eq!(ddl.text, "");
        assert!(ddl.problems.is_empty());
    }
}

#[test]
fn table_added() {
    let start = base();
    let mut new = start.d.clone();
    let item = table(
        &mut new,
        "Item",
        vec![f("purchase", "INT"), f("seq", "INT"), f("qty", "INT")],
        vec![pk(&[0, 1])],
    );
    table_mut(&mut new, item)
        .constraints
        .push(fk(&[0], start.order, &[0]));
    check(
        "table_added",
        &start.d,
        &new,
        &[Change::TableAdded { table: item }],
    );
    let pg = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::PostgreSql,
        &Options::default(),
    )
    .text;
    assert_eq!(
        pg,
        "CREATE TABLE Item (\n    purchase INTEGER,\n    seq INTEGER,\n    qty INTEGER,\n    PRIMARY KEY (purchase, seq)\n);\nALTER TABLE Item ADD CONSTRAINT FK_Item_2 FOREIGN KEY (purchase) REFERENCES Purchase (number);\n"
    );
}

#[test]
fn table_removed() {
    let start = base();
    let mut new = start.d.clone();
    new.remove(&[start.order]);
    check(
        "table_removed",
        &start.d,
        &new,
        &[Change::TableRemoved { table: start.order }],
    );
    let ddl = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::MySql,
        &Options::default(),
    );
    assert_eq!(ddl.text, "DROP TABLE Purchase;\n");
    assert_eq!(ddl.problems[0].severity, Severity::Warning);
    assert_eq!(
        ddl.problems[0].message,
        "Table \"Purchase\" will be dropped and its data will be lost."
    );
}

#[test]
fn table_renamed() {
    let start = base();
    let mut new = start.d.clone();
    new.get_mut(start.customer).unwrap().text = "Customers".into();
    check(
        "table_renamed",
        &start.d,
        &new,
        &[Change::TableRenamed {
            table: pair(&start, start.customer),
            from: "Customer".into(),
            to: "Customers".into(),
        }],
    );
    let ms = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::SqlServer,
        &Options::default(),
    )
    .text;
    assert_eq!(ms, "EXEC sp_rename N'Customer', N'Customers';\n");
}
