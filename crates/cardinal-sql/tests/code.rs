// Integration tests may unwrap like unit tests; clippy only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::HashSet;

use cardinal_core::{Diagram, ElementId};
use cardinal_sql::{generate_code, CodeOptions, CodeTarget, Dialect};
use common::*;

/// A shop: a self reference, a junction with a composite key, a composite foreign key and a mutual reference.
fn shop() -> Diagram {
    let mut model = diagram();
    let customer = table(
        &mut model,
        "customer",
        vec![
            f("id", "SERIAL"),
            fc("name", "VARCHAR(80)", "NOT NULL"),
            fc("email", "VARCHAR(120)", "NOT NULL"),
            f("birth_date", "DATE"),
            fc(
                "created_at",
                "TIMESTAMP",
                "NOT NULL DEFAULT CURRENT_TIMESTAMP",
            ),
        ],
        vec![pk(&[0]), uq(&[2])],
    );
    let category = table(
        &mut model,
        "category",
        vec![
            f("id", "INTEGER"),
            fc("name", "VARCHAR(40)", "NOT NULL"),
            f("parent_id", "INTEGER"),
        ],
        vec![pk(&[0])],
    );
    add_fk(
        &mut model,
        category,
        fk_actions(fk(&[2], category, &[0]), "SET NULL", ""),
    );
    let product = table(
        &mut model,
        "product",
        vec![
            f("id", "BIGSERIAL"),
            fc("sku", "CHAR(8)", "NOT NULL"),
            fc("name", "VARCHAR(80)", "NOT NULL"),
            fc("price", "DECIMAL(10,2)", "NOT NULL"),
            fc("active", "BOOLEAN", "NOT NULL DEFAULT TRUE"),
            fc("category_id", "INTEGER", "NOT NULL"),
        ],
        vec![pk(&[0]), uq(&[1])],
    );
    add_fk(
        &mut model,
        product,
        fk_actions(fk(&[5], category, &[0]), "RESTRICT", ""),
    );
    let order = table(
        &mut model,
        "order",
        vec![
            f("id", "SERIAL"),
            fc("customer_id", "INTEGER", "NOT NULL"),
            f("status", "VARCHAR(20)"),
        ],
        vec![pk(&[0])],
    );
    add_fk(
        &mut model,
        order,
        fk_actions(fk(&[1], customer, &[0]), "CASCADE", ""),
    );
    let item = table(
        &mut model,
        "order_item",
        vec![
            f("order_id", "INTEGER"),
            f("product_id", "BIGINT"),
            fc("quantity", "INTEGER", "NOT NULL"),
        ],
        vec![pk(&[0, 1])],
    );
    add_fk(
        &mut model,
        item,
        fk_actions(fk(&[0], order, &[0]), "CASCADE", ""),
    );
    add_fk(&mut model, item, fk(&[1], product, &[0]));
    let shipment = table(
        &mut model,
        "shipment",
        vec![
            f("id", "SERIAL"),
            fc("order_id", "INTEGER", "NOT NULL"),
            fc("product_id", "BIGINT", "NOT NULL"),
            fc("carrier", "VARCHAR(30)", "NOT NULL"),
            fc("tracking_code", "VARCHAR(30)", "NOT NULL"),
        ],
        vec![pk(&[0]), uq(&[3, 4])],
    );
    add_fk(
        &mut model,
        shipment,
        fk_actions(fk(&[1, 2], item, &[0, 1]), "CASCADE", ""),
    );
    let department = table(
        &mut model,
        "department",
        vec![
            f("id", "SERIAL"),
            fc("name", "VARCHAR(40)", "NOT NULL"),
            f("manager_id", "INTEGER"),
        ],
        vec![pk(&[0])],
    );
    let employee = table(
        &mut model,
        "employee",
        vec![
            f("id", "SERIAL"),
            fc("name", "VARCHAR(80)", "NOT NULL"),
            fc("department_id", "INTEGER", "NOT NULL"),
        ],
        vec![pk(&[0])],
    );
    add_fk(&mut model, employee, fk(&[2], department, &[0]));
    add_fk(&mut model, department, fk(&[2], employee, &[0]));
    model
}

fn add_fk(model: &mut Diagram, id: ElementId, constraint: cardinal_core::Constraint) {
    for &i in &constraint.fields {
        table_mut(model, id).fields[i].foreign_key = true;
    }
    table_mut(model, id).constraints.push(constraint);
}

fn code(target: CodeTarget, dialect: Dialect) -> String {
    let options = CodeOptions {
        dialect,
        ..Default::default()
    };
    generate_code(&shop(), target, &options)
}

#[test]
fn django_models_match_the_snapshot() {
    let text = code(CodeTarget::Django, Dialect::PostgreSql);
    snapshot_file("code_django.py", &text);
}

#[test]
fn sqlalchemy_models_match_the_snapshot() {
    let text = code(CodeTarget::SqlAlchemy, Dialect::PostgreSql);
    snapshot_file("code_sqlalchemy.py", &text);
}

#[test]
fn drizzle_schema_follows_the_dialect() {
    for (dialect, name) in [
        (Dialect::PostgreSql, "code_drizzle_pg.ts"),
        (Dialect::MySql, "code_drizzle_mysql.ts"),
        (Dialect::Sqlite, "code_drizzle_sqlite.ts"),
    ] {
        snapshot_file(name, &code(CodeTarget::Drizzle, dialect));
    }
}

#[test]
fn entity_framework_context_matches_the_snapshot() {
    let text = code(CodeTarget::EfCore, Dialect::PostgreSql);
    snapshot_file("code_efcore.cs", &text);
}

#[test]
fn openapi_skeleton_matches_the_snapshot() {
    let text = code(CodeTarget::OpenApi, Dialect::PostgreSql);
    snapshot_file("code_openapi.yaml", &text);
}

#[test]
fn sample_data_matches_the_snapshot() {
    for (dialect, name) in [
        (Dialect::PostgreSql, "code_sample_pg.sql"),
        (Dialect::SqlServer, "code_sample_sqlserver.sql"),
    ] {
        snapshot_file(name, &code(CodeTarget::SampleData, dialect));
    }
}

#[test]
fn sample_data_repeats_for_the_same_seed_and_changes_with_another() {
    let with = |seed| {
        let options = CodeOptions {
            seed,
            ..Default::default()
        };
        generate_code(&shop(), CodeTarget::SampleData, &options)
    };
    assert_eq!(with(7), with(7));
    assert_ne!(with(7), with(8));
}

#[test]
fn sample_data_inserts_referenced_rows_first_and_fills_the_cycle_afterwards() {
    let text = code(CodeTarget::SampleData, Dialect::Generic);
    let first = |start: &str| text.find(start).expect(start);
    assert!(first("INSERT INTO customer ") < first("INSERT INTO order "));
    assert!(first("INSERT INTO order_item ") < first("INSERT INTO shipment "));
    assert!(first("INSERT INTO department ") < first("INSERT INTO employee "));
    assert!(first("INSERT INTO employee ") < first("UPDATE department SET manager_id"));
}

#[test]
fn sample_data_writes_the_asked_rows_and_never_repeats_a_junction_key() {
    let options = CodeOptions {
        rows: 25,
        ..Default::default()
    };
    let text = generate_code(&shop(), CodeTarget::SampleData, &options);
    let keys: Vec<(&str, &str)> = text
        .lines()
        .filter_map(|l| {
            l.strip_prefix("INSERT INTO order_item ")?
                .split_once("VALUES (")
        })
        .map(|(_, values)| {
            let mut parts = values.split(", ");
            (parts.next().unwrap(), parts.next().unwrap())
        })
        .collect();
    assert_eq!(keys.len(), 25);
    assert_eq!(keys.iter().collect::<HashSet<_>>().len(), 25);
}
