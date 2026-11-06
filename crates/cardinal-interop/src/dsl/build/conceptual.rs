//! Builds conceptual elements: entities, relationships, specializations and attributes.

use super::*;

/// Creates entities first so later declarations can refer to them, then relationships, specializations, unions and free attributes.
///
/// Participants resolve by entity name; undeclared ones are reported with their source position.
pub(super) fn build_conceptual(b: &mut B, m: &Model) {
    let mut ids: Vec<Option<ElementId>> = Vec::new();
    for (decl, _) in &m.decls {
        let id = match decl {
            Decl::Entity {
                name,
                assoc,
                relationship_label,
                clauses,
                ..
            } => {
                let kind = if *assoc {
                    ElementKind::AssociativeEntity
                } else {
                    ElementKind::Entity
                };
                let id = edit::create(&mut b.d, kind, Point::default());
                let e = b.d.get_mut(id).unwrap();
                e.text = name.text.clone();
                e.extra.remove(cardinal_core::extra::RELATIONSHIP);
                if let Some(r) = relationship_label {
                    e.extra
                        .insert(cardinal_core::extra::RELATIONSHIP.into(), r.clone());
                }
                b.describe(id, clauses);
                b.entities.entry(name.text.clone()).or_insert(id);
                Some(id)
            }
            _ => None,
        };
        ids.push(id);
    }
    for (i, (decl, _)) in m.decls.iter().enumerate() {
        let id = match decl {
            Decl::Rel { name, clauses, .. } => {
                let id = edit::create(&mut b.d, ElementKind::Relationship, Point::default());
                b.d.get_mut(id).unwrap().text = name.text.clone();
                b.describe(id, clauses);
                Some(id)
            }
            Decl::Tri {
                union,
                total,
                exclusive,
                label,
                clauses,
                ..
            } => {
                let sp = Specialization {
                    total: *total,
                    exclusive: *exclusive,
                    general: None,
                    direction: 0,
                };
                let kind = if *union {
                    ElementKind::Union(sp)
                } else {
                    ElementKind::Specialization(sp)
                };
                let id = edit::create(&mut b.d, kind, Point::default());
                b.d.get_mut(id).unwrap().text = label.clone().unwrap_or_default();
                b.describe(id, clauses);
                Some(id)
            }
            _ => continue,
        };
        ids[i] = id;
    }
    for (i, (decl, _)) in m.decls.iter().enumerate() {
        match decl {
            Decl::Entity {
                assoc, legs, attrs, ..
            } => {
                let Some(id) = ids[i] else { continue };
                if *assoc {
                    for leg in legs {
                        let Some(e) = b.entity(&leg.entity) else {
                            continue;
                        };
                        let l = add_line(&mut b.d, e, id, true);
                        let c = add_card(&mut b.d, l, leg.card, false);
                        b.set_card(c, leg.card, leg.role.as_deref().unwrap_or(""));
                    }
                }
                for a in attrs {
                    attach(b, Some(id), a);
                }
            }
            Decl::Rel { legs, attrs, .. } => {
                let Some(id) = ids[i] else { continue };
                for leg in legs {
                    let Some(e) = b.entity(&leg.entity) else {
                        continue;
                    };
                    match edit::connect_conceptual(&mut b.d, e, id) {
                        Ok(made) => {
                            if let Some(&c) = made.get(1) {
                                b.set_card(c, leg.card, leg.role.as_deref().unwrap_or(""));
                            }
                        }
                        Err(msg) => {
                            b.err(leg.entity.pos, format!("\"{}\": {msg}", leg.entity.text))
                        }
                    }
                }
                for a in attrs {
                    attach(b, Some(id), a);
                }
            }
            Decl::Tri {
                general, children, ..
            } => {
                let Some(id) = ids[i] else { continue };
                for n in general.iter().chain(children.iter()) {
                    let Some(e) = b.entity(n) else { continue };
                    if let Err(msg) = edit::connect_conceptual(&mut b.d, e, id) {
                        b.err(n.pos, format!("\"{}\": {msg}", n.text));
                    }
                }
            }
            Decl::Attr(a) => attach(b, None, a),
            _ => {}
        }
    }
}
