use super::*;

#[test]
fn no_changes() {
    let b = base();
    assert!(diff(&b.d, &b.d).is_empty());
    for dialect in Dialect::ALL {
        let ddl = migration_script(&[], &b.d, &b.d, dialect, &Options::default());
        assert_eq!(ddl.text, "");
        assert!(ddl.problems.is_empty());
    }
}

#[test]
fn table_added() {
    let b = base();
    let mut new = b.d.clone();
    let item = table(
        &mut new,
        "Item",
        vec![f("purchase", "INT"), f("seq", "INT"), f("qty", "INT")],
        vec![pk(&[0, 1])],
    );
    table_mut(&mut new, item)
        .constraints
        .push(fk(&[0], b.order, &[0]));
    check(
        "table_added",
        &b.d,
        &new,
        &[Change::TableAdded { table: item }],
    );
    let pg = migration_script(
        &diff(&b.d, &new),
        &b.d,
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
    let b = base();
    let mut new = b.d.clone();
    new.remove(&[b.order]);
    check(
        "table_removed",
        &b.d,
        &new,
        &[Change::TableRemoved { table: b.order }],
    );
    let ddl = migration_script(
        &diff(&b.d, &new),
        &b.d,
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
    let b = base();
    let mut new = b.d.clone();
    new.get_mut(b.customer).unwrap().text = "Customers".into();
    check(
        "table_renamed",
        &b.d,
        &new,
        &[Change::TableRenamed {
            table: pair(&b, b.customer),
            from: "Customer".into(),
            to: "Customers".into(),
        }],
    );
    let ms = migration_script(
        &diff(&b.d, &new),
        &b.d,
        &new,
        Dialect::SqlServer,
        &Options::default(),
    )
    .text;
    assert_eq!(ms, "EXEC sp_rename N'Customer', N'Customers';\n");
}
