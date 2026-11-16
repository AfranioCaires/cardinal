//! Name resolution for tables, columns and constraints.
//!
//! Applies the schema prefix and the dialect's quoting rules in one place. A prefix
//! that ends in a single `.` is a schema (`app.` gives `app.table`); any other
//! prefix is glued onto the name (`tb_` gives `tb_table`).

use cardinal_core::model::*;

use super::{one_line, Ctx};
use crate::Dialect;

impl Ctx<'_> {
    /// The schema part of the prefix, or `None` when the prefix is empty or is a plain name prefix.
    ///
    /// Only a single `name.` form counts: `a.b.` is not a schema.
    pub fn schema(&self) -> Option<&str> {
        let text = self.pre.trim();
        text.strip_suffix('.')
            .filter(|s| !s.is_empty() && !s.contains('.'))
    }

    /// Prefix that is glued to names, which is empty when the prefix denotes a schema.
    fn name_prefix(&self) -> &str {
        if self.schema().is_some() {
            ""
        } else {
            self.pre.as_str()
        }
    }

    /// Table name with the name prefix applied but not quoted.
    pub fn raw_table(&self, name: &str) -> String {
        format!("{}{name}", self.name_prefix())
    }

    /// Quoted table name without schema qualification, as `ALTER TABLE ... RENAME TO` requires.
    pub fn bare_table(&self, name: &str) -> String {
        if self.generic() {
            return format!("{}{name}", self.pre);
        }
        self.dialect.ident(&self.raw_table(name))
    }

    /// Fully qualified, quoted table name.
    pub fn table(&self, name: &str) -> String {
        if self.generic() {
            return format!("{}{name}", self.pre);
        }
        match self.schema() {
            Some(schema) => format!(
                "{}.{}",
                self.dialect.ident(schema),
                self.dialect.ident(name)
            ),
            None => self.bare_table(name),
        }
    }

    /// Quoted constraint or index name with the name prefix applied.
    pub fn cname(&self, name: &str) -> String {
        if self.generic() {
            return format!("{}{name}", self.pre);
        }
        self.dialect.ident(&format!("{}{name}", self.name_prefix()))
    }

    /// Quoted column name, or `?` for a blank name so the script keeps its shape.
    pub fn col(&self, name: &str) -> String {
        if name.trim().is_empty() {
            return "?".into();
        }
        self.dialect.ident(name)
    }

    /// Parenthesised column list for the field indices `idx` of `table`.
    ///
    /// Blank names render as `?` and out-of-range indices as `???`, which flags a stale constraint in the output instead of panicking.
    pub fn cols(&self, table: &Table, idx: &[usize]) -> String {
        let names: Vec<String> = idx
            .iter()
            .map(|&i| match table.fields.get(i) {
                Some(field) if field.name.trim().is_empty() => "?".to_string(),
                Some(field) => self.dialect.ident(&field.name),
                None => "???".to_string(),
            })
            .collect();
        format!("({})", names.join(", "))
    }

    /// Name of the foreign key at position `ci` among `tname`'s constraints: the user's name if set, else `FK_<table>_<ci+1>`.
    pub fn fk_name(&self, tname: &str, ci: usize, constraint: &Constraint) -> String {
        if constraint.name.is_empty() {
            self.cname(&format!("FK_{tname}_{}", ci + 1))
        } else {
            self.cname(&constraint.name)
        }
    }

    /// Default name for a primary key (`PK_<table>`) or unique constraint (`UQ_<table>_<columns>`).
    pub fn generated_key_name(
        &self,
        tname: &str,
        table: &Table,
        constraint: &Constraint,
    ) -> String {
        match constraint.kind {
            ConstraintKind::PrimaryKey => format!("PK_{tname}"),
            _ => {
                let cols: Vec<&str> = constraint
                    .fields
                    .iter()
                    .filter_map(|&i| table.fields.get(i))
                    .map(|f| f.name.as_str())
                    .collect();
                format!("UQ_{tname}_{}", cols.join("_"))
            }
        }
    }

    /// Explicit name to emit for a primary or unique key, or `None` to let the database choose.
    ///
    /// A user-given name always wins. SQL Server and Oracle always get one, so that
    /// migrations can drop the key by name later.
    pub fn key_name(&self, tname: &str, table: &Table, constraint: &Constraint) -> Option<String> {
        if !constraint.name.is_empty() {
            return Some(self.cname(&constraint.name));
        }
        matches!(self.dialect, Dialect::SqlServer | Dialect::Oracle)
            .then(|| self.cname(&self.generated_key_name(tname, table, constraint)))
    }
    /// Single-line string literal for dictionary text.
    pub fn literal(&self, text: &str) -> String {
        self.dialect.string_literal(&one_line(text))
    }
}
