//! Dictionary content for conceptual diagrams: entities with their attributes, relationships with
//! participants, and specialization or union triangles.

use std::collections::HashSet;

use cardinal_core::*;
use cardinal_i18n::tr;

use super::{Grid, Part, Section};
use crate::graph::{self, AttrNode};

/// Appends one grid row per attribute, depth first. Composite children are named by their dotted path.
fn attr_rows(nodes: &[AttrNode], prefix: &str, rows: &mut Vec<Vec<String>>) {
    for a in nodes {
        let path = if prefix.is_empty() {
            a.el.text.clone()
        } else {
            format!("{prefix}.{}", a.el.text)
        };
        let mut c = Vec::new();
        if a.attr.identifier {
            c.push(tr!("interop.dict.identifier").to_string());
        }
        if a.attr.optional {
            c.push(tr!("interop.dict.optional").into());
        }
        if a.attr.multivalued {
            c.push(tr!(
                "interop.dict.multivalued",
                min = a.attr.card_min.trim(),
                max = a.attr.card_max.trim()
            ));
        }
        if a.is_composite() {
            c.push(tr!("interop.dict.composite").into());
        }
        rows.push(vec![
            path.clone(),
            a.attr.data_type.trim().to_string(),
            c.join(", "),
            graph::describe(&a.el.dictionary, &a.el.notes),
        ]);
        attr_rows(&a.children, &path, rows);
    }
}

/// Grid of attributes with type, traits and description, or `None` when there are none.
fn attr_grid(nodes: &[AttrNode]) -> Option<Grid> {
    if nodes.is_empty() {
        return None;
    }
    let mut rows = Vec::new();
    attr_rows(nodes, "", &mut rows);
    Some(Grid {
        headers: vec![
            tr!("interop.dict.col_attribute"),
            tr!("interop.dict.col_type"),
            tr!("interop.dict.col_traits"),
            tr!("interop.dict.col_description"),
        ],
        rows,
    })
}

/// Participant text such as `Cliente 1..N (role)`, using the cardinality label.
fn leg_text(d: &Diagram, l: &graph::Leg) -> String {
    let mut s = format!("{} {}", graph::name_of(d, l.entity), l.card.label());
    if !l.role.is_empty() {
        s.push_str(&tr!("interop.dict.role", role = l.role));
    }
    s
}

/// Builds the entities, relationships and (when present) specializations parts.
///
/// Attributes shared by two owners are listed under the first, as in [`graph::attr_tree`].
pub(super) fn build_conceptual(d: &Diagram) -> Vec<Part> {
    let mut seen = HashSet::new();
    let mut entities = Vec::new();
    for e in d.elements.iter().filter(|e| graph::is_entity(&e.kind)) {
        let attrs = graph::attr_tree(d, e.id, &mut seen);
        let assoc = matches!(e.kind, ElementKind::AssociativeEntity);
        let mut facts = Vec::new();
        if assoc {
            let legs: Vec<String> = graph::legs(d, e.id)
                .iter()
                .map(|l| leg_text(d, l))
                .collect();
            if !legs.is_empty() {
                facts.push((tr!("interop.dict.relates").to_string(), legs.join("; ")));
            }
            if let Some(r) = e
                .extra
                .get(cardinal_core::extra::RELATIONSHIP)
                .filter(|r| !r.trim().is_empty())
            {
                facts.push((tr!("interop.dict.inner_relationship").into(), r.clone()));
            }
        }
        for (t, _, union) in graph::triangles(d) {
            let (g, children) = graph::triangle_members(d, t.id);
            if children.contains(&e.id) {
                if let Some(g) = g {
                    facts.push((
                        if union {
                            tr!("interop.dict.joins_in")
                        } else {
                            tr!("interop.dict.specializes")
                        }
                        .to_string(),
                        graph::name_of(d, g),
                    ));
                }
            }
        }
        entities.push(Section {
            title: e.text.clone(),
            tag: assoc.then(|| tr!("interop.dict.associative_entity").to_string()),
            desc: graph::describe(&e.dictionary, &e.notes),
            facts,
            grid: attr_grid(&attrs),
            bullets: Vec::new(),
            bullets_title: "",
        });
    }
    let mut rels = Vec::new();
    for r in d
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Relationship))
    {
        let attrs = graph::attr_tree(d, r.id, &mut seen);
        let legs = graph::legs(d, r.id);
        rels.push(Section {
            title: if r.text.trim().is_empty() {
                tr!("interop.dict.unnamed").into()
            } else {
                r.text.clone()
            },
            tag: Some(match legs.len() {
                2 if legs[0].entity == legs[1].entity => {
                    tr!("interop.dict.self_relationship").to_string()
                }
                2 => tr!("interop.dict.binary").into(),
                n => tr!("interop.dict.n_ary", n = n),
            }),
            desc: graph::describe(&r.dictionary, &r.notes),
            facts: Vec::new(),
            grid: attr_grid(&attrs),
            bullets: legs.iter().map(|l| leg_text(d, l)).collect(),
            bullets_title: tr!("interop.dict.participants"),
        });
    }
    let mut tri = Vec::new();
    for (t, s, union) in graph::triangles(d) {
        let (g, children) = graph::triangle_members(d, t.id);
        let gname = g
            .map(|g| graph::name_of(d, g))
            .unwrap_or_else(|| tr!("interop.dict.no_generic_entity").into());
        tri.push(Section {
            title: if union {
                tr!("interop.dict.union_of", name = gname)
            } else {
                tr!("interop.dict.specialization_of", name = gname)
            },
            tag: Some(format!(
                "{}, {}",
                if s.total {
                    tr!("interop.dict.total")
                } else {
                    tr!("interop.dict.partial")
                },
                if s.exclusive {
                    tr!("interop.dict.exclusive")
                } else {
                    tr!("interop.dict.shared")
                }
            )),
            desc: graph::describe(&t.dictionary, &t.notes),
            facts: Vec::new(),
            grid: None,
            bullets: children.iter().map(|c| graph::name_of(d, *c)).collect(),
            bullets_title: if union {
                tr!("interop.dict.united_entities")
            } else {
                tr!("interop.dict.specialized_entities")
            },
        });
    }
    let mut parts = vec![
        Part {
            title: tr!("interop.dict.entities"),
            sections: entities,
        },
        Part {
            title: tr!("interop.dict.relationships"),
            sections: rels,
        },
    ];
    if !tri.is_empty() {
        parts.push(Part {
            title: tr!("interop.dict.specializations_unions"),
            sections: tri,
        });
    }
    parts
}
