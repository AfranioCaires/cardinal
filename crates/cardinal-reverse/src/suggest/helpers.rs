//! Small readers and writers used by the suggestion pass.

use std::collections::BTreeSet;

use cardinal_core::edit;
use cardinal_core::geom::Point;
use cardinal_core::model::*;

/// A logical table with the key information the suggestion needs.
pub(super) struct Tab<'a> {
    pub(super) el: &'a Element,
    pub(super) table: &'a Table,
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
}

/// Sets the relationship's text and widens its box, keeping it centred, to fit the name.
pub(super) fn name_relationship(diagram: &mut Diagram, element_id: ElementId, name: &str) {
    if let Some(element) = diagram.get_mut(element_id) {
        element.text = name.to_string();
        let w = (name.chars().count() as f32 * 7.5 + 50.0)
            .max(element.bounds.w)
            .round();
        element.bounds.x -= ((w - element.bounds.w) / 2.0).round();
        element.bounds.w = w;
    }
}

/// Sets the cardinality of a cardinality label element.
pub(super) fn set_card(diagram: &mut Diagram, id: ElementId, card: Card) {
    if let Some(ElementKind::Cardinality(card_label)) = diagram.get_mut(id).map(|e| &mut e.kind) {
        card_label.card = card;
    }
}

/// Attaches attributes to `owner`, to the right of it.
///
/// Each tuple is `(name, data type, is identifier)`.
pub(super) fn add_attributes(
    diagram: &mut Diagram,
    owner: ElementId,
    fields: &[(String, String, bool)],
) {
    let anchor = diagram
        .get(owner)
        .map(|e| Point::new(e.bounds.right() + 200.0, e.bounds.y))
        .unwrap_or_default();
    for (name, ty, ident) in fields {
        let made = edit::attach_attribute(diagram, Some(owner), anchor, *ident);
        if let Some(element) = made.first().and_then(|id| diagram.get_mut(*id)) {
            element.text = name.clone();
            element.bounds.w = edit::attribute_width(name);
            if let ElementKind::Attribute(attribute) = &mut element.kind {
                attribute.data_type = ty.clone();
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
