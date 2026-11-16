//! Checks on logical tables shared by the problems of the SQL generator and the validation rules of
//! `cardinal-analysis`.
//!
//! Each side words and grades what these find its own way (a table without a primary key is a warning when
//! generating SQL and an error in validation), so the functions only detect.

use cardinal_core::model::{Constraint, Diagram, Element, Field, Table};

/// Whether `t` has no columns: no fields, or only separators.
pub fn has_no_columns(table: &Table) -> bool {
    table.columns().next().is_none()
}

/// Whether field `f` has no data type.
pub fn untyped(field: &Field) -> bool {
    field.data_type.trim().is_empty()
}

/// The table element foreign key `c` references, with its table, or `None` when it points at no table.
pub fn fk_target<'d>(
    diagram: &'d Diagram,
    constraint: &Constraint,
) -> Option<(&'d Element, &'d Table)> {
    constraint
        .references
        .and_then(|r| diagram.get(r))
        .and_then(|r| r.table().map(|rt| (r, rt)))
}

/// The column pairs of foreign key `c`, from table `t` to the referenced table `rt`, whose types do not match
/// ([`crate::fk_types_match`]), in key order. Pairs with an index out of range are skipped.
pub fn fk_type_mismatches<'a>(
    table: &'a Table,
    rt: &'a Table,
    constraint: &'a Constraint,
) -> impl Iterator<Item = (&'a Field, &'a Field)> + 'a {
    constraint
        .fields
        .iter()
        .zip(&constraint.referenced_fields)
        .filter_map(|(a, b)| Some((table.fields.get(*a)?, rt.fields.get(*b)?)))
        .filter(|(fa, fb)| !crate::fk_types_match(fa, fb))
}
