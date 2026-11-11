//! Matches the elements of a freshly built diagram to those of an existing one, so [`crate::dsl::apply`] keeps their layout.
//!
//! Matching is by key (kind, name and, for attributes, owner path), not by position in the text.

use super::*;

/// Appends `#n` to `base`, counting repeats, so two elements with the same name get distinct keys.
fn occurrence(counts: &mut HashMap<String, usize>, base: String) -> String {
    let n = counts.entry(base.clone()).or_default();
    *n += 1;
    format!("{base}#{n}")
}

/// Assigns a stable key to every element that text can address (tables, entities, relationships, attributes by path, triangles, notes, legends).
///
/// The same key in two diagrams means "the same element"; duplicates are told apart by order of appearance.
fn keys(d: &Diagram) -> HashMap<String, ElementId> {
    let mut counts = HashMap::new();
    let mut out: HashMap<String, ElementId> = HashMap::new();
    let mut key_of: HashMap<ElementId, String> = HashMap::new();
    match d.kind {
        DiagramKind::Logical => {
            for (e, _) in graph::tables(d) {
                let k = occurrence(&mut counts, format!("T:{}", e.text));
                out.insert(k, e.id);
            }
        }
        _ => {
            let w = walk(d);
            fn attrs(
                nodes: &[graph::AttrNode],
                owner: &str,
                counts: &mut HashMap<String, usize>,
                out: &mut HashMap<String, ElementId>,
            ) {
                for a in nodes {
                    let k = occurrence(counts, format!("{owner}/A:{}", a.el.text));
                    out.insert(k.clone(), a.el.id);
                    attrs(&a.children, &k, counts, out);
                }
            }
            for (e, a) in &w.entities {
                let k = occurrence(&mut counts, format!("E:{}", e.text));
                key_of.insert(e.id, k.clone());
                out.insert(k.clone(), e.id);
                attrs(a, &k, &mut counts, &mut out);
            }
            for (e, a) in &w.relationships {
                let k = occurrence(&mut counts, format!("R:{}", e.text));
                out.insert(k.clone(), e.id);
                attrs(a, &k, &mut counts, &mut out);
            }
            attrs(&w.orphans, "", &mut counts, &mut out);
            for (t, _, union) in graph::triangles(d) {
                let g = graph::triangle_members(d, t.id)
                    .0
                    .and_then(|g| key_of.get(&g).cloned())
                    .unwrap_or_default();
                let k = occurrence(
                    &mut counts,
                    format!("{}:{g}", if union { "U" } else { "S" }),
                );
                out.insert(k, t.id);
            }
        }
    }
    for e in d.elements.iter().filter(|e| e.parent.is_none()) {
        let base = match e.kind {
            ElementKind::Text => "X".to_string(),
            ElementKind::Legend { .. } => "L".to_string(),
            _ => continue,
        };
        let k = occurrence(&mut counts, base);
        out.insert(k, e.id);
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
        for (k, nid) in keys(new) {
            if let Some(&oid) = ok.get(&k) {
                map.insert(nid, oid);
            }
        }
    }
    let mut old_parent: HashMap<ElementId, Option<ElementId>> = HashMap::new();
    for (&nid, &oid) in &map.clone() {
        let Some(o) = old.get(oid).cloned() else {
            continue;
        };
        let Some(e) = new.get_mut(nid) else { continue };
        e.bounds = o.bounds;
        e.style = o.style.clone();
        let mut extra = o.extra.clone();
        for k in [
            cardinal_core::extra::RELATIONSHIP,
            cardinal_core::extra::TITLE,
        ] {
            match e.extra.get(k) {
                Some(v) => extra.insert(k.to_string(), v.clone()),
                None => extra.remove(k),
            };
        }
        e.extra = extra;
        old_parent.insert(nid, o.parent);
        match (&mut e.kind, &o.kind) {
            (ElementKind::Attribute(a), ElementKind::Attribute(b)) => {
                a.direction = b.direction;
                a.sql = b.sql.clone();
                if !a.multivalued {
                    a.card_min = b.card_min.clone();
                    a.card_max = b.card_max.clone();
                }
            }
            (ElementKind::Specialization(a), ElementKind::Specialization(b))
            | (ElementKind::Union(a), ElementKind::Union(b)) => a.direction = b.direction,
            (ElementKind::Table(a), ElementKind::Table(b)) => {
                a.show_constraints = b.show_constraints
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
        let (na, nb) = {
            let l = new.get(nl).unwrap().line().unwrap();
            (l.a.element, l.b.element)
        };
        let (Some(na), Some(nb)) = (na, nb) else {
            continue;
        };
        let (Some(&oa), Some(&ob)) = (map.get(&na), map.get(&nb)) else {
            continue;
        };
        let found = old.elements.iter().find(|e| {
            !used.contains(&e.id)
                && e.line().is_some_and(|l| {
                    (l.a.element == Some(oa) && l.b.element == Some(ob))
                        || (l.a.element == Some(ob) && l.b.element == Some(oa))
                })
        });
        let Some(ol_el) = found else { continue };
        used.insert(ol_el.id);
        let ol = ol_el.line().unwrap().clone();
        let reversed = ol.a.element != Some(oa) || (oa == ob && false);
        map.insert(nl, ol_el.id);
        old_parent.insert(nl, ol_el.parent);
        {
            let e = new.get_mut(nl).unwrap();
            e.style = ol_el.style.clone();
            e.extra = ol_el.extra.clone();
            let l = e.line_mut().unwrap();
            let (ea, eb) = if reversed { (nb, na) } else { (na, nb) };
            *l = Line {
                a: LineEnd {
                    element: Some(ea),
                    arrow: ol.a.arrow,
                    ..Default::default()
                },
                b: LineEnd {
                    element: Some(eb),
                    arrow: ol.b.arrow,
                    ..Default::default()
                },
                ..ol.clone()
            };
        }
        let new_cards: Vec<ElementId> = new
            .elements
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Cardinality(c) if c.line == Some(nl)))
            .map(|e| e.id)
            .collect();
        let old_cards: Vec<&Element> = old
            .elements
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Cardinality(c) if c.line == Some(ol_el.id)))
            .collect();
        let mut used_cards: HashSet<ElementId> = HashSet::new();
        for nc in new_cards {
            if reversed {
                if let Some(ElementKind::Cardinality(c)) = new.get_mut(nc).map(|e| &mut e.kind) {
                    c.at_b = !c.at_b;
                }
            }
            let at_b = match new.get(nc).map(|e| &e.kind) {
                Some(ElementKind::Cardinality(c)) => c.at_b,
                _ => continue,
            };
            let pick = old_cards.iter().find(|oc| {
                !used_cards.contains(&oc.id)
                    && (new.kind != DiagramKind::Logical
                        || matches!(&oc.kind, ElementKind::Cardinality(c) if c.at_b == at_b))
            });
            let Some(oc) = pick else { continue };
            used_cards.insert(oc.id);
            map.insert(nc, oc.id);
            old_parent.insert(nc, oc.parent);
            let e = new.get_mut(nc).unwrap();
            e.bounds = oc.bounds;
            e.style = oc.style.clone();
            e.text = oc.text.clone();
            e.extra = oc.extra.clone();
            if let (ElementKind::Cardinality(c), ElementKind::Cardinality(o)) =
                (&mut e.kind, &oc.kind)
            {
                c.manual = o.manual;
            }
        }
    }
    let mut next = old
        .elements
        .iter()
        .map(|e| e.id.0)
        .max()
        .unwrap_or(0)
        .max(0)
        + 1;
    let mut fin: HashMap<ElementId, ElementId> = HashMap::new();
    let mut fresh = Vec::new();
    for e in &new.elements {
        let id = match map.get(&e.id) {
            Some(&o) => o,
            None => {
                let id = ElementId(next);
                next += 1;
                fresh.push(id);
                id
            }
        };
        fin.insert(e.id, id);
    }
    remap(new, &fin);
    let alive: HashSet<ElementId> = new.elements.iter().map(|e| e.id).collect();
    for (nid, op) in old_parent {
        let fid = fin[&nid];
        if let Some(e) = new.get_mut(fid) {
            e.parent = op.filter(|p| alive.contains(p));
        }
    }
    fresh
}

/// Rewrites element ids in `d` through `m`, including every reference to another element.
fn remap(d: &mut Diagram, m: &HashMap<ElementId, ElementId>) {
    let f = |id: Option<ElementId>| id.map(|i| m.get(&i).copied().unwrap_or(i));
    for e in d.elements.iter_mut() {
        e.id = m.get(&e.id).copied().unwrap_or(e.id);
        e.parent = f(e.parent);
        match &mut e.kind {
            ElementKind::Line(l) => {
                l.a.element = f(l.a.element);
                l.b.element = f(l.b.element);
            }
            ElementKind::Cardinality(c) => c.line = f(c.line),
            ElementKind::Specialization(s) | ElementKind::Union(s) => s.general = f(s.general),
            ElementKind::Table(t) => {
                for c in &mut t.constraints {
                    c.references = f(c.references);
                    c.line = f(c.line);
                }
            }
            _ => {}
        }
    }
}
