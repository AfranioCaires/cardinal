// Integration tests may unwrap like unit tests; clippy only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../common/mod.rs"]
mod common;

mod columns;
mod keys;
mod scenarios;
mod tables;

use cardinal_core::{ConstraintKind, Diagram, ElementId};
use cardinal_sql::{diff, migration_script, Change, Dialect, Options, Severity, TablePair};
use common::*;

struct Base {
    d: Diagram,
    customer: ElementId,
    order: ElementId,
}

fn base() -> Base {
    let mut model = diagram();
    let customer = table(
        &mut model,
        "Customer",
        vec![
            f("code", "INT"),
            f("name", "VARCHAR(80)"),
            f("email", "VARCHAR(100)"),
        ],
        vec![pk(&[0]), uq(&[2])],
    );
    let order = table(
        &mut model,
        "Purchase",
        vec![f("number", "INT"), f("customer", "INT")],
        vec![pk(&[0])],
    );
    table_mut(&mut model, order).constraints.push(fk_actions(
        fk(&[1], customer, &[0]),
        "CASCADE",
        "",
    ));
    Base {
        d: model,
        customer,
        order,
    }
}

fn scripts(old: &Diagram, new: &Diagram) -> String {
    let changes = diff(old, new);
    let mut text = String::new();
    for dialect in Dialect::ALL {
        let ddl = migration_script(&changes, old, new, dialect, &Options::default());
        text.push_str(&format!("-- {}\n{}", dialect.name(), ddl.text));
        for problem in &ddl.problems {
            text.push_str(&format!(
                "-- [{}] {}\n",
                problem.severity.label(),
                problem.message
            ));
        }
    }
    text
}

fn pair(base: &Base, id: ElementId) -> TablePair {
    let _ = base;
    TablePair { old: id, new: id }
}

fn check(name: &str, old: &Diagram, new: &Diagram, expected: &[Change]) {
    assert_eq!(diff(old, new), expected, "{name}");
    snapshot(&format!("mig_{name}"), &scripts(old, new));
}
