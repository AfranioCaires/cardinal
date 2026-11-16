//! Builders for single `ALTER TABLE` statements shared by the migration paths.

use cardinal_core::model::*;
use cardinal_i18n::tr;

use crate::render::{problem, Ctx, Inline, TableDdl};
use crate::{Dialect, Problem, Severity};

/// Renders the `CREATE TABLE` for a table added by the migration.
///
/// Returns the first statement, with the leading `--` comment lines of the table on their own
/// lines above it, and the full [`TableDdl`] for the statements that follow it.
pub(super) fn create_added_table(
    cn: &Ctx,
    element: &Element,
    table: &Table,
    problems: &mut Vec<Problem>,
) -> (String, TableDdl) {
    let td = cn.table_ddl(element, table, problems);
    let mut create = String::new();
    for statement in &td.before {
        create.push_str(statement);
        create.push('\n');
    }
    create.push_str(&td.create);
    (create, td)
}

/// Finds the column called `name`, skipping separators, and returns it with its index in `table.fields`.
pub(super) fn field_named<'t>(table: &'t Table, name: &str) -> Option<(usize, &'t Field)> {
    table
        .fields
        .iter()
        .enumerate()
        .find(|(_, f)| !f.separator && f.name == name)
}

/// Escapes a value for use inside the single-quoted string arguments of SQL Server's `sp_rename`.
pub(super) fn sp_name(text: &str) -> String {
    text.replace('\'', "''")
}

/// Name PostgreSQL gives a key that the user left unnamed: `<table>_pkey` or `<table>_<columns>_key`.
///
/// Needed to drop such keys by name. PostgreSQL folds unquoted names to lower case, so the name
/// is quoted only when it contains upper case or otherwise needs quoting.
pub(super) fn pg_default_key_name(
    ctx: &Ctx,
    tname: &str,
    table: &Table,
    constraint: &Constraint,
) -> String {
    let fold = |s: &str| {
        if ctx.dialect.needs_quote(s) {
            s.to_string()
        } else {
            s.to_lowercase()
        }
    };
    let cols: Vec<String> = constraint
        .fields
        .iter()
        .filter_map(|&i| table.fields.get(i))
        .map(|f| fold(&f.name))
        .collect();
    let cols: Vec<&str> = cols.iter().map(String::as_str).collect();
    let text = crate::postgres_key_name(&fold(&ctx.raw_table(tname)), constraint.kind, &cols);
    if text != text.to_lowercase() || ctx.dialect.needs_quote(&text) {
        ctx.dialect.quote(&text)
    } else {
        text
    }
}

/// Statement that drops primary or unique constraint `constraint`.
///
/// MySQL has dedicated `DROP PRIMARY KEY` and `DROP INDEX` (an unnamed unique key is named after its first
/// column). Other dialects use `DROP CONSTRAINT` with the explicit name; for an unnamed key it is
/// PostgreSQL's default name, or else a guess from [`Ctx::generated_key_name`] reported as an info problem.
pub(super) fn drop_key(
    ctx: &Ctx,
    element: &Element,
    table: &Table,
    constraint: &Constraint,
    problems: &mut Vec<Problem>,
) -> String {
    let tref = ctx.table(&element.text);
    match ctx.dialect {
        Dialect::MySql => match constraint.kind {
            ConstraintKind::PrimaryKey => format!("ALTER TABLE {tref} DROP PRIMARY KEY"),
            _ => {
                let name = if constraint.name.is_empty() {
                    ctx.col(
                        constraint
                            .fields
                            .first()
                            .and_then(|&i| table.fields.get(i))
                            .map(|f| f.name.as_str())
                            .unwrap_or(""),
                    )
                } else {
                    ctx.cname(&constraint.name)
                };
                format!("ALTER TABLE {tref} DROP INDEX {name}")
            }
        },
        _ => {
            let name = match ctx.key_name(&element.text, table, constraint) {
                Some(name) => name,
                None if ctx.dialect == Dialect::PostgreSql => {
                    pg_default_key_name(ctx, &element.text, table, constraint)
                }
                None => {
                    let text = ctx.cname(&ctx.generated_key_name(&element.text, table, constraint));
                    problem(
                        problems,
                        element.id,
                        Severity::Info,
                        tr!(
                            "sql.problem.unnamed_constraint",
                            table = element.text,
                            name = text
                        ),
                    );
                    text
                }
            };
            format!("ALTER TABLE {tref} DROP CONSTRAINT {name}")
        }
    }
}

/// Statement that adds primary or unique constraint `constraint`, named when [`Ctx::key_name`] yields a name.
pub(super) fn add_key(
    ctx: &Ctx,
    element: &Element,
    table: &Table,
    constraint: &Constraint,
) -> String {
    let what = if constraint.kind == ConstraintKind::PrimaryKey {
        "PRIMARY KEY"
    } else {
        "UNIQUE"
    };
    let tref = ctx.table(&element.text);
    match ctx.key_name(&element.text, table, constraint) {
        Some(name) => format!(
            "ALTER TABLE {tref} ADD CONSTRAINT {name} {what} {}",
            ctx.cols(table, &constraint.fields)
        ),
        None => format!(
            "ALTER TABLE {tref} ADD {what} {}",
            ctx.cols(table, &constraint.fields)
        ),
    }
}

/// Statement that drops foreign key number `ci` of the table.
pub(super) fn drop_fk(ctx: &Ctx, element: &Element, ci: usize, constraint: &Constraint) -> String {
    let text = ctx.fk_name(&element.text, ci, constraint);
    let tref = ctx.table(&element.text);
    if ctx.dialect == Dialect::MySql {
        format!("ALTER TABLE {tref} DROP FOREIGN KEY {text}")
    } else {
        format!("ALTER TABLE {tref} DROP CONSTRAINT {text}")
    }
}

/// Statement that adds foreign key `constraint`, or `None` when it cannot be rendered (the problem goes to `problems`).
pub(super) fn add_fk(
    ctx: &Ctx,
    element: &Element,
    table: &Table,
    ci: usize,
    constraint: &Constraint,
    problems: &mut Vec<Problem>,
) -> Option<String> {
    ctx.fk_parts(element, table, ci, constraint, problems)
        .filter(|p| !p.dangling)
        .map(|p| p.alter(&ctx.table(&element.text), " "))
}

/// Statement that renames table `from` (as named in the old diagram, via `co`) to `to` (new diagram, via `cn`).
///
/// SQL Server uses `sp_rename`, which takes the new name unqualified and unquoted.
pub(super) fn rename_table(co: &Ctx, cn: &Ctx, from: &str, to: &str) -> String {
    match cn.dialect {
        Dialect::SqlServer => format!(
            "EXEC sp_rename N'{}', N'{}'",
            sp_name(&co.table(from)),
            sp_name(&cn.raw_table(to))
        ),
        Dialect::MySql => format!("ALTER TABLE {} RENAME TO {}", co.table(from), cn.table(to)),
        _ => format!(
            "ALTER TABLE {} RENAME TO {}",
            co.table(from),
            cn.bare_table(to)
        ),
    }
}

/// Statement that renames a column. SQL Server uses `sp_rename` with the `COLUMN` object type.
pub(super) fn rename_column(cn: &Ctx, table: &str, from: &str, to: &str) -> String {
    let tref = cn.table(table);
    match cn.dialect {
        Dialect::SqlServer => format!(
            "EXEC sp_rename N'{}.{}', N'{}', N'COLUMN'",
            sp_name(&tref),
            sp_name(&cn.col(from)),
            sp_name(to)
        ),
        _ => format!(
            "ALTER TABLE {tref} RENAME COLUMN {} TO {}",
            cn.col(from),
            cn.col(to)
        ),
    }
}

/// Statement that adds column `field`, using the dialect's `ADD` syntax.
///
/// Warns when the column is `NOT NULL` without a default, which fails on tables that have rows.
pub(super) fn add_column(
    cn: &Ctx,
    element: &Element,
    field: &Field,
    problems: &mut Vec<Problem>,
) -> String {
    let def = cn.column_def(element, field, Inline::No, Inline::No, problems);
    let complement = Complement::parse(&field.complement);
    if complement.not_null == Some(true) && complement.default.is_none() {
        problem(
            problems,
            element.id,
            Severity::Warning,
            tr!(
                "sql.problem.new_column_not_null",
                table = element.text,
                column = field.name
            ),
        );
    }
    let tref = cn.table(&element.text);
    match cn.dialect {
        Dialect::SqlServer => format!("ALTER TABLE {tref} ADD {def}"),
        Dialect::Oracle => format!("ALTER TABLE {tref} ADD ({def})"),
        _ => format!("ALTER TABLE {tref} ADD COLUMN {def}"),
    }
}
