//! Intermediate structures of the Prisma exporter, between the table model and the printed schema.

use cardinal_core::{Element, Table};

use super::types::PType;

/// A scalar field of a [`Model`].
pub(super) struct Scalar {
    pub(super) name: String,
    /// Original column name; differs from `name` when it was sanitized, and drives `@map`.
    pub(super) column: String,
    pub(super) ty: PType,
    pub(super) optional: bool,
    /// Field attributes without the type's `@db`, such as `@id` or `@unique`.
    pub(super) attrs: Vec<String>,
    pub(super) doc: String,
    /// Generator note about this field (unknown or adjusted type), appended to its docs.
    pub(super) comment: String,
}

/// A foreign key resolved to model and field indices. `child` holds the foreign-key fields.
pub(super) struct Rel {
    pub(super) child: usize,
    pub(super) parent: usize,
    /// Indices into the child model's scalars.
    pub(super) fields: Vec<usize>,
    /// Indices into the parent model's scalars, parallel to `fields`.
    pub(super) refs: Vec<usize>,
    /// Relation name; set only when several relations join the same models or a model refers to itself.
    pub(super) name: Option<String>,
    pub(super) child_field: String,
    pub(super) parent_field: String,
    pub(super) optional: bool,
    /// True when the foreign-key columns are the primary key or unique, so the back reference is a single optional value.
    pub(super) one_to_one: bool,
    pub(super) on_delete: Option<&'static str>,
    pub(super) on_update: Option<&'static str>,
    /// Constraint name for `map:`, absent on SQLite.
    pub(super) map: Option<String>,
}

/// A Prisma model being built for one logical table.
pub(super) struct Model<'a> {
    pub(super) el: &'a Element,
    pub(super) table: &'a Table,
    pub(super) name: String,
    pub(super) scalars: Vec<Scalar>,
    /// Table field index to scalar index; `None` for separator rows.
    pub(super) of_field: Vec<Option<usize>>,
    /// Block attributes (`@@id`, `@@unique`) without the trailing `@@map`/`@@ignore`.
    pub(super) block: Vec<String>,
    pub(super) has_unique: bool,
    /// Set when the model has no unique criterion and must be marked `@@ignore`.
    pub(super) ignored: bool,
}
