//! Diagram queries shared by the conceptual rules and the decomposition code.
//!
//! Conceptual diagrams connect elements with lines; these helpers turn that into the structures the rules reason about: the attributes of an owner (including nested ones), and subtype membership.

use std::collections::{BTreeMap, BTreeSet};

use cardinal_core::{Card, Diagram, Element, ElementId, ElementKind};
use cardinal_i18n::tr;

use crate::text::{self, quoted};

/// Kind of the element `id`, or `None` when absent or dangling.
pub(super) fn kind_of(diagram: &Diagram, id: Option<ElementId>) -> Option<&ElementKind> {
    id.and_then(|i| diagram.get(i)).map(|e| &e.kind)
}

/// Cardinality written on `line`, if any.
pub(crate) fn card_of(diagram: &Diagram, line: ElementId) -> Option<Card> {
    match diagram.card_of_line(line).map(|e| &e.kind) {
        Some(ElementKind::Cardinality(cardinality)) => Some(cardinality.card),
        _ => None,
    }
}

/// Attributes directly connected to `owner`, without duplicates.
pub(crate) fn attributes_of(diagram: &Diagram, owner: ElementId) -> Vec<&Element> {
    let mut seen = BTreeSet::new();
    diagram
        .neighbors(owner)
        .into_iter()
        .filter(|n| seen.insert(*n))
        .filter_map(|n| diagram.get(n))
        .filter(|e| matches!(e.kind, ElementKind::Attribute(_)))
        .collect()
}

/// Attributes nested under the composite attribute `attr`, excluding its owner `parent`, which is also a neighbor.
pub(crate) fn sub_attributes(
    diagram: &Diagram,
    attr: ElementId,
    parent: ElementId,
) -> Vec<&Element> {
    attributes_of(diagram, attr)
        .into_iter()
        .filter(|e| e.id != parent)
        .collect()
}

/// True when `element_id` is connected to a specialization or union triangle and is not its general entity.
pub(crate) fn is_subtype(diagram: &Diagram, element_id: ElementId) -> bool {
    diagram.neighbors(element_id).into_iter().any(|n| {
        matches!(
            kind_of(diagram, Some(n)),
            Some(ElementKind::Specialization(_) | ElementKind::Union(_))
        ) && diagram.triangle_general(n) != Some(element_id)
    })
}

/// Quoted names of `ids` joined into a localized list, for messages.
pub(super) fn names(diagram: &Diagram, ids: &[ElementId]) -> String {
    let v: Vec<String> = ids
        .iter()
        .map(|i| quoted(diagram.get(*i).map_or("", |e| e.text.as_str())))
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
        let text = text::key(name);
        if !text.is_empty() {
            groups.entry(text).or_default().push(id);
        }
    }
    let mut v: Vec<Vec<ElementId>> = groups.into_values().filter(|g| g.len() > 1).collect();
    v.sort();
    v
}
