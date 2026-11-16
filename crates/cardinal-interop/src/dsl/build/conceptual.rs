//! Builds conceptual elements: entities, relationships, specializations and attributes.

use super::*;

/// Creates entities first so later declarations can refer to them, then relationships, specializations, unions and free attributes.
///
/// Participants resolve by entity name; undeclared ones are reported with their source position.
pub(super) fn build_conceptual(builder: &mut B, model: &Model) {
    let mut ids: Vec<Option<ElementId>> = Vec::new();
    for (decl, _) in &model.decls {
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
                let id = edit::create(&mut builder.diagram, kind, Point::default());
                if let Some(element) = builder.diagram.get_mut(id) {
                    element.text = name.text.clone();
                    element.extra.remove(cardinal_core::extra::RELATIONSHIP);
                    if let Some(text) = relationship_label {
                        element
                            .extra
                            .insert(cardinal_core::extra::RELATIONSHIP.into(), text.clone());
                    }
                }
                builder.describe(id, clauses);
                builder.entities.entry(name.text.clone()).or_insert(id);
                Some(id)
            }
            _ => None,
        };
        ids.push(id);
    }
    for (i, (decl, _)) in model.decls.iter().enumerate() {
        let id = match decl {
            Decl::Rel { name, clauses, .. } => {
                let id = edit::create(
                    &mut builder.diagram,
                    ElementKind::Relationship,
                    Point::default(),
                );
                if let Some(element) = builder.diagram.get_mut(id) {
                    element.text = name.text.clone();
                }
                builder.describe(id, clauses);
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
                let id = edit::create(&mut builder.diagram, kind, Point::default());
                if let Some(element) = builder.diagram.get_mut(id) {
                    element.text = label.clone().unwrap_or_default();
                }
                builder.describe(id, clauses);
                Some(id)
            }
            _ => continue,
        };
        ids[i] = id;
    }
    for (i, (decl, _)) in model.decls.iter().enumerate() {
        match decl {
            Decl::Entity {
                assoc, legs, attrs, ..
            } => {
                let Some(id) = ids[i] else { continue };
                if *assoc {
                    for leg in legs {
                        let Some(entity) = builder.entity(&leg.entity) else {
                            continue;
                        };
                        let line = add_line(&mut builder.diagram, entity, id, true);
                        let element_id = add_card(&mut builder.diagram, line, leg.card, false);
                        builder.set_card(element_id, leg.card, leg.role.as_deref().unwrap_or(""));
                    }
                }
                for attribute in attrs {
                    attach(builder, Some(id), attribute);
                }
            }
            Decl::Rel { legs, attrs, .. } => {
                let Some(id) = ids[i] else { continue };
                for leg in legs {
                    let Some(entity) = builder.entity(&leg.entity) else {
                        continue;
                    };
                    match edit::connect_conceptual(&mut builder.diagram, entity, id) {
                        Ok(made) => {
                            if let Some(&card) = made.get(1) {
                                builder.set_card(card, leg.card, leg.role.as_deref().unwrap_or(""));
                            }
                        }
                        Err(msg) => {
                            builder.err(leg.entity.pos, format!("\"{}\": {msg}", leg.entity.text))
                        }
                    }
                }
                for attribute in attrs {
                    attach(builder, Some(id), attribute);
                }
            }
            Decl::Tri {
                general, children, ..
            } => {
                let Some(id) = ids[i] else { continue };
                for name in general.iter().chain(children.iter()) {
                    let Some(element_id) = builder.entity(name) else {
                        continue;
                    };
                    if let Err(msg) = edit::connect_conceptual(&mut builder.diagram, element_id, id)
                    {
                        builder.err(name.pos, format!("\"{}\": {msg}", name.text));
                    }
                }
            }
            Decl::Attr(attribute) => attach(builder, None, attribute),
            _ => {}
        }
    }
}
