//! Whole-selection operations: moving, closing over dependents and cloning.

use std::collections::HashSet;

use crate::model::*;

/// Moves `ids` by `(dx, dy)`, with their children and everything they hold.
///
/// A line moves wholesale when it is selected or both of its ends are. A line with
/// one moved end follows only that end and drags the adjacent bend along so an
/// orthogonal segment stays orthogonal. Cardinality labels move only when manually
/// placed, because the others follow their line.
pub fn move_elements(d: &mut Diagram, ids: &[ElementId], dx: f32, dy: f32) {
    let mut set: HashSet<ElementId> = ids.iter().copied().collect();
    set.extend(d.held_by(ids));
    for e in &d.elements {
        if e.parent.is_some_and(|p| set.contains(&p)) {
            set.insert(e.id);
        }
    }
    let lines_whole: HashSet<ElementId> = d
        .elements
        .iter()
        .filter_map(|e| {
            let l = e.line()?;
            let ends = [l.a.element, l.b.element];
            (set.contains(&e.id) || ends.iter().all(|x| x.is_some_and(|x| set.contains(&x))))
                .then_some(e.id)
        })
        .collect();
    for e in d.elements.iter_mut() {
        match &mut e.kind {
            ElementKind::Line(l) => {
                if lines_whole.contains(&e.id) {
                    for p in &mut l.points {
                        *p = p.offset(dx, dy);
                    }
                    continue;
                }
                let n = l.points.len();
                if n < 2 {
                    continue;
                }
                for (end, near, el) in [(0usize, 1usize, l.a.element), (n - 1, n - 2, l.b.element)]
                {
                    if !el.is_some_and(|x| set.contains(&x)) {
                        continue;
                    }
                    let old = l.points[end];
                    l.points[end] = old.offset(dx, dy);
                    if n > 2 && near != end && near != 0 && near != n - 1 {
                        let b = l.points[near];
                        if (b.y - old.y).abs() < 0.5 {
                            l.points[near].y += dy;
                            continue;
                        }
                        if (b.x - old.x).abs() < 0.5 {
                            l.points[near].x += dx;
                        }
                    }
                }
            }
            ElementKind::Cardinality(c) => {
                if c.manual && c.line.is_some_and(|l| lines_whole.contains(&l))
                    || set.contains(&e.id)
                {
                    e.bounds = e.bounds.translate(dx, dy);
                }
            }
            _ => {
                if set.contains(&e.id) {
                    e.bounds = e.bounds.translate(dx, dy);
                }
            }
        }
    }
}

/// Expands `ids` to everything that must travel with them (copy, delete preview).
///
/// Adds children, held elements, lines whose both ends are inside, then the cardinality labels of
/// those lines. The result is in diagram paint order.
pub fn closure(d: &Diagram, ids: &[ElementId]) -> Vec<ElementId> {
    let mut set: HashSet<ElementId> = ids.iter().copied().collect();
    set.extend(d.held_by(ids));
    for e in &d.elements {
        if e.parent.is_some_and(|p| set.contains(&p)) {
            set.insert(e.id);
        }
    }
    for e in &d.elements {
        if let Some(l) = e.line() {
            if [l.a.element, l.b.element]
                .iter()
                .all(|x| x.is_some_and(|x| set.contains(&x)))
            {
                set.insert(e.id);
            }
        }
    }
    for e in &d.elements {
        if let ElementKind::Cardinality(c) = &e.kind {
            if c.line.is_some_and(|l| set.contains(&l)) {
                set.insert(e.id);
            }
        }
    }
    d.elements
        .iter()
        .filter(|e| set.contains(&e.id))
        .map(|e| e.id)
        .collect()
}

/// Duplicates `src` with fresh ids `next`, `next + 1`, ... in order, shifted by `(dx, dy)`.
///
/// References between cloned elements are remapped. Line ends, parents and
/// labels that pointed outside the set become `None`; foreign-key targets outside
/// the set are kept so a copied table still points at its original parent.
pub fn clone_remapped(src: &[Element], next: u32, dx: f32, dy: f32) -> Vec<Element> {
    let map: std::collections::HashMap<ElementId, ElementId> = src
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id, ElementId(next + i as u32)))
        .collect();
    let m = |id: Option<ElementId>| id.and_then(|i| map.get(&i).copied());
    src.iter()
        .map(|e| {
            let mut e = e.clone();
            e.id = map[&e.id];
            e.parent = m(e.parent);
            e.owner = m(e.owner);
            e.bounds = e.bounds.translate(dx, dy);
            match &mut e.kind {
                ElementKind::Line(l) => {
                    l.a.element = m(l.a.element);
                    l.b.element = m(l.b.element);
                    for p in &mut l.points {
                        *p = p.offset(dx, dy);
                    }
                }
                ElementKind::Cardinality(c) => c.line = m(c.line),
                ElementKind::Specialization(s) | ElementKind::Union(s) => s.general = m(s.general),
                ElementKind::Table(t) => {
                    for c in &mut t.constraints {
                        c.references =
                            m(c.references).or(c.references.filter(|r| !map.contains_key(r)));
                        c.line = m(c.line);
                    }
                }
                _ => {}
            }
            e
        })
        .collect()
}
