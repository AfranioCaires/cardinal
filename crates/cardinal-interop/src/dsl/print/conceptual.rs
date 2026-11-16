//! Printing of conceptual diagrams.

use std::collections::HashSet;

use super::*;
use crate::graph::{self, AttrNode};

/// Entities, relationships and unattached attributes of a conceptual diagram, in print order.
///
/// Shared with the layout matcher so keys and text agree.
pub(crate) struct ConceptualWalk<'a> {
    pub entities: Vec<(&'a Element, Vec<AttrNode<'a>>)>,
    pub relationships: Vec<(&'a Element, Vec<AttrNode<'a>>)>,
    pub orphans: Vec<AttrNode<'a>>,
}

/// Walks a conceptual diagram once: entities and relationships in element order with their attribute trees, then attributes owned by nothing.
///
/// An attribute linked to several owners appears under the first only.
pub(crate) fn walk(diagram: &Diagram) -> ConceptualWalk<'_> {
    let mut seen = HashSet::new();
    let mut entities = Vec::new();
    for e in diagram.elements.iter().filter(|e| e.kind.is_entity()) {
        let a = graph::attr_tree(diagram, e.id, &mut seen);
        entities.push((e, a));
    }
    let mut relationships = Vec::new();
    for e in diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Relationship))
    {
        let a = graph::attr_tree(diagram, e.id, &mut seen);
        relationships.push((e, a));
    }
    let mut orphans = Vec::new();
    for e in &diagram.elements {
        if let ElementKind::Attribute(_) = e.kind {
            if !seen.contains(&e.id) {
                let mut s2 = seen.clone();
                let children = graph::attr_tree(diagram, e.id, &mut s2);
                seen = s2;
                if let ElementKind::Attribute(attribute) = &e.kind {
                    orphans.push(AttrNode {
                        el: e,
                        attr: attribute,
                        children,
                    });
                }
            }
        }
    }
    ConceptualWalk {
        entities,
        relationships,
        orphans,
    }
}

/// Prints a conceptual diagram.
pub(super) fn conceptual(diagram: &Diagram) -> String {
    let mut o = String::new();
    header(&mut o, diagram, "conceptual");
    let conceptual_walk = walk(diagram);
    if !conceptual_walk.entities.is_empty() {
        o.push('\n');
    }
    for (e, attrs) in &conceptual_walk.entities {
        if matches!(e.kind, ElementKind::AssociativeEntity) {
            o.push_str(&format!("associative {}", name(&e.text)));
            if !graph::legs(diagram, e.id).is_empty() {
                o.push(' ');
                o.push_str(&legs(diagram, e.id));
            }
            if let Some(r) = e
                .extra
                .get(cardinal_core::extra::RELATIONSHIP)
                .filter(|r| !r.is_empty())
            {
                o.push_str(&format!(" relationship {}", name(r)));
            }
        } else {
            o.push_str(&format!("entity {}", name(&e.text)));
        }
        clauses(&mut o, &e.notes, &e.dictionary);
        block(&mut o, attrs);
    }
    if !conceptual_walk.relationships.is_empty() {
        o.push('\n');
    }
    for (r, attrs) in &conceptual_walk.relationships {
        o.push_str(&format!(
            "relationship {} {}",
            name(&r.text),
            legs(diagram, r.id)
        ));
        clauses(&mut o, &r.notes, &r.dictionary);
        block(&mut o, attrs);
    }
    let tris: Vec<_> = graph::triangles(diagram).collect();
    if !tris.is_empty() {
        o.push('\n');
    }
    for (element, s, union) in tris {
        let (general, children) = graph::triangle_members(diagram, element.id);
        o.push_str(if union { "union" } else { "specialization" });
        if let Some(element_id) = general {
            o.push(' ');
            o.push_str(&name(&graph::name_of(diagram, element_id)));
        }
        o.push_str(&format!(
            " ({}, {})",
            if s.total { "total" } else { "partial" },
            if s.exclusive {
                "exclusive"
            } else {
                "overlapping"
            }
        ));
        if !element.text.is_empty() {
            o.push_str(&format!(" label {}", name(&element.text)));
        }
        clauses(&mut o, &element.notes, &element.dictionary);
        if !children.is_empty() {
            let c: Vec<String> = children
                .iter()
                .map(|c| name(&graph::name_of(diagram, *c)))
                .collect();
            o.push_str(&format!(" -> {}", c.join(", ")));
        }
        o.push_str(";\n");
    }
    if !conceptual_walk.orphans.is_empty() {
        o.push('\n');
    }
    for a in &conceptual_walk.orphans {
        o.push_str("attribute ");
        let mut text = String::new();
        attr(&mut text, a, 0);
        o.push_str(&text);
    }
    accessories(&mut o, diagram);
    o
}
