use super::*;

#[test]
fn primary_key_added() {
    let b = base();
    let mut old = b.d.clone();
    table_mut(&mut old, b.customer).constraints.remove(0);
    check(
        "pk_added",
        &old,
        &b.d,
        &[Change::ConstraintAdded {
            table: pair(&b, b.customer),
            kind: ConstraintKind::PrimaryKey,
            index: 0,
        }],
    );
    let ora = migration_script(
        &diff(&old, &b.d),
        &old,
        &b.d,
        Dialect::Oracle,
        &Options::default(),
    )
    .text;
    assert_eq!(
        ora,
        "ALTER TABLE Customer ADD CONSTRAINT PK_Customer PRIMARY KEY (code);\n"
    );
}

#[test]
fn primary_key_removed() {
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.customer).constraints.remove(0);
    check(
        "pk_removed",
        &b.d,
        &new,
        &[Change::ConstraintRemoved {
            table: pair(&b, b.customer),
            kind: ConstraintKind::PrimaryKey,
            index: 0,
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
    assert_eq!(pg, "ALTER TABLE Customer DROP CONSTRAINT customer_pkey;\n");
    let my = migration_script(
        &diff(&b.d, &new),
        &b.d,
        &new,
        Dialect::MySql,
        &Options::default(),
    )
    .text;
    assert_eq!(my, "ALTER TABLE Customer DROP PRIMARY KEY;\n");
}

#[test]
fn unique_added() {
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.customer).constraints.push(uq(&[1]));
    check(
        "unique_added",
        &b.d,
        &new,
        &[Change::ConstraintAdded {
            table: pair(&b, b.customer),
            kind: ConstraintKind::Unique,
            index: 2,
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
    assert_eq!(
        ms,
        "ALTER TABLE Customer ADD CONSTRAINT UQ_Customer_name UNIQUE (name);\n"
    );
}

#[test]
fn unique_removed() {
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.customer).constraints.remove(1);
    check(
        "unique_removed",
        &b.d,
        &new,
        &[Change::ConstraintRemoved {
            table: pair(&b, b.customer),
            kind: ConstraintKind::Unique,
            index: 1,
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
    assert_eq!(
        pg,
        "ALTER TABLE Customer DROP CONSTRAINT customer_email_key;\n"
    );
    let my = migration_script(
        &diff(&b.d, &new),
        &b.d,
        &new,
        Dialect::MySql,
        &Options::default(),
    )
    .text;
    assert_eq!(my, "ALTER TABLE Customer DROP INDEX email;\n");
}

#[test]
fn foreign_key_added() {
    let b = base();
    let mut old = b.d.clone();
    table_mut(&mut old, b.order).constraints.remove(1);
    check(
        "fk_added",
        &old,
        &b.d,
        &[Change::ConstraintAdded {
            table: pair(&b, b.order),
            kind: ConstraintKind::ForeignKey,
            index: 1,
        }],
    );
    let my = migration_script(
        &diff(&old, &b.d),
        &old,
        &b.d,
        Dialect::MySql,
        &Options::default(),
    )
    .text;
    assert_eq!(my, "ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;\n");
}

#[test]
fn foreign_key_removed() {
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.order).constraints.remove(1);
    check(
        "fk_removed",
        &b.d,
        &new,
        &[Change::ConstraintRemoved {
            table: pair(&b, b.order),
            kind: ConstraintKind::ForeignKey,
            index: 1,
        }],
    );
    let my = migration_script(
        &diff(&b.d, &new),
        &b.d,
        &new,
        Dialect::MySql,
        &Options::default(),
    )
    .text;
    assert_eq!(my, "ALTER TABLE Purchase DROP FOREIGN KEY FK_Purchase_2;\n");
}

#[test]
fn foreign_key_action_changed_is_drop_and_add() {
    let b = base();
    let mut new = b.d.clone();
    table_mut(&mut new, b.order).constraints[1].on_delete = "SET NULL".into();
    let table_pair = pair(&b, b.order);
    check(
        "fk_changed",
        &b.d,
        &new,
        &[
            Change::ConstraintRemoved {
                table: table_pair,
                kind: ConstraintKind::ForeignKey,
                index: 1,
            },
            Change::ConstraintAdded {
                table: table_pair,
                kind: ConstraintKind::ForeignKey,
                index: 1,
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
        "ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;\nALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE SET NULL;\n"
    );
}
