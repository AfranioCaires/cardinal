use super::*;

#[test]
fn column_added() {
    let start = base();
    let mut new = start.d.clone();
    table_mut(&mut new, start.customer)
        .fields
        .push(fc("phone", "VARCHAR(20)", "DEFAULT ''"));
    check(
        "column_added",
        &start.d,
        &new,
        &[Change::ColumnAdded {
            table: pair(&start, start.customer),
            column: "phone".into(),
        }],
    );
    let ora = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::Oracle,
        &Options::default(),
    )
    .text;
    assert_eq!(
        ora,
        "ALTER TABLE Customer ADD (phone VARCHAR2(20) DEFAULT '');\n"
    );
}

#[test]
fn column_added_with_key_rebuilds_on_sqlite() {
    let start = base();
    let mut new = start.d.clone();
    let customer = table_mut(&mut new, start.customer);
    customer.fields.push(fc("tax_id", "CHAR(11)", "NOT NULL"));
    customer.constraints.push(uq(&[3]));
    check(
        "column_added_unique",
        &start.d,
        &new,
        &[
            Change::ColumnAdded {
                table: pair(&start, start.customer),
                column: "tax_id".into(),
            },
            Change::ConstraintAdded {
                table: pair(&start, start.customer),
                kind: ConstraintKind::Unique,
                index: 2,
            },
        ],
    );
    let ddl = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::Sqlite,
        &Options::default(),
    );
    assert!(
        ddl.text.starts_with(
            "PRAGMA foreign_keys = OFF;\nBEGIN TRANSACTION;\nCREATE TABLE new_Customer ("
        ),
        "{}",
        ddl.text
    );
    assert!(ddl.text.contains("INSERT INTO new_Customer (code, name, email) SELECT code, name, email FROM Customer;\nDROP TABLE Customer;\nALTER TABLE new_Customer RENAME TO Customer;\nPRAGMA foreign_key_check;\nCOMMIT;\nPRAGMA foreign_keys = ON;\n"), "{}", ddl.text);
}

#[test]
fn column_removed() {
    let start = base();
    let mut new = start.d.clone();
    let customer = table_mut(&mut new, start.customer);
    customer.fields.remove(1);
    customer.constraints[1].fields = vec![1];
    check(
        "column_removed",
        &start.d,
        &new,
        &[Change::ColumnRemoved {
            table: pair(&start, start.customer),
            column: "name".into(),
        }],
    );
    let ddl = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::PostgreSql,
        &Options::default(),
    );
    assert_eq!(ddl.text, "ALTER TABLE Customer DROP COLUMN name;\n");
    assert_eq!(ddl.problems.len(), 1);
    assert!(
        ddl.problems[0].severity == Severity::Warning
            && ddl.problems[0]
                .message
                .contains("\"Customer.name\" will be dropped")
    );
}

#[test]
fn column_renamed() {
    let start = base();
    let mut new = start.d.clone();
    table_mut(&mut new, start.customer).fields[2].name = "e_mail".into();
    check(
        "column_renamed",
        &start.d,
        &new,
        &[Change::ColumnRenamed {
            table: pair(&start, start.customer),
            from: "email".into(),
            to: "e_mail".into(),
        }],
    );
    let pg = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::PostgreSql,
        &Options::default(),
    )
    .text;
    assert_eq!(pg, "ALTER TABLE Customer RENAME COLUMN email TO e_mail;\n");
}

#[test]
fn rename_with_type_change_is_drop_and_add() {
    let start = base();
    let mut new = start.d.clone();
    let fl = &mut table_mut(&mut new, start.customer).fields[2];
    fl.name = "e_mail".into();
    fl.data_type = "TEXT".into();
    let changes = diff(&start.d, &new);
    assert!(
        changes.contains(&Change::ColumnRemoved {
            table: pair(&start, start.customer),
            column: "email".into()
        }),
        "{changes:?}"
    );
    assert!(changes.contains(&Change::ColumnAdded {
        table: pair(&start, start.customer),
        column: "e_mail".into()
    }));
}

#[test]
fn column_type_widened() {
    let start = base();
    let mut new = start.d.clone();
    table_mut(&mut new, start.customer).fields[1].data_type = "VARCHAR(120)".into();
    check(
        "column_type_widened",
        &start.d,
        &new,
        &[Change::ColumnTypeChanged {
            table: pair(&start, start.customer),
            column: "name".into(),
            from: "VARCHAR(80)".into(),
            to: "VARCHAR(120)".into(),
        }],
    );
    let ddl = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::PostgreSql,
        &Options::default(),
    );
    assert_eq!(
        ddl.text,
        "ALTER TABLE Customer ALTER COLUMN name TYPE VARCHAR(120);\n"
    );
    assert!(ddl.problems.is_empty());
}

#[test]
fn column_type_narrowed() {
    let start = base();
    let mut new = start.d.clone();
    table_mut(&mut new, start.customer).fields[1].data_type = "VARCHAR(40)".into();
    check(
        "column_type_narrowed",
        &start.d,
        &new,
        &[Change::ColumnTypeChanged {
            table: pair(&start, start.customer),
            column: "name".into(),
            from: "VARCHAR(80)".into(),
            to: "VARCHAR(40)".into(),
        }],
    );
    for dialect in Dialect::ALL {
        let ddl = migration_script(
            &diff(&start.d, &new),
            &start.d,
            &new,
            dialect,
            &Options::default(),
        );
        let warned = ddl
            .problems
            .iter()
            .any(|p| p.severity == Severity::Warning && p.message.contains("may truncate"));
        assert_eq!(warned, dialect != Dialect::Sqlite, "{dialect:?}");
        if dialect == Dialect::Sqlite {
            assert_eq!(ddl.text, "");
        }
    }
    let ms = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::SqlServer,
        &Options::default(),
    )
    .text;
    assert_eq!(
        ms,
        "ALTER TABLE Customer ALTER COLUMN name NVARCHAR(40) NULL;\n"
    );
}

#[test]
fn sqlite_rebuilds_on_affinity_change() {
    let start = base();
    let mut new = start.d.clone();
    table_mut(&mut new, start.customer).fields[1].data_type = "INT".into();
    let ddl = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::Sqlite,
        &Options::default(),
    );
    assert!(
        ddl.text.contains(
            "CREATE TABLE new_Customer (
    code INTEGER PRIMARY KEY,
    name INTEGER,"
        ),
        "{}",
        ddl.text
    );
    assert!(ddl
        .problems
        .iter()
        .any(|p| p.severity == Severity::Warning && p.message.contains("may truncate")));
}

#[test]
fn key_column_type_changed_recreates_fks() {
    let start = base();
    let mut new = start.d.clone();
    table_mut(&mut new, start.customer).fields[0].data_type = "BIGINT".into();
    table_mut(&mut new, start.order).fields[1].data_type = "BIGINT".into();
    check(
        "key_type_changed",
        &start.d,
        &new,
        &[
            Change::ColumnTypeChanged {
                table: pair(&start, start.customer),
                column: "code".into(),
                from: "INT".into(),
                to: "BIGINT".into(),
            },
            Change::ColumnTypeChanged {
                table: pair(&start, start.order),
                column: "customer".into(),
                from: "INT".into(),
                to: "BIGINT".into(),
            },
        ],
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
        "ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;\n\
         ALTER TABLE Customer ALTER COLUMN code TYPE BIGINT;\n\
         ALTER TABLE Purchase ALTER COLUMN customer TYPE BIGINT;\n\
         ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;\n"
    );
}

#[test]
fn column_complement_changed() {
    let start = base();
    let mut new = start.d.clone();
    table_mut(&mut new, start.customer).fields[1].complement = "NOT NULL DEFAULT 'x'".into();
    check(
        "column_complement_changed",
        &start.d,
        &new,
        &[Change::ColumnComplementChanged {
            table: pair(&start, start.customer),
            column: "name".into(),
            from: "".into(),
            to: "NOT NULL DEFAULT 'x'".into(),
        }],
    );
    let pg = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::PostgreSql,
        &Options::default(),
    );
    assert_eq!(pg.text, "ALTER TABLE Customer ALTER COLUMN name SET NOT NULL;\nALTER TABLE Customer ALTER COLUMN name SET DEFAULT 'x';\n");
    assert!(pg.problems.iter().any(|p| p.message.contains("NOT NULL")));
}
