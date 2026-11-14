//! Conceptual rules: identifiers, relationship arity and cardinalities, duplicate names, attribute structure and specializations, plus the name rules (empty and reserved) for entities and relationships. [`conceptual`] is one pass over the elements that pushes findings through `Ctx::push`.

use super::helpers::*;
use super::*;

/// Runs every conceptual rule over `cx.d`. Does nothing for diagrams without conceptual elements.
pub(super) fn conceptual(cx: &mut Ctx) {
    let d = cx.d;
    use ElementKind as K;
    let entities = d.elements.iter().filter(|e| e.kind.is_entity()).count();

    for e in &d.elements {
        let name = quoted(&e.text);
        match &e.kind {
            K::Entity | K::AssociativeEntity => {
                let what = if matches!(e.kind, K::Entity) {
                    tr!("analysis.findings.kind_entity")
                } else {
                    tr!("analysis.findings.kind_associative")
                };
                let blank = e.text.trim().is_empty();
                if blank {
                    cx.push(
                        RuleId::EmptyName,
                        vec![e.id],
                        tr!("analysis.findings.empty_name_entity", what = what),
                    );
                }
                if !blank && text::is_reserved(&e.text) {
                    cx.push(
                        RuleId::ReservedWord,
                        vec![e.id],
                        tr!(
                            "analysis.findings.reserved_entity",
                            what = what,
                            name = name
                        ),
                    );
                }
                let attrs = attributes_of(d, e.id);
                let ids: Vec<&Element> = attrs
                    .iter()
                    .copied()
                    .filter(|a| matches!(&a.kind, K::Attribute(x) if x.identifier))
                    .collect();
                if matches!(e.kind, K::Entity) && ids.is_empty() && !is_subtype(d, e.id) {
                    cx.push_fix(
                        RuleId::EntityWithoutIdentifier,
                        vec![e.id],
                        tr!("analysis.findings.no_identifier", name = name),
                        Some(Fix::AddIdentifier),
                    );
                }
                let linked = d.neighbors(e.id).into_iter().any(|n| {
                    matches!(
                        kind_of(d, Some(n)),
                        Some(
                            K::Relationship
                                | K::AssociativeEntity
                                | K::Specialization(_)
                                | K::Union(_)
                        )
                    )
                });
                if matches!(e.kind, K::Entity) && !linked && entities > 1 {
                    cx.push(
                        RuleId::LooseEntity,
                        vec![e.id],
                        tr!("analysis.findings.loose_entity", name = name),
                    );
                }
                let composite_id = ids
                    .iter()
                    .any(|a| !sub_attributes(d, a.id, e.id).is_empty());
                if ids.len() > 1 || composite_id {
                    let mut els = vec![e.id];
                    els.extend(ids.iter().map(|a| a.id));
                    let detail = if ids.len() > 1 {
                        tr!(
                            "analysis.findings.composite_formed_by",
                            names = names(d, &els[1..])
                        )
                    } else {
                        tr!(
                            "analysis.findings.composite_attribute",
                            names = names(d, &els[1..])
                        )
                    };
                    cx.push(
                        RuleId::CompositeIdentifier,
                        els,
                        tr!(
                            "analysis.findings.composite_identifier",
                            name = name,
                            detail = detail
                        ),
                    );
                }
                if matches!(e.kind, K::AssociativeEntity) {
                    let n = d.legs(e.id).len();
                    if n < 2 {
                        cx.push(
                            RuleId::RelationshipFewLinks,
                            vec![e.id],
                            tr!(
                                "analysis.findings.associative_few_links",
                                name = name,
                                count = n
                            ),
                        );
                    }
                }
            }
            K::Relationship => {
                let blank = e.text.trim().is_empty();
                if blank {
                    cx.push(
                        RuleId::EmptyName,
                        vec![e.id],
                        tr!("analysis.findings.empty_name_relationship").into(),
                    );
                }
                if !blank && text::is_reserved(&e.text) {
                    cx.push(
                        RuleId::ReservedWord,
                        vec![e.id],
                        tr!("analysis.findings.reserved_relationship", name = name),
                    );
                }
                let lg = d.legs(e.id);
                if lg.len() < 2 {
                    cx.push(
                        RuleId::RelationshipFewLinks,
                        vec![e.id],
                        tr!(
                            "analysis.findings.relationship_few_links",
                            name = name,
                            count = lg.len()
                        ),
                    );
                }
                let has_attrs = !attributes_of(d, e.id).is_empty();
                if lg.len() == 2 {
                    let (c1, c2) = (lg[0].card, lg[1].card);
                    let ents = names(d, &[lg[0].entity, lg[1].entity]);
                    if has_attrs && c1.is_some_and(Card::is_many) && c2.is_some_and(Card::is_many) {
                        let mut els = vec![e.id];
                        els.extend(attributes_of(d, e.id).iter().map(|a| a.id));
                        cx.push(
                            RuleId::ManyToManyWithAttributes,
                            els,
                            tr!(
                                "analysis.findings.many_to_many_attributes",
                                name = name,
                                entities = ents
                            ),
                        );
                    }
                    if c1 == Some(Card::ZeroOne) && c2 == Some(Card::ZeroOne) {
                        cx.push(
                            RuleId::OneToOneBothOptional,
                            vec![e.id, lg[0].line, lg[1].line],
                            tr!(
                                "analysis.findings.one_to_one_optional",
                                name = name,
                                entities = ents
                            ),
                        );
                    }
                }
            }
            K::Attribute(a) => {
                let blank = e.text.trim().is_empty();
                if blank {
                    cx.push(
                        RuleId::EmptyName,
                        vec![e.id],
                        tr!("analysis.findings.empty_name_attribute").into(),
                    );
                }
                if !blank && text::is_reserved(&e.text) {
                    cx.push(
                        RuleId::ReservedWord,
                        vec![e.id],
                        tr!("analysis.findings.reserved_attribute", name = name),
                    );
                }
                if a.is_multivalued() {
                    cx.push(
                        RuleId::MultivaluedAttribute,
                        vec![e.id],
                        tr!("analysis.findings.multivalued", name = name),
                    );
                }
            }
            K::Specialization(_) | K::Union(_) => {
                let what = if matches!(e.kind, K::Union(_)) {
                    tr!("analysis.findings.kind_union")
                } else {
                    tr!("analysis.findings.kind_specialization")
                };
                match d.triangle_general(e.id) {
                    None => cx.push(
                        RuleId::SpecializationWithoutGeneral,
                        vec![e.id],
                        tr!("analysis.findings.no_general", what = what, id = e.id.0),
                    ),
                    Some(g) => {
                        let subs = d
                            .neighbors(e.id)
                            .into_iter()
                            .filter(|n| {
                                *n != g && kind_of(d, Some(*n)).is_some_and(ElementKind::is_entity)
                            })
                            .count();
                        if subs < 1 {
                            let gname = names(d, &[g]);
                            cx.push(
                                RuleId::SpecializationWithoutSubtypes,
                                vec![e.id, g],
                                tr!(
                                    "analysis.findings.no_subtypes",
                                    what = what,
                                    general = gname
                                ),
                            );
                        }
                    }
                }
            }
            K::Line(l) => {
                let (ka, kb) = (kind_of(d, l.a.element), kind_of(d, l.b.element));
                let (Some(ka), Some(kb)) = (ka, kb) else {
                    continue;
                };
                let (a, b) = (
                    l.a.element.unwrap_or_default(),
                    l.b.element.unwrap_or_default(),
                );
                if matches!(ka, K::Relationship) && matches!(kb, K::Relationship) {
                    cx.push(
                        RuleId::RelationshipToRelationship,
                        vec![e.id, a, b],
                        tr!(
                            "analysis.findings.relationship_to_relationship",
                            names = names(d, &[a, b])
                        ),
                    );
                    continue;
                }
                let rel_like = |k: &K| matches!(k, K::Relationship | K::AssociativeEntity);
                let leg = (rel_like(ka) && kb.is_entity()) || (rel_like(kb) && ka.is_entity());
                if leg && card_of(d, e.id).is_none() {
                    cx.push(
                        RuleId::LinkWithoutCardinality,
                        vec![e.id, a, b],
                        tr!(
                            "analysis.findings.no_cardinality",
                            names = names(d, &[a, b])
                        ),
                    );
                }
            }
            _ => {}
        }
    }

    if cx.on(RuleId::LooseAttribute) {
        let mut done = BTreeSet::new();
        for e in d
            .elements
            .iter()
            .filter(|e| matches!(e.kind, K::Attribute(_)))
        {
            if done.contains(&e.id) {
                continue;
            }
            let mut comp = vec![e.id];
            let mut owned = false;
            let mut i = 0;
            done.insert(e.id);
            while i < comp.len() {
                for n in d.neighbors(comp[i]) {
                    match kind_of(d, Some(n)) {
                        Some(K::Attribute(_)) => {
                            if done.insert(n) {
                                comp.push(n);
                            }
                        }
                        Some(_) => owned = true,
                        None => {}
                    }
                }
                i += 1;
            }
            if !owned {
                comp.sort();
                let msg = if comp.len() == 1 {
                    tr!("analysis.findings.loose_one", names = names(d, &comp))
                } else {
                    tr!("analysis.findings.loose_many", names = names(d, &comp))
                };
                cx.push(RuleId::LooseAttribute, comp, msg);
            }
        }
    }

    for g in duplicates(
        d.elements
            .iter()
            .filter(|e| e.kind.is_entity())
            .map(|e| (e.id, e.text.as_str())),
    ) {
        cx.push(
            RuleId::DuplicateEntityName,
            g.clone(),
            tr!("analysis.findings.duplicate_entities", names = names(d, &g)),
        );
    }
    for g in duplicates(
        d.elements
            .iter()
            .filter(|e| matches!(e.kind, K::Relationship))
            .map(|e| (e.id, e.text.as_str())),
    ) {
        cx.push(
            RuleId::DuplicateRelationshipName,
            g.clone(),
            tr!(
                "analysis.findings.duplicate_relationships",
                count = g.len(),
                name = names(d, &g[..1])
            ),
        );
    }
    if cx.on(RuleId::DuplicateAttributeName) {
        for owner in d
            .elements
            .iter()
            .filter(|e| e.kind.is_entity() || matches!(e.kind, K::Relationship | K::Attribute(_)))
        {
            let attrs = attributes_of(d, owner.id);
            let attrs: Vec<&Element> = if matches!(owner.kind, K::Attribute(_)) {
                let up: Vec<ElementId> = d
                    .neighbors(owner.id)
                    .into_iter()
                    .filter(|n| !matches!(kind_of(d, Some(*n)), Some(K::Attribute(_))))
                    .collect();
                if up.is_empty() {
                    continue;
                }
                attrs
            } else {
                attrs
            };
            for g in duplicates(attrs.iter().map(|a| (a.id, a.text.as_str()))) {
                cx.push(
                    RuleId::DuplicateAttributeName,
                    g.clone(),
                    tr!(
                        "analysis.findings.duplicate_attributes",
                        owner = quoted(&owner.text),
                        name = names(d, &g[..1])
                    ),
                );
            }
        }
    }
}
