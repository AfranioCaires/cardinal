//! `CREATE TABLE` rendering, one table at a time.
//!
//! [`Ctx::table_ddl`] dispatches on the dialect. [`Generic`](crate::Dialect::Generic)
//! has its own renderer that prints names and types as typed and always emits foreign
//! keys as separate statements. Every other dialect goes through `table_ddl_as`,
//! which decides which keys are written inline on the column and which as table
//! constraints, and attaches documentation comments in the dialect's own syntax.
//! `table_ddl_as` takes the table reference as a parameter so the SQLite migration
//! can create the temporary `new_<table>` copy with the same code.

use cardinal_core::model::*;
use cardinal_i18n::tr;

use super::{one_line, problem_fix, Ctx, Inline, TableDdl};
use crate::{Dialect, Fix, Problem, Severity};

/// Warns that the table of element `element` has no primary key.
fn warn_no_pk(element: &Element, problems: &mut Vec<Problem>) {
    problem_fix(
        problems,
        element.id,
        Severity::Warning,
        tr!("sql.problem.table_no_pk", table = element.text),
        Fix::AddPrimaryKey,
    );
}

impl Ctx<'_> {
    /// Renders `table`, the table of element `element`, as a [`TableDdl`] for the context's dialect.
    ///
    /// Problems found (no fields, no primary key, bad foreign keys, column notes) are
    /// appended to `problems`; the statements are produced regardless.
    pub fn table_ddl(
        &self,
        element: &Element,
        table: &Table,
        problems: &mut Vec<Problem>,
    ) -> TableDdl {
        let mut out = if self.generic() {
            self.generic_table_ddl(element, table, problems)
        } else {
            self.table_ddl_as(element, table, &self.table(&element.text), problems)
        };
        out.indexes = self.fk_indexes(element, table);
        out
    }

    /// One `CREATE INDEX` per foreign key of `table` that no primary or unique key starts with, when the diagram's
    /// [`cardinal_core::extra::INDEX_FOREIGN_KEYS`] is on.
    pub fn fk_indexes(&self, element: &Element, table: &Table) -> Vec<String> {
        let on = cardinal_core::extra::indexes_foreign_keys(&self.diagram.extra);
        if !on {
            return Vec::new();
        }
        table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey && !table.key_leads_with(&c.fields))
            .map(|c| {
                let cols: Vec<&str> = c
                    .fields
                    .iter()
                    .filter_map(|&i| table.fields.get(i))
                    .map(|f| f.name.as_str())
                    .collect();
                format!(
                    "CREATE INDEX {} ON {} {}",
                    self.cname(&format!("IX_{}_{}", element.text, cols.join("_"))),
                    self.table(&element.text),
                    self.cols(table, &c.fields)
                )
            })
            .collect()
    }

    /// Generic renderer: names and types verbatim, single-column unnamed keys inline, foreign keys always out of line.
    fn generic_table_ddl(
        &self,
        element: &Element,
        table: &Table,
        problems: &mut Vec<Problem>,
    ) -> TableDdl {
        let pre = &self.pre;
        let tname = self.table(&element.text);
        let mut out = TableDdl::default();
        let columns = self.visible_columns(element, table, problems);
        let pk = table.primary_key_constraint();
        let inline_pk = pk
            .filter(|c| c.name.is_empty() && c.fields.len() == 1)
            .map(|c| c.fields[0]);
        let inline_uniques: Vec<usize> = table
            .constraints
            .iter()
            .filter(|c| {
                c.kind == ConstraintKind::Unique && c.name.is_empty() && c.fields.len() == 1
            })
            .map(|c| c.fields[0])
            .collect();
        if self.opts.include_comments {
            self.comment_lines(element, table, &mut out.before);
        }
        let mut lines: Vec<String> = Vec::new();
        for (i, field) in &columns {
            let pkc = Inline::unnamed_if(inline_pk == Some(*i));
            let uqc = Inline::unnamed_if(inline_uniques.contains(i));
            lines.push(format!(
                "    {}",
                self.column_def(element, field, pkc, uqc, problems)
            ));
        }
        if pk.is_none() {
            warn_no_pk(element, problems);
        }
        if let Some(primary) = pk.filter(|c| c.name.is_empty() && c.fields.len() > 1) {
            lines.push(self.key_line(table, None, "PRIMARY KEY", primary));
        }
        for unique in table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::Unique && c.name.is_empty() && c.fields.len() > 1)
        {
            lines.push(self.key_line(table, None, "UNIQUE", unique));
        }
        out.create = format!("CREATE TABLE {tname} (\n{}\n)", lines.join(",\n"));
        for constraint in table
            .constraints
            .iter()
            .filter(|c| c.kind != ConstraintKind::ForeignKey && !c.name.is_empty())
        {
            let what = if constraint.kind == ConstraintKind::PrimaryKey {
                "PRIMARY KEY"
            } else {
                "UNIQUE"
            };
            out.after.push(format!(
                "ALTER TABLE {tname} ADD CONSTRAINT {pre}{} {what} {}",
                constraint.name,
                self.cols(table, &constraint.fields)
            ));
        }
        for (ci, constraint) in table
            .constraints
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == ConstraintKind::ForeignKey)
        {
            out.fks
                .extend(self.fk_parts(element, table, ci, constraint, problems));
        }
        out
    }

    /// Non-separator fields of `table` with their indices; reports an error when there are none.
    fn visible_columns<'t>(
        &self,
        element: &Element,
        table: &'t Table,
        problems: &mut Vec<Problem>,
    ) -> Vec<(usize, &'t Field)> {
        let columns: Vec<(usize, &Field)> = table.columns().collect();
        if columns.is_empty() {
            problem_fix(
                problems,
                element.id,
                Severity::Error,
                tr!("sql.problem.table_no_fields", table = element.text),
                Fix::AddField,
            );
        }
        columns
    }

    /// Table-level `PRIMARY KEY (...)` or `UNIQUE (...)` line, prefixed by `CONSTRAINT name` when named.
    fn key_line(
        &self,
        table: &Table,
        name: Option<&str>,
        kw: &str,
        constraint: &Constraint,
    ) -> String {
        let cols = self.cols(table, &constraint.fields);
        match name {
            Some(name) => format!("    CONSTRAINT {name} {kw} {cols}"),
            None => format!("    {kw} {cols}"),
        }
    }

    /// Appends `-- table: text` and `-- table.field: text` lines for every non-empty dictionary entry.
    fn comment_lines(&self, element: &Element, table: &Table, before: &mut Vec<String>) {
        if !element.dictionary.trim().is_empty() {
            before.push(format!(
                "-- {}: {}",
                element.text,
                one_line(&element.dictionary)
            ));
        }
        for field in table
            .fields
            .iter()
            .filter(|f| !f.separator && !f.dictionary.trim().is_empty())
        {
            before.push(format!(
                "-- {}.{}: {}",
                element.text,
                field.name,
                one_line(&field.dictionary)
            ));
        }
    }

    /// Renders `table` for a dialect-specific target, creating it as `tref` instead of its own name.
    ///
    /// A single-column primary key is written inline when it is unnamed, or when the
    /// dialect is SQLite and the column auto-increments (SQLite only accepts `AUTOINCREMENT`
    /// inline on the key column). Unique constraints follow the same rule. Foreign keys
    /// go inline in SQLite, which cannot add them later, and into [`TableDdl::fks`] elsewhere.
    pub fn table_ddl_as(
        &self,
        element: &Element,
        table: &Table,
        tref: &str,
        problems: &mut Vec<Problem>,
    ) -> TableDdl {
        let dialect = self.dialect;
        let mut out = TableDdl::default();
        let columns = self.visible_columns(element, table, problems);
        let pk = table.primary_key_constraint();
        if pk.is_none() {
            warn_no_pk(element, problems);
        }
        let pk_name = pk.and_then(|c| self.key_name(&element.text, table, c));
        let sqlite_auto_pk = dialect == Dialect::Sqlite
            && pk.is_some_and(|c| {
                c.fields.len() == 1
                    && table
                        .fields
                        .get(c.fields[0])
                        .is_some_and(|f| crate::types::SqlType::of(f).is_auto())
            });
        let inline_pk = pk
            .filter(|c| c.fields.len() == 1 && (c.name.is_empty() || sqlite_auto_pk))
            .map(|c| c.fields[0]);
        let uniques: Vec<&Constraint> = table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::Unique && !c.fields.is_empty())
            .collect();
        let inline_uq = |c: &&Constraint| c.fields.len() == 1 && c.name.is_empty();
        if self.opts.include_comments && matches!(dialect, Dialect::Sqlite) {
            self.comment_lines(element, table, &mut out.before);
        }
        let mut lines: Vec<String> = Vec::new();
        for (i, field) in &columns {
            let pkc = Inline::named_if(inline_pk == Some(*i), pk_name.as_deref());
            let uq = uniques.iter().find(|c| inline_uq(c) && c.fields[0] == *i);
            let uq_name = uq.and_then(|c| self.key_name(&element.text, table, c));
            let uqc = Inline::named_if(uq.is_some(), uq_name.as_deref());
            lines.push(format!(
                "    {}",
                self.column_def(element, field, pkc, uqc, problems)
            ));
        }
        if let Some(primary) = pk.filter(|_| inline_pk.is_none()) {
            lines.push(self.key_line(table, pk_name.as_deref(), "PRIMARY KEY", primary));
        }
        for unique in uniques.iter().filter(|c| !inline_uq(c)) {
            let name = self.key_name(&element.text, table, unique);
            lines.push(self.key_line(table, name.as_deref(), "UNIQUE", unique));
        }
        for (ci, constraint) in table
            .constraints
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == ConstraintKind::ForeignKey)
        {
            let Some(parts) = self.fk_parts(element, table, ci, constraint, problems) else {
                continue;
            };
            if dialect == Dialect::Sqlite {
                lines.push(format!("    CONSTRAINT {} {}", parts.name, parts.body(" ")));
            } else {
                out.fks.push(parts);
            }
        }
        let mut create = format!("CREATE TABLE {tref} (\n{}\n)", lines.join(",\n"));
        if self.opts.include_comments {
            self.comments_after(element, table, tref, &mut create, &mut out.after);
        }
        out.create = create;
        out
    }

    /// Adds dictionary text in the dialect's native form.
    ///
    /// PostgreSQL and Oracle use `COMMENT ON`, MySQL appends `COMMENT =` to `create` for
    /// the table (column comments are written with the column), and SQL Server uses
    /// `sp_addextendedproperty`. SQLite has no such syntax and gets comments as `--`
    /// lines elsewhere.
    fn comments_after(
        &self,
        element: &Element,
        table: &Table,
        tref: &str,
        create: &mut String,
        after: &mut Vec<String>,
    ) {
        let fields = || {
            table
                .fields
                .iter()
                .filter(|f| !f.separator && !f.dictionary.trim().is_empty())
        };
        let tdict = element.dictionary.trim();
        match self.dialect {
            Dialect::PostgreSql | Dialect::Oracle => {
                if !tdict.is_empty() {
                    after.push(format!(
                        "COMMENT ON TABLE {tref} IS {}",
                        self.literal(tdict)
                    ));
                }
                for field in fields() {
                    after.push(format!(
                        "COMMENT ON COLUMN {tref}.{} IS {}",
                        self.col(&field.name),
                        self.literal(&field.dictionary)
                    ));
                }
            }
            Dialect::MySql => {
                if !tdict.is_empty() {
                    create.push_str(&format!(" COMMENT = {}", self.literal(tdict)));
                }
            }
            Dialect::SqlServer => {
                let schema = self.schema().unwrap_or("dbo").replace('\'', "''");
                let raw_name = self.raw_table(&element.text).replace('\'', "''");
                let base = |value: &str| {
                    format!(
                        "EXEC sp_addextendedproperty @name = N'MS_Description', @value = {}, @level0type = N'SCHEMA', @level0name = N'{schema}', @level1type = N'TABLE', @level1name = N'{raw_name}'",
                        self.literal(value)
                    )
                };
                if !tdict.is_empty() {
                    after.push(base(tdict));
                }
                for field in fields() {
                    after.push(format!(
                        "{}, @level2type = N'COLUMN', @level2name = N'{}'",
                        base(&field.dictionary),
                        field.name.replace('\'', "''")
                    ));
                }
            }
            Dialect::Sqlite | Dialect::Generic => {}
        }
    }
}
