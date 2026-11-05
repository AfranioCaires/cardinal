use super::*;

#[test]
fn column_added() {
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.customer)
        .fields
        .push(fc("phone", "VARCHAR(20)", "DEFAULT ''"));
    check(
        "column_added",
        &b.d,
        &new,
        &[Change::ColumnAdded {
            table: pair(&b, b.customer),
            column: "phone".into(),
        }],
    );
    let ora = migration_script(
        &diff(&b.d, &new),
        &b.d,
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
    let b = base();
    let mut new = b.d.clone();
    let t = table_mut(&mut new, b.customer);
    t.fields.push(fc("tax_id", "CHAR(11)", "NOT NULL"));
    t.constraints.push(uq(&[3]));
    check(
        "column_added_unique",
        &b.d,
        &new,
        &[
            Change::ColumnAdded {
                table: pair(&b, b.customer),
                column: "tax_id".into(),
            },
            Change::ConstraintAdded {
                table: pair(&b, b.customer),
                kind: ConstraintKind::Unique,
                index: 2,
            },
        ],
    );
    let ddl = migration_script(
        &diff(&b.d, &new),
        &b.d,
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
    let b = base();
    let mut new = b.d.clone();
    let t = table_mut(&mut new, b.customer);
    t.fields.remove(1);
    t.constraints[1].fields = vec![1];
    check(
        "column_removed",
        &b.d,
        &new,
        &[Change::ColumnRemoved {
            table: pair(&b, b.customer),
            column: "name".into(),
        }],
    );
    let ddl = migration_script(
        &diff(&b.d, &new),
        &b.d,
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
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.customer).fields[2].name = "e_mail".into();
    check(
        "column_renamed",
        &b.d,
        &new,
        &[Change::ColumnRenamed {
            table: pair(&b, b.customer),
            from: "email".into(),
            to: "e_mail".into(),
        }],
    );
    let pg = migration_script(
        &diff(&b.d, &new),
        &b.d,
        &new,
        Dialect::PostgreSql,
        &Options::default(),
    )
    .text;
    assert_eq!(pg, "ALTER TABLE Customer RENAME COLUMN email TO e_mail;\n");
}

#[test]
fn rename_with_type_change_is_drop_and_add() {
    let b = base();
    let mut new = b.d.clone();
    let fl = &mut table_mut(&mut new, b.customer).fields[2];
    fl.name = "e_mail".into();
    fl.data_type = "TEXT".into();
    let changes = diff(&b.d, &new);
    assert!(
        changes.contains(&Change::ColumnRemoved {
            table: pair(&b, b.customer),
            column: "email".into()
        }),
        "{changes:?}"
    );
    assert!(changes.contains(&Change::ColumnAdded {
        table: pair(&b, b.customer),
        column: "e_mail".into()
    }));
}

#[test]
fn column_type_widened() {
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.customer).fields[1].data_type = "VARCHAR(120)".into();
    check(
        "column_type_widened",
        &b.d,
        &new,
        &[Change::ColumnTypeChanged {
            table: pair(&b, b.customer),
            column: "name".into(),
            from: "VARCHAR(80)".into(),
            to: "VARCHAR(120)".into(),
        }],
    );
    let ddl = migration_script(
        &diff(&b.d, &new),
        &b.d,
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
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.customer).fields[1].data_type = "VARCHAR(40)".into();
    check(
        "column_type_narrowed",
        &b.d,
        &new,
        &[Change::ColumnTypeChanged {
            table: pair(&b, b.customer),
            column: "name".into(),
            from: "VARCHAR(80)".into(),
            to: "VARCHAR(40)".into(),
        }],
    );
    for dialect in Dialect::ALL {
        let ddl = migration_script(&diff(&b.d, &new), &b.d, &new, dialect, &Options::default());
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
        &diff(&b.d, &new),
        &b.d,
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
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.customer).fields[1].data_type = "INT".into();
    let ddl = migration_script(
        &diff(&b.d, &new),
        &b.d,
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
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.customer).fields[0].data_type = "BIGINT".into();
    table_mut(&mut new, b.order).fields[1].data_type = "BIGINT".into();
    check(
        "key_type_changed",
        &b.d,
        &new,
        &[
            Change::ColumnTypeChanged {
                table: pair(&b, b.customer),
                column: "code".into(),
                from: "INT".into(),
                to: "BIGINT".into(),
            },
            Change::ColumnTypeChanged {
                table: pair(&b, b.order),
                column: "customer".into(),
                from: "INT".into(),
                to: "BIGINT".into(),
            },
        ],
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
        "ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;\n\
         ALTER TABLE Customer ALTER COLUMN code TYPE BIGINT;\n\
         ALTER TABLE Purchase ALTER COLUMN customer TYPE BIGINT;\n\
         ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;\n"
    );
}

#[test]
fn column_complement_changed() {
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.customer).fields[1].complement = "NOT NULL DEFAULT 'x'".into();
    check(
        "column_complement_changed",
        &b.d,
        &new,
        &[Change::ColumnComplementChanged {
            table: pair(&b, b.customer),
            column: "name".into(),
            from: "".into(),
            to: "NOT NULL DEFAULT 'x'".into(),
        }],
    );
    let pg = migration_script(
        &diff(&b.d, &new),
        &b.d,
        &new,
        Dialect::PostgreSql,
        &Options::default(),
    );
    assert_eq!(pg.text, "ALTER TABLE Customer ALTER COLUMN name SET NOT NULL;\nALTER TABLE Customer ALTER COLUMN name SET DEFAULT 'x';\n");
    assert!(pg.problems.iter().any(|p| p.message.contains("NOT NULL")));
}
