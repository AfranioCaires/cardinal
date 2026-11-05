//! Builders for single `ALTER TABLE` statements shared by the migration paths.

use cardinal_core::model::*;
use cardinal_i18n::tr;

use crate::render::{problem, Ctx, TableDdl};
use crate::types::Complement;
use crate::{Dialect, Problem, Severity};

/// Renders the `CREATE TABLE` for a table added by the migration.
///
/// Returns the first statement, with the leading `--` comment lines of the table on their own
/// lines above it, and the full [`TableDdl`] for the statements that follow it.
pub(super) fn create_added_table(
    cn: &Ctx,
    e: &Element,
    t: &Table,
    problems: &mut Vec<Problem>,
) -> (String, TableDdl) {
    let td = cn.table_ddl(e, t, problems);
    let mut create = String::new();
    for b in &td.before {
        create.push_str(b);
        create.push('\n');
    }
    create.push_str(&td.create);
    (create, td)
}

/// Finds the column called `name`, skipping separators, and returns it with its index in `t.fields`.
pub(super) fn field_named<'t>(t: &'t Table, name: &str) -> Option<(usize, &'t Field)> {
    t.fields
        .iter()
        .enumerate()
        .find(|(_, f)| !f.separator && f.name == name)
}

/// Escapes a value for use inside the single-quoted string arguments of SQL Server's `sp_rename`.
pub(super) fn sp_name(s: &str) -> String {
    s.replace('\'', "''")
}

/// Name PostgreSQL gives a key that the user left unnamed: `<table>_pkey` or `<table>_<columns>_key`.
///
/// Needed to drop such keys by name. PostgreSQL folds unquoted names to lower case, so the name
/// is quoted only when it contains upper case or otherwise needs quoting.
pub(super) fn pg_default_key_name(ctx: &Ctx, tname: &str, t: &Table, c: &Constraint) -> String {
    let fold = |s: &str| {
        if ctx.d.needs_quote(s) {
            s.to_string()
        } else {
            s.to_lowercase()
        }
    };
    let mut parts = vec![fold(&ctx.raw_table(tname))];
    if c.kind == ConstraintKind::PrimaryKey {
        parts.push("pkey".into());
    } else {
        parts.extend(
            c.fields
                .iter()
                .filter_map(|&i| t.fields.get(i))
                .map(|f| fold(&f.name)),
        );
        parts.push("key".into());
    }
    let n = parts.join("_");
    if n != n.to_lowercase() || ctx.d.needs_quote(&n) {
        ctx.d.quote(&n)
    } else {
        n
    }
}

/// Statement that drops primary or unique constraint `c`.
///
/// MySQL has dedicated `DROP PRIMARY KEY` and `DROP INDEX` (an unnamed unique key is named after its first
/// column). Other dialects use `DROP CONSTRAINT` with the explicit name; for an unnamed key it is
/// PostgreSQL's default name, or else a guess from [`Ctx::generated_key_name`] reported as an info problem.
pub(super) fn drop_key(
    ctx: &Ctx,
    e: &Element,
    t: &Table,
    c: &Constraint,
    problems: &mut Vec<Problem>,
) -> String {
    let tref = ctx.table(&e.text);
    match ctx.d {
        Dialect::MySql => match c.kind {
            ConstraintKind::PrimaryKey => format!("ALTER TABLE {tref} DROP PRIMARY KEY"),
            _ => {
                let n = if c.name.is_empty() {
                    ctx.col(
                        c.fields
                            .first()
                            .and_then(|&i| t.fields.get(i))
                            .map(|f| f.name.as_str())
                            .unwrap_or(""),
                    )
                } else {
                    ctx.cname(&c.name)
                };
                format!("ALTER TABLE {tref} DROP INDEX {n}")
            }
        },
        _ => {
            let n = match ctx.key_name(&e.text, t, c) {
                Some(n) => n,
                None if ctx.d == Dialect::PostgreSql => pg_default_key_name(ctx, &e.text, t, c),
                None => {
                    let n = ctx.cname(&ctx.generated_key_name(&e.text, t, c));
                    problem(
                        problems,
                        e.id,
                        Severity::Info,
                        tr!("sql.problem.unnamed_constraint", table = e.text, name = n),
                    );
                    n
                }
            };
            format!("ALTER TABLE {tref} DROP CONSTRAINT {n}")
        }
    }
}

/// Statement that adds primary or unique constraint `c`, named when [`Ctx::key_name`] yields a name.
pub(super) fn add_key(ctx: &Ctx, e: &Element, t: &Table, c: &Constraint) -> String {
    let what = if c.kind == ConstraintKind::PrimaryKey {
        "PRIMARY KEY"
    } else {
        "UNIQUE"
    };
    let tref = ctx.table(&e.text);
    match ctx.key_name(&e.text, t, c) {
        Some(n) => format!(
            "ALTER TABLE {tref} ADD CONSTRAINT {n} {what} {}",
            ctx.cols(t, &c.fields)
        ),
        None => format!("ALTER TABLE {tref} ADD {what} {}", ctx.cols(t, &c.fields)),
    }
}

/// Statement that drops foreign key number `ci` of the table.
pub(super) fn drop_fk(ctx: &Ctx, e: &Element, ci: usize, c: &Constraint) -> String {
    let n = ctx.fk_name(&e.text, ci, c);
    let tref = ctx.table(&e.text);
    if ctx.d == Dialect::MySql {
        format!("ALTER TABLE {tref} DROP FOREIGN KEY {n}")
    } else {
        format!("ALTER TABLE {tref} DROP CONSTRAINT {n}")
    }
}

/// Statement that adds foreign key `c`, or `None` when it cannot be rendered (the problem goes to `problems`).
pub(super) fn add_fk(
    ctx: &Ctx,
    e: &Element,
    t: &Table,
    ci: usize,
    c: &Constraint,
    problems: &mut Vec<Problem>,
) -> Option<String> {
    let p = ctx.fk_parts(e, t, ci, c, problems)?;
    Some(format!(
        "ALTER TABLE {} ADD CONSTRAINT {} {}",
        ctx.table(&e.text),
        p.name,
        p.body(" ")
    ))
}

/// Statement that renames table `from` (as named in the old diagram, via `co`) to `to` (new diagram, via `cn`).
///
/// SQL Server uses `sp_rename`, which takes the new name unqualified and unquoted.
pub(super) fn rename_table(co: &Ctx, cn: &Ctx, from: &str, to: &str) -> String {
    match cn.d {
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
    match cn.d {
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

/// Statement that adds column `f`, using the dialect's `ADD` syntax.
///
/// Warns when the column is `NOT NULL` without a default, which fails on tables that have rows.
pub(super) fn add_column(cn: &Ctx, e: &Element, f: &Field, problems: &mut Vec<Problem>) -> String {
    let def = cn.column_def(e, f, None, None, problems);
    let c = Complement::parse(&f.complement);
    if c.not_null == Some(true) && c.default.is_none() {
        problem(
            problems,
            e.id,
            Severity::Warning,
            tr!(
                "sql.problem.new_column_not_null",
                table = e.text,
                column = f.name
            ),
        );
    }
    let tref = cn.table(&e.text);
    match cn.d {
        Dialect::SqlServer => format!("ALTER TABLE {tref} ADD {def}"),
        Dialect::Oracle => format!("ALTER TABLE {tref} ADD ({def})"),
        _ => format!("ALTER TABLE {tref} ADD COLUMN {def}"),
    }
}
