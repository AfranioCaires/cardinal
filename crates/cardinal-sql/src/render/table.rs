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

use super::{one_line, problem_fix, Ctx, FkParts, TableDdl};
use crate::{Dialect, Fix, Problem, Severity};

/// The first primary key constraint that has columns.
fn primary_key(t: &Table) -> Option<&Constraint> {
    t.constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::PrimaryKey && !c.fields.is_empty())
}

/// Warns that the table of element `e` has no primary key.
fn warn_no_pk(e: &Element, problems: &mut Vec<Problem>) {
    problem_fix(
        problems,
        e.id,
        Severity::Warning,
        tr!("sql.problem.table_no_pk", table = e.text),
        Fix::AddPrimaryKey,
    );
}

impl Ctx<'_> {
    /// Renders `t`, the table of element `e`, as a [`TableDdl`] for the context's dialect.
    ///
    /// Problems found (no fields, no primary key, bad foreign keys, column notes) are
    /// appended to `problems`; the statements are produced regardless.
    pub fn table_ddl(&self, e: &Element, t: &Table, problems: &mut Vec<Problem>) -> TableDdl {
        let mut out = if self.generic() {
            self.generic_table_ddl(e, t, problems)
        } else {
            self.table_ddl_as(e, t, &self.table(&e.text), problems)
        };
        out.indexes = self.fk_indexes(e, t);
        out
    }

    /// One `CREATE INDEX` per foreign key of `t` that no primary or unique key starts with, when the diagram's
    /// [`cardinal_core::extra::INDEX_FOREIGN_KEYS`] is on.
    fn fk_indexes(&self, e: &Element, t: &Table) -> Vec<String> {
        let on = self
            .diagram
            .extra
            .get(cardinal_core::extra::INDEX_FOREIGN_KEYS)
            .is_some_and(|v| v == "true");
        if !on {
            return Vec::new();
        }
        t.constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey && !t.key_leads_with(&c.fields))
            .map(|c| {
                let cols: Vec<&str> = c
                    .fields
                    .iter()
                    .filter_map(|&i| t.fields.get(i))
                    .map(|f| f.name.as_str())
                    .collect();
                format!(
                    "CREATE INDEX {} ON {} {}",
                    self.cname(&format!("IX_{}_{}", e.text, cols.join("_"))),
                    self.table(&e.text),
                    self.cols(t, &c.fields)
                )
            })
            .collect()
    }

    /// Generic renderer: names and types verbatim, single-column unnamed keys inline, foreign keys always out of line.
    fn generic_table_ddl(&self, e: &Element, t: &Table, problems: &mut Vec<Problem>) -> TableDdl {
        let pre = &self.pre;
        let tname = self.table(&e.text);
        let mut out = TableDdl::default();
        let columns = self.visible_columns(e, t, problems);
        let pk = primary_key(t);
        let inline_pk = pk
            .filter(|c| c.name.is_empty() && c.fields.len() == 1)
            .map(|c| c.fields[0]);
        let inline_uniques: Vec<usize> = t
            .constraints
            .iter()
            .filter(|c| {
                c.kind == ConstraintKind::Unique && c.name.is_empty() && c.fields.len() == 1
            })
            .map(|c| c.fields[0])
            .collect();
        if self.opts.include_comments {
            self.comment_lines(e, t, &mut out.before);
        }
        let mut lines: Vec<String> = Vec::new();
        for (i, f) in &columns {
            let pkc = (inline_pk == Some(*i)).then_some(None);
            let uqc = inline_uniques.contains(i).then_some(None);
            lines.push(format!("    {}", self.column_def(e, f, pkc, uqc, problems)));
        }
        if pk.is_none() {
            warn_no_pk(e, problems);
        }
        if let Some(c) = pk.filter(|c| c.name.is_empty() && c.fields.len() > 1) {
            lines.push(self.key_line(t, None, "PRIMARY KEY", c));
        }
        for c in t
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::Unique && c.name.is_empty() && c.fields.len() > 1)
        {
            lines.push(self.key_line(t, None, "UNIQUE", c));
        }
        out.create = format!("CREATE TABLE {tname} (\n{}\n)", lines.join(",\n"));
        for c in t
            .constraints
            .iter()
            .filter(|c| c.kind != ConstraintKind::ForeignKey && !c.name.is_empty())
        {
            let what = if c.kind == ConstraintKind::PrimaryKey {
                "PRIMARY KEY"
            } else {
                "UNIQUE"
            };
            out.after.push(format!(
                "ALTER TABLE {tname} ADD CONSTRAINT {pre}{} {what} {}",
                c.name,
                self.cols(t, &c.fields)
            ));
        }
        for (ci, c) in t
            .constraints
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == ConstraintKind::ForeignKey)
        {
            let parts = self
                .fk_parts(e, t, ci, c, problems)
                .unwrap_or_else(|| FkParts {
                    name: self.fk_name(&e.text, ci, c),
                    cols: self.cols(t, &c.fields),
                    refs: "??? (???)".into(),
                    actions: match (c.on_delete.trim(), c.on_update.trim()) {
                        ("", "") => vec![],
                        (del, "") => vec![format!("ON DELETE {del}")],
                        ("", upd) => vec![format!("ON UPDATE {upd}")],
                        (del, upd) => vec![format!("ON DELETE {del} ON UPDATE {upd}")],
                    },
                });
            out.fks.push(format!(
                "ALTER TABLE {tname} ADD CONSTRAINT {}\n    {}",
                parts.name,
                parts.body("\n    ")
            ));
        }
        out
    }

    /// Non-separator fields of `t` with their indices; reports an error when there are none.
    fn visible_columns<'t>(
        &self,
        e: &Element,
        t: &'t Table,
        problems: &mut Vec<Problem>,
    ) -> Vec<(usize, &'t Field)> {
        let columns: Vec<(usize, &Field)> = t
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.separator)
            .collect();
        if columns.is_empty() {
            problem_fix(
                problems,
                e.id,
                Severity::Error,
                tr!("sql.problem.table_no_fields", table = e.text),
                Fix::AddField,
            );
        }
        columns
    }

    /// Table-level `PRIMARY KEY (...)` or `UNIQUE (...)` line, prefixed by `CONSTRAINT name` when named.
    fn key_line(&self, t: &Table, name: Option<&str>, kw: &str, c: &Constraint) -> String {
        let cols = self.cols(t, &c.fields);
        match name {
            Some(n) => format!("    CONSTRAINT {n} {kw} {cols}"),
            None => format!("    {kw} {cols}"),
        }
    }

    /// Appends `-- table: text` and `-- table.field: text` lines for every non-empty dictionary entry.
    fn comment_lines(&self, e: &Element, t: &Table, before: &mut Vec<String>) {
        if !e.dictionary.trim().is_empty() {
            before.push(format!("-- {}: {}", e.text, one_line(&e.dictionary)));
        }
        for f in t
            .fields
            .iter()
            .filter(|f| !f.separator && !f.dictionary.trim().is_empty())
        {
            before.push(format!(
                "-- {}.{}: {}",
                e.text,
                f.name,
                one_line(&f.dictionary)
            ));
        }
    }

    /// Renders `t` for a dialect-specific target, creating it as `tref` instead of its own name.
    ///
    /// A single-column primary key is written inline when it is unnamed, or when the
    /// dialect is SQLite and the column auto-increments (SQLite only accepts `AUTOINCREMENT`
    /// inline on the key column). Unique constraints follow the same rule. Foreign keys
    /// go inline in SQLite, which cannot add them later, and into [`TableDdl::fks`] elsewhere.
    pub fn table_ddl_as(
        &self,
        e: &Element,
        t: &Table,
        tref: &str,
        problems: &mut Vec<Problem>,
    ) -> TableDdl {
        let d = self.d;
        let mut out = TableDdl::default();
        let columns = self.visible_columns(e, t, problems);
        let pk = primary_key(t);
        if pk.is_none() {
            warn_no_pk(e, problems);
        }
        let pk_name = pk.and_then(|c| self.key_name(&e.text, t, c));
        let sqlite_auto_pk = d == Dialect::Sqlite
            && pk.is_some_and(|c| {
                c.fields.len() == 1
                    && t.fields
                        .get(c.fields[0])
                        .is_some_and(|f| Self::canonical(f).is_auto())
            });
        let inline_pk = pk
            .filter(|c| c.fields.len() == 1 && (c.name.is_empty() || sqlite_auto_pk))
            .map(|c| c.fields[0]);
        let uniques: Vec<&Constraint> = t
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::Unique && !c.fields.is_empty())
            .collect();
        let inline_uq = |c: &&Constraint| c.fields.len() == 1 && c.name.is_empty();
        if self.opts.include_comments && matches!(d, Dialect::Sqlite) {
            self.comment_lines(e, t, &mut out.before);
        }
        let mut lines: Vec<String> = Vec::new();
        for (i, f) in &columns {
            let pkc = (inline_pk == Some(*i)).then_some(pk_name.as_deref());
            let uq = uniques.iter().find(|c| inline_uq(c) && c.fields[0] == *i);
            let uq_name = uq.map(|c| self.key_name(&e.text, t, c));
            let uqc = uq_name.as_ref().map(|n| n.as_deref());
            lines.push(format!("    {}", self.column_def(e, f, pkc, uqc, problems)));
        }
        if let Some(c) = pk.filter(|_| inline_pk.is_none()) {
            lines.push(self.key_line(t, pk_name.as_deref(), "PRIMARY KEY", c));
        }
        for c in uniques.iter().filter(|c| !inline_uq(c)) {
            let name = self.key_name(&e.text, t, c);
            lines.push(self.key_line(t, name.as_deref(), "UNIQUE", c));
        }
        for (ci, c) in t
            .constraints
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == ConstraintKind::ForeignKey)
        {
            let Some(parts) = self.fk_parts(e, t, ci, c, problems) else {
                continue;
            };
            if d == Dialect::Sqlite {
                lines.push(format!("    CONSTRAINT {} {}", parts.name, parts.body(" ")));
            } else {
                out.fks.push(format!(
                    "ALTER TABLE {tref} ADD CONSTRAINT {}\n    {}",
                    parts.name,
                    parts.body("\n    ")
                ));
            }
        }
        let mut create = format!("CREATE TABLE {tref} (\n{}\n)", lines.join(",\n"));
        if self.opts.include_comments {
            self.comments_after(e, t, tref, &mut create, &mut out.after);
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
        e: &Element,
        t: &Table,
        tref: &str,
        create: &mut String,
        after: &mut Vec<String>,
    ) {
        let fields = || {
            t.fields
                .iter()
                .filter(|f| !f.separator && !f.dictionary.trim().is_empty())
        };
        let tdict = e.dictionary.trim();
        match self.d {
            Dialect::PostgreSql | Dialect::Oracle => {
                if !tdict.is_empty() {
                    after.push(format!(
                        "COMMENT ON TABLE {tref} IS {}",
                        self.literal(tdict)
                    ));
                }
                for f in fields() {
                    after.push(format!(
                        "COMMENT ON COLUMN {tref}.{} IS {}",
                        self.col(&f.name),
                        self.literal(&f.dictionary)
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
                let table = self.raw_table(&e.text).replace('\'', "''");
                let base = |value: &str| {
                    format!(
                        "EXEC sp_addextendedproperty @name = N'MS_Description', @value = {}, @level0type = N'SCHEMA', @level0name = N'{schema}', @level1type = N'TABLE', @level1name = N'{table}'",
                        self.literal(value)
                    )
                };
                if !tdict.is_empty() {
                    after.push(base(tdict));
                }
                for f in fields() {
                    after.push(format!(
                        "{}, @level2type = N'COLUMN', @level2name = N'{}'",
                        base(&f.dictionary),
                        f.name.replace('\'', "''")
                    ));
                }
            }
            Dialect::Sqlite | Dialect::Generic => {}
        }
    }
}
