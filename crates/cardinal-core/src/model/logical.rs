//! Logical-model payloads: relational tables.
//!
//! A [`Table`] element holds [`Field`]s (columns) and [`Constraint`]s. Constraints refer
//! to fields by index into [`Table::fields`], so inserting or removing a field must
//! shift those indices; [`crate::edit`] does this.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{Card, Complement, ElementId};

/// A table column.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub name: String,
    pub data_type: String,
    /// Raw SQL column suffix such as `NOT NULL`, appended after the type.
    pub complement: String,
    pub primary_key: bool,
    /// Display flag for the FK marker; the authoritative link is the table's [`ConstraintKind::ForeignKey`] constraint.
    pub foreign_key: bool,
    pub unique: bool,
    /// Draws a visual divider row instead of a column. SQL generation skips such rows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub separator: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dictionary: String,
    /// How deep the field sits inside embedded documents: `0` for a top-level field, one more for each enclosing
    /// object or array field above it. Only document (NoSQL) diagrams nest fields.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub depth: u8,
    /// Hides the fields nested under this one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub collapsed: bool,
}

fn is_zero(value: &u8) -> bool {
    *value == 0
}

impl Field {
    /// Whether the column rejects `NULL`: it is flagged as primary key or its complement says `NOT NULL`.
    pub fn not_null(&self) -> bool {
        self.primary_key || Complement::parse(&self.complement).not_null == Some(true)
    }
}

/// The indexes of the fields drawn as rows: every field except those nested under a collapsed one.
pub fn visible_rows(fields: &[Field]) -> Vec<usize> {
    let mut hidden_below: Option<u8> = None;
    let mut out = Vec::with_capacity(fields.len());
    for (i, field) in fields.iter().enumerate() {
        if hidden_below.is_some_and(|d| field.depth > d) {
            continue;
        }
        hidden_below = field.collapsed.then_some(field.depth);
        out.push(i);
    }
    out
}

/// Whether field `i` of `fields` has fields nested under it.
pub fn has_children(fields: &[Field], i: usize) -> bool {
    let depth = fields.get(i).map_or(0, |f| f.depth);
    fields.get(i + 1).is_some_and(|n| n.depth > depth)
}

/// Kind of table constraint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintKind {
    #[default]
    PrimaryKey,
    Unique,
    ForeignKey,
}

impl ConstraintKind {
    /// Decodes the brModelo 3 numeric code (`0` primary key, `1` unique, `2` foreign key); unknown codes read as primary key.
    pub fn from_brmodelo(v: i64) -> Self {
        match v {
            1 => ConstraintKind::Unique,
            2 => ConstraintKind::ForeignKey,
            _ => ConstraintKind::PrimaryKey,
        }
    }
    /// Encodes to the brModelo 3 numeric code; inverse of [`ConstraintKind::from_brmodelo`].
    pub fn brmodelo(self) -> i64 {
        match self {
            ConstraintKind::PrimaryKey => 0,
            ConstraintKind::Unique => 1,
            ConstraintKind::ForeignKey => 2,
        }
    }
}

/// A primary key, unique or foreign key constraint over one or more fields.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Constraint {
    pub kind: ConstraintKind,
    pub name: String,
    /// Indices into [`Table::fields`] of the constrained columns, in key order.
    pub fields: Vec<usize>,
    /// Foreign keys only: the referenced table element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub references: Option<ElementId>,
    /// Foreign keys only: indices into the referenced table's fields, parallel to `fields`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub referenced_fields: Vec<usize>,
    /// Foreign keys only: the line drawn between the two tables.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<ElementId>,
    /// Referential action for `ON UPDATE`, such as `CASCADE`. Empty means the database default; importers store
    /// it as [`referential_action`] spells it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub on_update: String,
    /// Referential action for `ON DELETE`. Empty means the database default.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub on_delete: String,
}

/// Spells a referential action the way the model stores it: upper case with single spaces, and empty for
/// `NO ACTION`, which is what every supported database does when no action is given.
///
/// # Examples
///
/// ```
/// use cardinal_core::model::referential_action;
///
/// assert_eq!(referential_action(" set  null "), "SET NULL");
/// assert_eq!(referential_action("No Action"), "");
/// ```
pub fn referential_action(action: &str) -> String {
    let text = action
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase();
    if text == "NO ACTION" {
        String::new()
    } else {
        text
    }
}

/// Columns and constraints of a logical table. The table name is the element's `text`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub fields: Vec<Field>,
    pub constraints: Vec<Constraint>,
    /// Draws the constraint list under the columns.
    #[serde(default)]
    pub show_constraints: bool,
}

impl Table {
    /// The indexes of the fields drawn as rows, see [`visible_rows`].
    pub fn rows(&self) -> Vec<usize> {
        visible_rows(&self.fields)
    }

    /// The fields that are columns, skipping separator rows, with their indexes.
    pub fn columns(&self) -> impl Iterator<Item = (usize, &Field)> {
        self.fields.iter().enumerate().filter(|(_, f)| !f.separator)
    }

    /// The indexes of the primary key: the columns flagged as key plus the fields of every primary key
    /// constraint that exist.
    pub fn primary_key(&self) -> BTreeSet<usize> {
        let mut key: BTreeSet<usize> = self
            .columns()
            .filter(|(_, f)| f.primary_key)
            .map(|(i, _)| i)
            .collect();
        for constraint in self
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::PrimaryKey)
        {
            key.extend(
                constraint
                    .fields
                    .iter()
                    .copied()
                    .filter(|&i| i < self.fields.len()),
            );
        }
        key
    }

    /// The first primary key constraint that has fields: the one whose name and column order SQL uses.
    pub fn primary_key_constraint(&self) -> Option<&Constraint> {
        self.constraints
            .iter()
            .find(|c| c.kind == ConstraintKind::PrimaryKey && !c.fields.is_empty())
    }

    /// Whether `cols`, in any order, are exactly the primary key or a unique key of the table.
    pub fn is_key(&self, cols: &[usize]) -> bool {
        let set: BTreeSet<usize> = cols.iter().copied().collect();
        (!set.is_empty() && set == self.primary_key())
            || self.constraints.iter().any(|c| {
                c.kind == ConstraintKind::Unique
                    && c.fields.iter().copied().collect::<BTreeSet<_>>() == set
            })
            || (cols.len() == 1 && self.fields.get(cols[0]).is_some_and(|f| f.unique))
    }

    /// The cardinalities a foreign key over `cols` puts on its line, as `(referencing end, referenced end)`.
    ///
    /// The referencing table's end is `0..1` when the columns are a key, which makes the relationship 1:1, and
    /// `0..N` otherwise. The referenced table's end is `0..1` when any of the columns accepts `NULL` and `1..1`
    /// when all are required.
    pub fn foreign_key_cards(&self, cols: &[usize]) -> (Card, Card) {
        let optional = cols
            .iter()
            .any(|&i| self.fields.get(i).is_some_and(|f| !f.not_null()));
        (
            if self.is_key(cols) {
                Card::ZeroOne
            } else {
                Card::ZeroMany
            },
            if optional {
                Card::ZeroOne
            } else {
                Card::OneOne
            },
        )
    }

    /// Whether a primary or unique key of the table starts with exactly `fields`, in any order, so the index the
    /// database builds for that key also serves lookups by those fields.
    pub fn key_leads_with(&self, fields: &[usize]) -> bool {
        let want: BTreeSet<usize> = fields.iter().copied().collect();
        let flagged: Vec<usize> = self
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| f.primary_key && !f.separator)
            .map(|(i, _)| i)
            .collect();
        let unique = self
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| f.unique && !f.separator)
            .map(|(i, _)| vec![i]);
        let constraints = self
            .constraints
            .iter()
            .filter(|c| c.kind != ConstraintKind::ForeignKey)
            .map(|c| c.fields.clone());
        !want.is_empty()
            && constraints.chain(unique).chain([flagged]).any(|k| {
                k.len() >= want.len()
                    && k[..want.len()].iter().copied().collect::<BTreeSet<_>>() == want
            })
    }
}
