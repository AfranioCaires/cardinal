//! Matches the elements of a freshly built diagram to those of an existing one, so [`crate::dsl::apply`] keeps their layout.
//!
//! Matching is by key (kind, name and, for attributes, owner path), not by position in the text.

use super::*;

/// Appends `#n` to `base`, counting repeats, so two elements with the same name get distinct keys.
fn occurrence(counts: &mut HashMap<String, usize>, base: String) -> String {
    let count = counts.entry(base.clone()).or_default();
    *count += 1;
    format!("{base}#{count}")
}

/// Assigns a stable key to every element that text can address (tables, entities, relationships, attributes by path, triangles, notes, legends).
///
/// The same key in two diagrams means "the same element"; duplicates are told apart by order of appearance.
fn keys(diagram: &Diagram) -> HashMap<String, ElementId> {
    let mut counts = HashMap::new();
    let mut out: HashMap<String, ElementId> = HashMap::new();
    let mut key_of: HashMap<ElementId, String> = HashMap::new();
    match diagram.kind {
        DiagramKind::Logical => {
            for (table, _) in graph::tables(diagram) {
                let k = occurrence(&mut counts, format!("T:{}", table.text));
                out.insert(k, table.id);
            }
        }
        _ => {
            let conceptual_walk = walk(diagram);
            fn attrs(
                nodes: &[graph::AttrNode],
                owner: &str,
                counts: &mut HashMap<String, usize>,
                out: &mut HashMap<String, ElementId>,
            ) {
                for node in nodes {
                    let k = occurrence(counts, format!("{owner}/A:{}", node.el.text));
                    out.insert(k.clone(), node.el.id);
                    attrs(&node.children, &k, counts, out);
                }
            }
            for (entity, attributes) in &conceptual_walk.entities {
                let k = occurrence(&mut counts, format!("E:{}", entity.text));
                key_of.insert(entity.id, k.clone());
                out.insert(k.clone(), entity.id);
                attrs(attributes, &k, &mut counts, &mut out);
            }
            for (relationship, attributes) in &conceptual_walk.relationships {
                let k = occurrence(&mut counts, format!("R:{}", relationship.text));
                out.insert(k.clone(), relationship.id);
                attrs(attributes, &k, &mut counts, &mut out);
            }
            attrs(&conceptual_walk.orphans, "", &mut counts, &mut out);
            for (element, _, union) in graph::triangles(diagram) {
                let general = graph::triangle_members(diagram, element.id)
                    .0
                    .and_then(|g| key_of.get(&g).cloned())
                    .unwrap_or_default();
                let k = occurrence(
                    &mut counts,
                    format!("{}:{general}", if union { "U" } else { "S" }),
                );
                out.insert(k, element.id);
            }
        }
    }
    for element in diagram.elements.iter().filter(|e| e.parent.is_none()) {
        let base = match element.kind {
            ElementKind::Text => "X".to_string(),
            ElementKind::Legend { .. } => "L".to_string(),
            _ => continue,
        };
        let text = occurrence(&mut counts, base);
        out.insert(text, element.id);
    }
    out
}

/// Copies layout from `old` into `new` for every element with the same key, and returns the ids of the elements that found no match.
///
/// Matched elements take bounds, style and extra data (except the relationship and title entries, which text controls) from the old one,
/// and adopt its id, so references held outside the diagram stay valid. Does nothing when the kinds differ.
pub(crate) fn keep_layout(new: &mut Diagram, old: &Diagram) -> Vec<ElementId> {
    let mut map: HashMap<ElementId, ElementId> = HashMap::new();
    if new.kind == old.kind {
        let ok = keys(old);
        for (text, nid) in keys(new) {
            if let Some(&oid) = ok.get(&text) {
                map.insert(nid, oid);
            }
        }
    }
    let mut old_parent: HashMap<ElementId, Option<ElementId>> = HashMap::new();
    for (&nid, &oid) in &map.clone() {
        let Some(old_element) = old.get(oid).cloned() else {
            continue;
        };
        let Some(element) = new.get_mut(nid) else {
            continue;
        };
        element.bounds = old_element.bounds;
        element.style = old_element.style.clone();
        let mut extra = old_element.extra.clone();
        for k in [
            cardinal_core::extra::RELATIONSHIP,
            cardinal_core::extra::TITLE,
        ] {
            match element.extra.get(k) {
                Some(v) => extra.insert(k.to_string(), v.clone()),
                None => extra.remove(k),
            };
        }
        element.extra = extra;
        old_parent.insert(nid, old_element.parent);
        match (&mut element.kind, &old_element.kind) {
            (ElementKind::Attribute(target), ElementKind::Attribute(source)) => {
                target.direction = source.direction;
                target.sql = source.sql.clone();
                if !target.multivalued {
                    target.card_min = source.card_min.clone();
                    target.card_max = source.card_max.clone();
                }
            }
            (ElementKind::Specialization(target), ElementKind::Specialization(source))
            | (ElementKind::Union(target), ElementKind::Union(source)) => {
                target.direction = source.direction
            }
            (ElementKind::Table(target), ElementKind::Table(source)) => {
                target.show_constraints = source.show_constraints
            }
            _ => {}
        }
    }
    let mut used: HashSet<ElementId> = HashSet::new();
    let new_lines: Vec<ElementId> = new
        .elements
        .iter()
        .filter(|e| e.line().is_some())
        .map(|e| e.id)
        .collect();
    for nl in new_lines {
        let Some((na, nb)) = new
            .get(nl)
            .and_then(|e| e.line())
            .map(|l| (l.a.element, l.line_end.element))
        else {
            continue;
        };
        let (Some(na), Some(nb)) = (na, nb) else {
            continue;
        };
        let (Some(&oa), Some(&ob)) = (map.get(&na), map.get(&nb)) else {
            continue;
        };
        let found = old.elements.iter().find_map(|element| {
            let line = element.line().filter(|_| !used.contains(&element.id))?;
            ((line.a.element == Some(oa) && line.line_end.element == Some(ob))
                || (line.a.element == Some(ob) && line.line_end.element == Some(oa)))
            .then_some((element, line.clone()))
        });
        let Some((ol_el, ol)) = found else { continue };
        used.insert(ol_el.id);
        let reversed = ol.a.element != Some(oa);
        map.insert(nl, ol_el.id);
        old_parent.insert(nl, ol_el.parent);
        if let Some(element) = new.get_mut(nl) {
            element.style = ol_el.style.clone();
            element.extra = ol_el.extra.clone();
            let (ea, eb) = if reversed { (nb, na) } else { (na, nb) };
            if let Some(line) = element.line_mut() {
                *line = Line {
                    a: LineEnd {
                        element: Some(ea),
                        arrow: ol.a.arrow,
                        ..Default::default()
                    },
                    line_end: LineEnd {
                        element: Some(eb),
                        arrow: ol.line_end.arrow,
                        ..Default::default()
                    },
                    ..ol
                };
            }
        }
        let new_cards: Vec<ElementId> = new
            .elements
            .iter()
            .filter(
                |e| matches!(&e.kind, ElementKind::Cardinality(label) if label.line == Some(nl)),
            )
            .map(|e| e.id)
            .collect();
        let old_cards: Vec<&Element> = old
            .elements
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Cardinality(label) if label.line == Some(ol_el.id)))
            .collect();
        let mut used_cards: HashSet<ElementId> = HashSet::new();
        for nc in new_cards {
            if reversed {
                if let Some(ElementKind::Cardinality(label)) = new.get_mut(nc).map(|e| &mut e.kind)
                {
                    label.at_b = !label.at_b;
                }
            }
            let at_b = match new.get(nc).map(|e| &e.kind) {
                Some(ElementKind::Cardinality(label)) => label.at_b,
                _ => continue,
            };
            let pick = old_cards.iter().find(|oc| {
                !used_cards.contains(&oc.id)
                    && (new.kind != DiagramKind::Logical
                        || matches!(&oc.kind, ElementKind::Cardinality(label) if label.at_b == at_b))
            });
            let Some(oc) = pick else { continue };
            used_cards.insert(oc.id);
            map.insert(nc, oc.id);
            old_parent.insert(nc, oc.parent);
            let Some(element) = new.get_mut(nc) else {
                continue;
            };
            element.bounds = oc.bounds;
            element.style = oc.style.clone();
            element.text = oc.text.clone();
            element.extra = oc.extra.clone();
            if let (ElementKind::Cardinality(new_label), ElementKind::Cardinality(card_label)) =
                (&mut element.kind, &oc.kind)
            {
                new_label.manual = card_label.manual;
            }
        }
    }
    let mut next = old.elements.iter().map(|e| e.id.0).max().unwrap_or(0) + 1;
    let mut fin: HashMap<ElementId, ElementId> = HashMap::new();
    let mut fresh = Vec::new();
    for element in &new.elements {
        let id = match map.get(&element.id) {
            Some(&old_id) => old_id,
            None => {
                let id = ElementId(next);
                next += 1;
                fresh.push(id);
                id
            }
        };
        fin.insert(element.id, id);
    }
    remap(new, &fin);
    let alive: HashSet<ElementId> = new.elements.iter().map(|e| e.id).collect();
    for (nid, op) in old_parent {
        let fid = fin[&nid];
        if let Some(element) = new.get_mut(fid) {
            element.parent = op.filter(|p| alive.contains(p));
        }
    }
    fresh
}

/// Rewrites element ids in `diagram` through `ids`, including every reference to another element.
fn remap(diagram: &mut Diagram, ids: &HashMap<ElementId, ElementId>) {
    let map_id = |id: Option<ElementId>| id.map(|i| ids.get(&i).copied().unwrap_or(i));
    for element in diagram.elements.iter_mut() {
        element.id = ids.get(&element.id).copied().unwrap_or(element.id);
        element.parent = map_id(element.parent);
        match &mut element.kind {
            ElementKind::Line(line) => {
                line.a.element = map_id(line.a.element);
                line.line_end.element = map_id(line.line_end.element);
            }
            ElementKind::Cardinality(label) => label.line = map_id(label.line),
            ElementKind::Specialization(specialization) | ElementKind::Union(specialization) => {
                specialization.general = map_id(specialization.general)
            }
            ElementKind::Table(table) => {
                for constraint in &mut table.constraints {
                    constraint.references = map_id(constraint.references);
                    constraint.line = map_id(constraint.line);
                }
            }
            _ => {}
        }
    }
}
