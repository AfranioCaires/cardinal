//! Small readers and writers used by the suggestion pass.

use std::collections::BTreeSet;

use cardinal_core::edit;
use cardinal_core::geom::Point;
use cardinal_core::model::*;

use crate::schema::is_nullable;

/// A logical table with the key information the suggestion needs.
pub(super) struct Tab<'a> {
    pub(super) el: &'a Element,
    pub(super) t: &'a Table,
    /// Indices of the primary key fields, from constraints and from field flags.
    pub(super) pk: BTreeSet<usize>,
    /// Foreign keys whose target is a table in the same diagram.
    pub(super) fks: Vec<&'a Constraint>,
}

impl Tab<'_> {
    /// Indices of every field that takes part in a foreign key.
    pub(super) fn fk_cols(&self) -> BTreeSet<usize> {
        self.fks
            .iter()
            .flat_map(|c| c.fields.iter().copied())
            .collect()
    }
    /// Whether field `i` accepts `NULL`: not a primary key and not marked `NOT NULL`.
    pub(super) fn nullable(&self, i: usize) -> bool {
        self.t.fields.get(i).is_some_and(is_nullable)
    }
    /// Whether `cols` is exactly the primary key or a unique key, so the relation can be 1:1.
    pub(super) fn is_key(&self, cols: &[usize]) -> bool {
        let set: BTreeSet<usize> = cols.iter().copied().collect();
        (set == self.pk && !set.is_empty())
            || self.t.constraints.iter().any(|c| {
                c.kind == ConstraintKind::Unique
                    && c.fields.iter().copied().collect::<BTreeSet<_>>() == set
            })
            || (cols.len() == 1 && self.t.fields.get(cols[0]).is_some_and(|f| f.unique))
    }
}

/// Sets the relationship's text and widens its box, keeping it centred, to fit the name.
pub(super) fn name_relationship(d: &mut Diagram, r: ElementId, name: &str) {
    if let Some(x) = d.get_mut(r) {
        x.text = name.to_string();
        let w = (name.chars().count() as f32 * 7.5 + 50.0)
            .max(x.bounds.w)
            .round();
        x.bounds.x -= ((w - x.bounds.w) / 2.0).round();
        x.bounds.w = w;
    }
}

/// Sets the cardinality of a cardinality label element.
pub(super) fn set_card(d: &mut Diagram, id: ElementId, card: Card) {
    if let Some(ElementKind::Cardinality(c)) = d.get_mut(id).map(|e| &mut e.kind) {
        c.card = card;
    }
}

/// Attaches attributes to `owner`, to the right of it.
///
/// Each tuple is `(name, data type, is identifier)`.
pub(super) fn add_attributes(d: &mut Diagram, owner: ElementId, fields: &[(String, String, bool)]) {
    let anchor = d
        .get(owner)
        .map(|e| Point::new(e.bounds.right() + 200.0, e.bounds.y))
        .unwrap_or_default();
    for (name, ty, ident) in fields {
        let made = edit::attach_attribute(d, Some(owner), anchor, *ident);
        if let Some(e) = made.first().and_then(|id| d.get_mut(*id)) {
            e.text = name.clone();
            e.bounds.w = edit::attribute_width(name);
            if let ElementKind::Attribute(a) = &mut e.kind {
                a.data_type = ty.clone();
            }
        }
    }
}

/// Recovers the relationship name from a column called `fk_<Parent>_<Name>_<ref column>`, the form `cardinal_core::convert` generates, or `None` when the column does not match.
pub(super) fn name_from_fk_column(col: &str, parent: &str, ref_col: &str) -> Option<String> {
    let lower = col.to_lowercase();
    let prefix = format!("fk_{}_", parent.to_lowercase());
    let suffix = format!("_{}", ref_col.to_lowercase());
    if lower.starts_with(&prefix)
        && lower.ends_with(&suffix)
        && lower.len() > prefix.len() + suffix.len()
    {
        Some(col[prefix.len()..col.len() - suffix.len()].to_string())
    } else {
        None
    }
}
