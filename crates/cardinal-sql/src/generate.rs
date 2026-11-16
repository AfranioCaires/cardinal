//! Full-schema DDL generation behind [`generate`].
//!
//! The entry point builds a [`Ctx`] and orders tables so that referenced tables come
//! first ([`table_order`]). Each table is rendered by `Ctx::table_ddl`. Foreign keys
//! are collected and written after every `CREATE TABLE`, except in SQLite, where
//! they stay inline because SQLite cannot add them later. [`Dialect::Generic`] keeps
//! the diagram's table order and its own spacing conventions.

use cardinal_core::model::*;
use cardinal_i18n::tr;

use crate::render::{problem, table_order, Ctx};
use crate::{Ddl, Dialect, Options, Severity};

/// Renders the logical tables of `diagram` as a DDL script for `dialect`.
///
/// The script starts with a header comment and, when `opts.include_drop` is set,
/// the drops, then lists each table with its `before` comments, `CREATE TABLE`,
/// extras (such as `COMMENT ON`) and finally all foreign keys. Never fails: anything
/// questionable is reported in [`Ddl::problems`] and the script is still produced.
pub fn generate(diagram: &Diagram, dialect: Dialect, opts: &Options) -> Ddl {
    let ctx = Ctx::new(diagram, dialect, opts);
    let sep = ctx.sep.clone();
    let mut problems = Vec::new();
    let generic = dialect == Dialect::Generic;
    let (dep_order, cyclic) = table_order(diagram);
    let order: Vec<&Element> = if generic {
        diagram
            .elements
            .iter()
            .filter(|e| e.table().is_some())
            .collect()
    } else {
        dep_order.clone()
    };

    let mut out = if generic {
        format!("/* {}: */\n", diagram.name)
    } else {
        format!("/* {} ({}): */\n", diagram.name, dialect.label())
    };
    if opts.include_drop && !order.is_empty() {
        out.push_str(&drops(&ctx, &dep_order, cyclic, &mut problems));
    }
    let mut fks = String::new();
    // MySQL builds its own index for a foreign key unless one exists already, so ours go in first.
    let mut indexes = String::new();
    for element in &order {
        let Some(table) = element.table() else {
            continue;
        };
        let td = ctx.table_ddl(element, table, &mut problems);
        out.push('\n');
        for statement in &td.before {
            out.push_str(statement);
            out.push('\n');
        }
        out.push_str(&td.create);
        out.push_str(&sep);
        out.push('\n');
        for statement in &td.after {
            if generic {
                out.push_str(" \n");
            }
            out.push_str(statement);
            out.push_str(&sep);
            out.push('\n');
        }
        for index in &td.indexes {
            indexes.push('\n');
            indexes.push_str(index);
            indexes.push_str(&sep);
            indexes.push('\n');
        }
        for fk in &td.fks {
            fks.push_str(if generic { " \n" } else { "\n" });
            fks.push_str(&fk.alter(&ctx.table(&element.text), "\n    "));
            fks.push_str(&sep);
            fks.push('\n');
        }
    }
    out.push_str(&indexes);
    out.push_str(&fks);
    Ddl {
        text: out,
        problems,
    }
}

/// Builds the `DROP TABLE` block, wrapped in the dialect's foreign-key switch.
///
/// `order` is dependency order, so tables are dropped in reverse. On a `cyclic`
/// schema, SQL Server drops the foreign keys first, MySQL and SQLite switch
/// enforcement off, and the generic dialect warns because it cannot do either.
fn drops(
    ctx: &Ctx,
    order: &[&Element],
    cyclic: bool,
    problems: &mut Vec<crate::Problem>,
) -> String {
    let sep = &ctx.sep;
    let mut script = String::from("\n");
    let mut line = |x: String| {
        script.push_str(&x);
        script.push_str(sep);
        script.push('\n');
    };
    match ctx.dialect {
        Dialect::MySql => line("SET FOREIGN_KEY_CHECKS = 0".into()),
        Dialect::Sqlite => line("PRAGMA foreign_keys = OFF".into()),
        Dialect::SqlServer if cyclic => {
            for element in order {
                let Some(table) = element.table() else {
                    continue;
                };
                for (ci, constraint) in table
                    .constraints
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.kind == ConstraintKind::ForeignKey)
                {
                    let name = ctx.fk_name(&element.text, ci, constraint);
                    let raw = name
                        .trim_start_matches('[')
                        .trim_end_matches(']')
                        .replace("]]", "]")
                        .replace('\'', "''");
                    line(format!("IF OBJECT_ID(N'{raw}', N'F') IS NOT NULL ALTER TABLE {} DROP CONSTRAINT {name}", ctx.table(&element.text)));
                }
            }
        }
        Dialect::Generic if cyclic => {
            if let Some(element) = order.first() {
                problem(
                    problems,
                    element.id,
                    Severity::Warning,
                    tr!("sql.fk_cycle").into(),
                );
            }
        }
        _ => {}
    }
    for element in order.iter().rev() {
        let text = ctx.table(&element.text);
        line(match ctx.dialect {
            Dialect::Generic => format!("DROP TABLE {text}"),
            Dialect::PostgreSql => format!("DROP TABLE IF EXISTS {text} CASCADE"),
            Dialect::Oracle => format!("DROP TABLE {text} CASCADE CONSTRAINTS"),
            _ => format!("DROP TABLE IF EXISTS {text}"),
        });
    }
    match ctx.dialect {
        Dialect::MySql => line("SET FOREIGN_KEY_CHECKS = 1".into()),
        Dialect::Sqlite => line("PRAGMA foreign_keys = ON".into()),
        _ => {}
    }
    script
}
