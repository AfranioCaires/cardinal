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
        let p = self.pre.trim();
        p.strip_suffix('.')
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
        self.d.ident(&self.raw_table(name))
    }

    /// Fully qualified, quoted table name.
    pub fn table(&self, name: &str) -> String {
        if self.generic() {
            return format!("{}{name}", self.pre);
        }
        match self.schema() {
            Some(s) => format!("{}.{}", self.d.ident(s), self.d.ident(name)),
            None => self.bare_table(name),
        }
    }

    /// Quoted constraint or index name with the name prefix applied.
    pub fn cname(&self, name: &str) -> String {
        if self.generic() {
            return format!("{}{name}", self.pre);
        }
        self.d.ident(&format!("{}{name}", self.name_prefix()))
    }

    /// Quoted column name, or `?` for a blank name so the script keeps its shape.
    pub fn col(&self, name: &str) -> String {
        if name.trim().is_empty() {
            return "?".into();
        }
        self.d.ident(name)
    }

    /// Parenthesised column list for the field indices `idx` of `t`.
    ///
    /// Blank names render as `?` and out-of-range indices as `???`, which flags a stale constraint in the output instead of panicking.
    pub fn cols(&self, t: &Table, idx: &[usize]) -> String {
        let names: Vec<String> = idx
            .iter()
            .map(|&i| match t.fields.get(i) {
                Some(f) if f.name.trim().is_empty() => "?".to_string(),
                Some(f) => self.d.ident(&f.name),
                None => "???".to_string(),
            })
            .collect();
        format!("({})", names.join(", "))
    }

    /// Name of the foreign key at position `ci` among `tname`'s constraints: the user's name if set, else `FK_<table>_<ci+1>`.
    pub fn fk_name(&self, tname: &str, ci: usize, c: &Constraint) -> String {
        if c.name.is_empty() {
            self.cname(&format!("FK_{tname}_{}", ci + 1))
        } else {
            self.cname(&c.name)
        }
    }

    /// Default name for a primary key (`PK_<table>`) or unique constraint (`UQ_<table>_<columns>`).
    pub fn generated_key_name(&self, tname: &str, t: &Table, c: &Constraint) -> String {
        match c.kind {
            ConstraintKind::PrimaryKey => format!("PK_{tname}"),
            _ => {
                let cols: Vec<&str> = c
                    .fields
                    .iter()
                    .filter_map(|&i| t.fields.get(i))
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
    pub fn key_name(&self, tname: &str, t: &Table, c: &Constraint) -> Option<String> {
        if !c.name.is_empty() {
            return Some(self.cname(&c.name));
        }
        matches!(self.d, Dialect::SqlServer | Dialect::Oracle)
            .then(|| self.cname(&self.generated_key_name(tname, t, c)))
    }
    /// Single-line string literal for dictionary text.
    pub fn literal(&self, s: &str) -> String {
        self.d.string_literal(&one_line(s))
    }
}
