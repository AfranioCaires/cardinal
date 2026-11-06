//! The dialect-neutral schema every importer reduces its input to.
//!
//! [`Schema`], [`SchemaTable`], [`SchemaColumn`], [`KeyDef`] and [`ForeignKeyDef`] hold
//! just what the diagram needs: names, type text, nullability, defaults and keys. Names
//! are matched case-insensitively wherever the source dialects fold case
//! ([`Schema::find`], [`SchemaTable::column`]). `convert` builds the diagram from it.

mod convert;
mod foreign_key;
pub(crate) use foreign_key::is_nullable;

pub use convert::{schema_to_diagram, schema_to_imported};

/// A set of tables read from some source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Schema {
    pub name: String,
    pub tables: Vec<SchemaTable>,
}

/// A table with its columns and keys.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SchemaTable {
    pub name: String,
    pub columns: Vec<SchemaColumn>,
    /// At most one; `None` when the table has no key.
    pub primary_key: Option<KeyDef>,
    pub uniques: Vec<KeyDef>,
    pub foreign_keys: Vec<ForeignKeyDef>,
    pub comment: String,
}

/// A column as read from the source.
#[derive(Clone, Debug, PartialEq)]
pub struct SchemaColumn {
    pub name: String,
    /// Type text as the source spelled it, unparsed.
    pub data_type: String,
    pub nullable: bool,
    /// Default expression as SQL text, or `None`.
    pub default: Option<String>,
    /// Other clauses to keep, such as `AUTO_INCREMENT` or `GENERATED ... AS IDENTITY`.
    pub extra: String,
    pub comment: String,
}

impl SchemaColumn {
    /// A nullable column with no default, extra or comment.
    pub fn new(name: impl Into<String>, data_type: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            data_type: data_type.into(),
            nullable: true,
            default: None,
            extra: String::new(),
            comment: String::new(),
        }
    }
}

/// A primary or unique key. An empty `name` means the source gave none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyDef {
    pub name: String,
    pub columns: Vec<String>,
}

/// A foreign key. An empty `name` means the source gave none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForeignKeyDef {
    pub name: String,
    pub columns: Vec<String>,
    pub ref_table: String,
    /// Referenced columns; empty means the primary key of the referenced table.
    pub ref_columns: Vec<String>,
    /// Upper-case action (`CASCADE`, `SET NULL`, ...); empty for the default.
    pub on_delete: String,
    pub on_update: String,
}

impl Schema {
    /// Index of the table called `name`.
    ///
    /// Tries an exact match, then a case-insensitive one, then compares only the last part
    /// of a qualified name with quotes removed, so `"public"."Users"` finds `users`.
    pub fn find(&self, name: &str) -> Option<usize> {
        let last = |s: &str| {
            s.rsplit('.')
                .next()
                .unwrap_or(s)
                .trim_matches(|c| c == '"' || c == '`' || c == '[' || c == ']')
                .to_string()
        };
        self.tables
            .iter()
            .position(|t| t.name == name)
            .or_else(|| {
                self.tables
                    .iter()
                    .position(|t| t.name.eq_ignore_ascii_case(name))
            })
            .or_else(|| {
                self.tables
                    .iter()
                    .position(|t| last(&t.name).eq_ignore_ascii_case(&last(name)))
            })
    }
}

impl SchemaTable {
    /// Index of column `name`, exact match first, then ignoring case.
    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns
            .iter()
            .position(|c| c.name == name)
            .or_else(|| {
                self.columns
                    .iter()
                    .position(|c| c.name.eq_ignore_ascii_case(name))
            })
    }
}

#[cfg(test)]
mod tests;
