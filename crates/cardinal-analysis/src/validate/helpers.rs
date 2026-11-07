//! Diagram queries shared by the conceptual rules and the decomposition code.
//!
//! Conceptual diagrams connect elements with lines; these helpers turn that into the structures the rules reason about: the legs of a relationship, the attributes of an owner (including nested ones), and subtype membership.

use std::collections::{BTreeMap, BTreeSet};

use cardinal_core::{Card, Diagram, Element, ElementId, ElementKind};
use cardinal_i18n::tr;

use crate::text::{self, quoted};

/// True for entities and associative entities.
pub(crate) fn is_entity(k: &ElementKind) -> bool {
    matches!(k, ElementKind::Entity | ElementKind::AssociativeEntity)
}

/// Kind of the element `id`, or `None` when absent or dangling.
pub(super) fn kind_of(d: &Diagram, id: Option<ElementId>) -> Option<&ElementKind> {
    id.and_then(|i| d.get(i)).map(|e| &e.kind)
}

/// One connection of a relationship to an entity.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leg {
    pub line: ElementId,
    pub entity: ElementId,
    /// `None` when the line has no cardinality label.
    pub card: Option<Card>,
}

/// Cardinality written on `line`, if any.
pub(crate) fn card_of(d: &Diagram, line: ElementId) -> Option<Card> {
    match d.card_of_line(line).map(|e| &e.kind) {
        Some(ElementKind::Cardinality(c)) => Some(c.card),
        _ => None,
    }
}

/// Entity connections of `rel`. Lines to anything but another entity, and self-loops, are ignored.
pub(crate) fn legs(d: &Diagram, rel: ElementId) -> Vec<Leg> {
    d.lines_of(rel)
        .filter_map(|le| {
            let l = le.line()?;
            let other = if l.a.element == Some(rel) {
                l.b.element?
            } else {
                l.a.element?
            };
            if other == rel || !is_entity(&d.get(other)?.kind) {
                return None;
            }
            Some(Leg {
                line: le.id,
                entity: other,
                card: card_of(d, le.id),
            })
        })
        .collect()
}

/// Attributes directly connected to `owner`, without duplicates.
pub(crate) fn attributes_of(d: &Diagram, owner: ElementId) -> Vec<&Element> {
    let mut seen = BTreeSet::new();
    d.neighbors(owner)
        .into_iter()
        .filter(|n| seen.insert(*n))
        .filter_map(|n| d.get(n))
        .filter(|e| matches!(e.kind, ElementKind::Attribute(_)))
        .collect()
}

/// Attributes nested under the composite attribute `attr`, excluding its owner `parent`, which is also a neighbor.
pub(crate) fn sub_attributes(d: &Diagram, attr: ElementId, parent: ElementId) -> Vec<&Element> {
    attributes_of(d, attr)
        .into_iter()
        .filter(|e| e.id != parent)
        .collect()
}

/// True when `e` is connected to a specialization or union triangle and is not its general entity.
pub(crate) fn is_subtype(d: &Diagram, e: ElementId) -> bool {
    d.neighbors(e).into_iter().any(|n| {
        matches!(
            kind_of(d, Some(n)),
            Some(ElementKind::Specialization(_) | ElementKind::Union(_))
        ) && d.triangle_general(n) != Some(e)
    })
}

/// True when the attribute is flagged multivalued and its maximum cardinality is `n` or above one.
pub(super) fn is_multivalued(a: &cardinal_core::Attribute) -> bool {
    let max = a.card_max.trim();
    a.multivalued && (max.eq_ignore_ascii_case("n") || max.parse::<u32>().map_or(true, |k| k > 1))
}

/// Quoted names of `ids` joined into a localized list, for messages.
pub(super) fn names(d: &Diagram, ids: &[ElementId]) -> String {
    let v: Vec<String> = ids
        .iter()
        .map(|i| quoted(d.get(*i).map_or("", |e| e.text.as_str())))
        .collect();
    join_pt(&v)
}

/// Joins items with commas and the localized "and" before the last one.
pub(crate) fn join_pt(v: &[String]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        n => tr!(
            "analysis.join_and",
            init = v[..n - 1].join(", "),
            last = v[n - 1]
        ),
    }
}

/// Groups of ids whose names are equal under [`crate::text::key`]. Blank names are ignored and only groups of two or more are returned.
pub(super) fn duplicates<'a>(
    items: impl Iterator<Item = (ElementId, &'a str)>,
) -> Vec<Vec<ElementId>> {
    let mut groups: BTreeMap<String, Vec<ElementId>> = BTreeMap::new();
    for (id, name) in items {
        let k = text::key(name);
        if !k.is_empty() {
            groups.entry(k).or_default().push(id);
        }
    }
    let mut v: Vec<Vec<ElementId>> = groups.into_values().filter(|g| g.len() > 1).collect();
    v.sort();
    v
}
