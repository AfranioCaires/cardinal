//! Printing of conceptual diagrams.

use std::collections::HashSet;

use super::*;
use crate::graph::{self, AttrNode};

/// Entities, relationships and unattached attributes of a conceptual diagram, in print order.
///
/// Shared with the layout matcher so keys and text agree.
// Shared with the layout matcher so keys and text agree.
pub(crate) struct ConceptualWalk<'a> {
    pub entities: Vec<(&'a Element, Vec<AttrNode<'a>>)>,
    pub relationships: Vec<(&'a Element, Vec<AttrNode<'a>>)>,
    pub orphans: Vec<AttrNode<'a>>,
}

/// Walks a conceptual diagram once: entities and relationships in element order with their attribute trees, then attributes owned by nothing.
///
/// An attribute linked to several owners appears under the first only.
pub(crate) fn walk(d: &Diagram) -> ConceptualWalk<'_> {
    let mut seen = HashSet::new();
    let mut entities = Vec::new();
    for e in d.elements.iter().filter(|e| graph::is_entity(&e.kind)) {
        let a = graph::attr_tree(d, e.id, &mut seen);
        entities.push((e, a));
    }
    let mut relationships = Vec::new();
    for e in d
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Relationship))
    {
        let a = graph::attr_tree(d, e.id, &mut seen);
        relationships.push((e, a));
    }
    let mut orphans = Vec::new();
    for e in &d.elements {
        if let ElementKind::Attribute(_) = e.kind {
            if !seen.contains(&e.id) {
                let mut s2 = seen.clone();
                let children = graph::attr_tree(d, e.id, &mut s2);
                seen = s2;
                if let ElementKind::Attribute(a) = &e.kind {
                    orphans.push(AttrNode {
                        el: e,
                        attr: a,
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
pub(super) fn conceptual(d: &Diagram) -> String {
    let mut o = String::new();
    header(&mut o, d, "conceptual");
    let w = walk(d);
    if !w.entities.is_empty() {
        o.push('\n');
    }
    for (e, attrs) in &w.entities {
        if matches!(e.kind, ElementKind::AssociativeEntity) {
            o.push_str(&format!("associative {}", name(&e.text)));
            if !graph::legs(d, e.id).is_empty() {
                o.push(' ');
                o.push_str(&legs(d, e.id));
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
    if !w.relationships.is_empty() {
        o.push('\n');
    }
    for (r, attrs) in &w.relationships {
        o.push_str(&format!("relationship {} {}", name(&r.text), legs(d, r.id)));
        clauses(&mut o, &r.notes, &r.dictionary);
        block(&mut o, attrs);
    }
    let tris: Vec<_> = graph::triangles(d).collect();
    if !tris.is_empty() {
        o.push('\n');
    }
    for (t, s, union) in tris {
        let (general, children) = graph::triangle_members(d, t.id);
        o.push_str(if union { "union" } else { "specialization" });
        if let Some(g) = general {
            o.push(' ');
            o.push_str(&name(&graph::name_of(d, g)));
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
        if !t.text.is_empty() {
            o.push_str(&format!(" label {}", name(&t.text)));
        }
        clauses(&mut o, &t.notes, &t.dictionary);
        if !children.is_empty() {
            let c: Vec<String> = children
                .iter()
                .map(|c| name(&graph::name_of(d, *c)))
                .collect();
            o.push_str(&format!(" -> {}", c.join(", ")));
        }
        o.push_str(";\n");
    }
    if !w.orphans.is_empty() {
        o.push('\n');
    }
    for a in &w.orphans {
        o.push_str("attribute ");
        let mut s = String::new();
        attr(&mut s, a, 0);
        o.push_str(&s);
    }
    accessories(&mut o, d);
    o
}
