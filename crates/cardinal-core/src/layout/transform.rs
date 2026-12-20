//! Whole-selection operations: moving, closing over dependents and cloning.

use std::collections::HashSet;

use crate::model::*;

/// Moves `ids` by `(dx, dy)`, with everything they hold and the [descendants](Diagram::descendants) of all of those.
///
/// A line moves wholesale when it is selected or both of its ends are. A line with
/// one moved end follows only that end and drags the adjacent bend along so an
/// orthogonal segment stays orthogonal. Cardinality labels move only when manually
/// placed, because the others follow their line.
pub fn move_elements(diagram: &mut Diagram, ids: &[ElementId], dx: f32, dy: f32) {
    let mut moved: Vec<ElementId> = ids.to_vec();
    moved.extend(diagram.held_by(ids));
    let mut set: HashSet<ElementId> = moved.iter().copied().collect();
    set.extend(diagram.descendants(&moved));
    let lines_whole: HashSet<ElementId> = diagram
        .elements
        .iter()
        .filter_map(|element| {
            let line = element.line()?;
            let ends = [line.a.element, line.line_end.element];
            (set.contains(&element.id) || ends.iter().all(|x| x.is_some_and(|x| set.contains(&x))))
                .then_some(element.id)
        })
        .collect();
    for element in diagram.elements.iter_mut() {
        match &mut element.kind {
            ElementKind::Line(line) => {
                if lines_whole.contains(&element.id) {
                    for point in &mut line.points {
                        *point = point.offset(dx, dy);
                    }
                    continue;
                }
                let count = line.points.len();
                if count < 2 {
                    continue;
                }
                for (end, near, el) in [
                    (0usize, 1usize, line.a.element),
                    (count - 1, count - 2, line.line_end.element),
                ] {
                    if !el.is_some_and(|x| set.contains(&x)) {
                        continue;
                    }
                    let old = line.points[end];
                    line.points[end] = old.offset(dx, dy);
                    if count > 2 && near != end && near != 0 && near != count - 1 {
                        let point = line.points[near];
                        if (point.y - old.y).abs() < 0.5 {
                            line.points[near].y += dy;
                            continue;
                        }
                        if (point.x - old.x).abs() < 0.5 {
                            line.points[near].x += dx;
                        }
                    }
                }
            }
            ElementKind::Cardinality(card_label) => {
                if card_label.manual && card_label.line.is_some_and(|l| lines_whole.contains(&l))
                    || set.contains(&element.id)
                {
                    element.bounds = element.bounds.translate(dx, dy);
                }
            }
            _ => {
                if set.contains(&element.id) {
                    element.bounds = element.bounds.translate(dx, dy);
                }
            }
        }
    }
}

/// How moving `ids` with [`move_elements`] changes the drawing of the diagram.
#[derive(Debug, Default, PartialEq)]
pub struct MoveReach {
    /// Elements whose whole drawing travels with the move, unchanged in shape.
    pub carried: HashSet<ElementId>,
    /// Elements that stay but are drawn differently: lines with one moved end and their cardinality labels, and the
    /// groups fitted around moved members. A container keeps its drawing, which is painted under its members.
    pub reshaped: HashSet<ElementId>,
}

/// What moving `ids` carries along and what it reshapes. Everything else is drawn as before.
pub fn move_reach(diagram: &Diagram, ids: &[ElementId]) -> MoveReach {
    let mut moved: Vec<ElementId> = ids.to_vec();
    moved.extend(diagram.held_by(ids));
    let mut set: HashSet<ElementId> = moved.iter().copied().collect();
    set.extend(diagram.descendants(&moved));
    let mut reach = MoveReach::default();
    for element in &diagram.elements {
        if let Some(line) = element.line() {
            let ends = [line.a.element, line.line_end.element];
            let attached = ends.iter().flatten().count();
            let inside = ends.iter().flatten().filter(|id| set.contains(id)).count();
            if inside == attached && (inside > 0 || set.contains(&element.id)) {
                reach.carried.insert(element.id);
            } else if inside > 0 || set.contains(&element.id) {
                reach.reshaped.insert(element.id);
            }
        } else if !matches!(element.kind, ElementKind::Cardinality(_)) && set.contains(&element.id)
        {
            reach.carried.insert(element.id);
        }
    }
    for element in &diagram.elements {
        let ElementKind::Cardinality(card_label) = &element.kind else {
            continue;
        };
        let line = card_label.line;
        let follows = |within: &HashSet<ElementId>| line.is_some_and(|l| within.contains(&l));
        if follows(&reach.carried) && (!card_label.manual || set.contains(&element.id)) {
            reach.carried.insert(element.id);
        } else if follows(&reach.carried) || follows(&reach.reshaped) {
            reach.reshaped.insert(element.id);
        } else if set.contains(&element.id) {
            reach.carried.insert(element.id);
        }
    }
    let around: Vec<ElementId> = reach
        .carried
        .iter()
        .flat_map(|id| diagram.owner_path(*id).into_iter().skip(1))
        .filter(|id| {
            !reach.carried.contains(id)
                && diagram
                    .get(*id)
                    .is_some_and(|e| matches!(e.kind, ElementKind::Group))
        })
        .collect();
    reach.reshaped.extend(around);
    reach
}

/// Expands `ids` to everything that must travel with them (copy, delete preview).
///
/// Adds children, held elements, lines whose both ends are inside, then the cardinality labels of
/// those lines. The result is in diagram paint order.
pub fn closure(diagram: &Diagram, ids: &[ElementId]) -> Vec<ElementId> {
    let mut moved: Vec<ElementId> = ids.to_vec();
    moved.extend(diagram.held_by(ids));
    let mut set: HashSet<ElementId> = moved.iter().copied().collect();
    set.extend(diagram.descendants(&moved));
    for element in &diagram.elements {
        if let Some(line) = element.line() {
            if [line.a.element, line.line_end.element]
                .iter()
                .all(|x| x.is_some_and(|x| set.contains(&x)))
            {
                set.insert(element.id);
            }
        }
    }
    for element in &diagram.elements {
        if let ElementKind::Cardinality(card_label) = &element.kind {
            if card_label.line.is_some_and(|l| set.contains(&l)) {
                set.insert(element.id);
            }
        }
    }
    diagram
        .elements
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
    let remap = |id: Option<ElementId>| id.and_then(|i| map.get(&i).copied());
    src.iter()
        .map(|original| {
            let mut element = original.clone();
            element.id = map[&element.id];
            element.parent = remap(element.parent);
            element.owner = remap(element.owner);
            element.bounds = element.bounds.translate(dx, dy);
            match &mut element.kind {
                ElementKind::Line(line) => {
                    line.a.element = remap(line.a.element);
                    line.line_end.element = remap(line.line_end.element);
                    for point in &mut line.points {
                        *point = point.offset(dx, dy);
                    }
                }
                ElementKind::Cardinality(card_label) => card_label.line = remap(card_label.line),
                ElementKind::Specialization(specialization)
                | ElementKind::Union(specialization) => {
                    specialization.general = remap(specialization.general)
                }
                ElementKind::Table(table) => {
                    for constraint in &mut table.constraints {
                        constraint.references = remap(constraint.references)
                            .or(constraint.references.filter(|r| !map.contains_key(r)));
                        constraint.line = remap(constraint.line);
                    }
                }
                _ => {}
            }
            element
        })
        .collect()
}
