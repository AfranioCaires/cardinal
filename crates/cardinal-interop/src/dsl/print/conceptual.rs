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
    for entity in diagram.elements.iter().filter(|e| e.kind.is_entity()) {
        let attributes = graph::attr_tree(diagram, entity.id, &mut seen);
        entities.push((entity, attributes));
    }
    let mut relationships = Vec::new();
    for relationship in diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Relationship))
    {
        let attributes = graph::attr_tree(diagram, relationship.id, &mut seen);
        relationships.push((relationship, attributes));
    }
    let mut orphans = Vec::new();
    for element in &diagram.elements {
        if let ElementKind::Attribute(_) = element.kind {
            if !seen.contains(&element.id) {
                let mut s2 = seen.clone();
                let children = graph::attr_tree(diagram, element.id, &mut s2);
                seen = s2;
                if let ElementKind::Attribute(attribute) = &element.kind {
                    orphans.push(AttrNode {
                        el: element,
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
    let mut out = String::new();
    header(&mut out, diagram, "conceptual");
    let conceptual_walk = walk(diagram);
    if !conceptual_walk.entities.is_empty() {
        out.push('\n');
    }
    for (entity, attrs) in &conceptual_walk.entities {
        if matches!(entity.kind, ElementKind::AssociativeEntity) {
            out.push_str(&format!("associative {}", name(&entity.text)));
            if !graph::legs(diagram, entity.id).is_empty() {
                out.push(' ');
                out.push_str(&legs(diagram, entity.id));
            }
            if let Some(relationship) = entity
                .extra
                .get(cardinal_core::extra::RELATIONSHIP)
                .filter(|r| !r.is_empty())
            {
                out.push_str(&format!(" relationship {}", name(relationship)));
            }
        } else {
            out.push_str(&format!("entity {}", name(&entity.text)));
        }
        clauses(&mut out, &entity.notes, &entity.dictionary);
        block(&mut out, attrs);
    }
    if !conceptual_walk.relationships.is_empty() {
        out.push('\n');
    }
    for (relationship, attrs) in &conceptual_walk.relationships {
        out.push_str(&format!(
            "relationship {} {}",
            name(&relationship.text),
            legs(diagram, relationship.id)
        ));
        clauses(&mut out, &relationship.notes, &relationship.dictionary);
        block(&mut out, attrs);
    }
    let tris: Vec<_> = graph::triangles(diagram).collect();
    if !tris.is_empty() {
        out.push('\n');
    }
    for (element, specialization, union) in tris {
        let (general, children) = graph::triangle_members(diagram, element.id);
        out.push_str(if union { "union" } else { "specialization" });
        if let Some(element_id) = general {
            out.push(' ');
            out.push_str(&name(&graph::name_of(diagram, element_id)));
        }
        out.push_str(&format!(
            " ({}, {})",
            if specialization.total {
                "total"
            } else {
                "partial"
            },
            if specialization.exclusive {
                "exclusive"
            } else {
                "overlapping"
            }
        ));
        if !element.text.is_empty() {
            out.push_str(&format!(" label {}", name(&element.text)));
        }
        clauses(&mut out, &element.notes, &element.dictionary);
        if !children.is_empty() {
            let names: Vec<String> = children
                .iter()
                .map(|c| name(&graph::name_of(diagram, *c)))
                .collect();
            out.push_str(&format!(" -> {}", names.join(", ")));
        }
        out.push_str(";\n");
    }
    if !conceptual_walk.orphans.is_empty() {
        out.push('\n');
    }
    for attribute in &conceptual_walk.orphans {
        out.push_str("attribute ");
        let mut text = String::new();
        attr(&mut text, attribute, 0);
        out.push_str(&text);
    }
    accessories(&mut out, diagram);
    out
}
