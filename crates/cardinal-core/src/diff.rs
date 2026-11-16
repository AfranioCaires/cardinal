use std::collections::{BTreeSet, HashMap};

use serde_json::Value;

use crate::{Diagram, Element, ElementId, ElementKind, Rect};

/// What differs between two versions of the same element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Aspect {
    Text,
    Moved,
    Resized,
    Style,
    /// The kind-specific content: fields of a table, the shape id, the ends or bends of a line.
    Content,
    /// Notes, dictionary entry, link, grouping, layer, lock or extras.
    Details,
}

/// One difference between a diagram `before` and a diagram `after`.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// The element exists only in `after`.
    Added(ElementId),
    /// The element exists only in `before`.
    Removed(ElementId),
    /// The element exists in both with these differences, in [`Aspect`] order.
    Changed(ElementId, Vec<Aspect>),
}

impl Change {
    pub fn id(&self) -> ElementId {
        match self {
            Change::Added(id) | Change::Removed(id) | Change::Changed(id, _) => *id,
        }
    }
}

/// Bounds closer than this many units count as unchanged, so float noise is not a move.
const EPS: f32 = 0.5;

/// The differences that turn `before` into `after`, matching elements by id: removals first, then additions
/// and changes in the order of `after`.
///
/// Lines whose route is computed are compared without their stored points, which follow the shapes they join.
pub fn diff(before: &Diagram, after: &Diagram) -> Vec<Change> {
    let old: HashMap<ElementId, &Element> = before.elements.iter().map(|e| (e.id, e)).collect();
    let new: HashMap<ElementId, &Element> = after.elements.iter().map(|e| (e.id, e)).collect();
    let mut out: Vec<Change> = before
        .elements
        .iter()
        .filter(|e| !new.contains_key(&e.id))
        .map(|e| Change::Removed(e.id))
        .collect();
    for e in &after.elements {
        let Some(was) = old.get(&e.id) else {
            out.push(Change::Added(e.id));
            continue;
        };
        let aspects = compare(was, e);
        if !aspects.is_empty() {
            out.push(Change::Changed(e.id, aspects));
        }
    }
    out
}

fn compare(a: &Element, element: &Element) -> Vec<Aspect> {
    let mut out = BTreeSet::new();
    if a.text != element.text || json(&a.rich) != json(&element.rich) {
        out.insert(Aspect::Text);
    }
    let (ra, rb) = (a.bounds, element.bounds);
    if (ra.w - rb.w).abs() > EPS || (ra.h - rb.h).abs() > EPS {
        out.insert(Aspect::Resized);
    }
    let shape = !a.kind.is_line();
    if shape && ((ra.x - rb.x).abs() > EPS || (ra.y - rb.y).abs() > EPS) {
        out.insert(Aspect::Moved);
    }
    if json(&a.style) != json(&element.style) {
        out.insert(Aspect::Style);
    }
    if content(&a.kind) != content(&element.kind) {
        out.insert(Aspect::Content);
    }
    if details(a) != details(element) {
        out.insert(Aspect::Details);
    }
    if !shape {
        out.remove(&Aspect::Resized);
    }
    out.into_iter().collect()
}

fn json<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

/// The kind as JSON, without the points of a routed line.
fn content(kind: &ElementKind) -> Value {
    match kind {
        ElementKind::Line(l) if l.smart => {
            let mut line = l.clone();
            line.points.clear();
            json(&ElementKind::Line(line))
        }
        _ => json(kind),
    }
}

/// Everything about `e` the other aspects leave out, so a field added to [`Element`] counts as a detail without
/// being listed here.
fn details(element: &Element) -> Value {
    let rest = Element {
        id: ElementId(0),
        kind: ElementKind::Entity,
        bounds: Rect::default(),
        text: String::new(),
        rich: None,
        style: Default::default(),
        ..element.clone()
    };
    json(&rest)
}

/// `current` with the chosen `picks` undone toward `before`: added elements are deleted, removed ones come back
/// and changed ones return to their old version. Picks that no longer apply are skipped.
pub fn revert(current: &Diagram, before: &Diagram, picks: &[Change]) -> Diagram {
    let mut diagram = current.clone();
    for c in picks {
        let old = before.get(c.id());
        match (c, old) {
            (Change::Removed(id), Some(e)) if diagram.get(*id).is_none() => {
                diagram.elements.push(e.clone())
            }
            (Change::Changed(id, _), Some(e)) => {
                if let Some(slot) = diagram.get_mut(*id) {
                    *slot = e.clone();
                }
            }
            _ => {}
        }
    }
    let added: Vec<ElementId> = picks
        .iter()
        .filter_map(|c| match c {
            Change::Added(id) => Some(*id),
            _ => None,
        })
        .collect();
    if !added.is_empty() {
        crate::edit::delete(&mut diagram, &added);
    }
    diagram
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DiagramKind, Point};

    fn sample() -> Diagram {
        let mut diagram = Diagram::new(DiagramKind::Free, "t");
        let def = crate::shapes::def("free_rectangle").unwrap();
        let a = crate::edit::create_shape(&mut diagram, def, Point::new(100.0, 100.0));
        let element_id = crate::edit::create_shape(&mut diagram, def, Point::new(400.0, 100.0));
        crate::edit::connect_shapes(&mut diagram, a, element_id).unwrap();
        diagram
    }

    #[test]
    fn edits_show_up_as_changes_and_revert_back() {
        let before = sample();
        let mut after = before.clone();
        let (a, b) = (after.elements[0].id, after.elements[1].id);
        after.get_mut(a).unwrap().set_text("Renamed".into());
        after.get_mut(a).unwrap().bounds.x += 40.0;
        let def = crate::shapes::def("free_circle").unwrap();
        let element_id = crate::edit::create_shape(&mut after, def, Point::new(0.0, 300.0));
        crate::edit::delete(&mut after, &[b]);

        let changes = diff(&before, &after);
        assert!(changes.contains(&Change::Changed(a, vec![Aspect::Text, Aspect::Moved])));
        assert!(changes.contains(&Change::Removed(b)));
        assert!(changes.contains(&Change::Added(element_id)));

        let back = revert(&after, &before, &changes);
        assert!(
            diff(&before, &back).is_empty(),
            "{:?}",
            diff(&before, &back)
        );
        let only_text = revert(&after, &before, &[Change::Added(element_id)]);
        assert!(only_text.get(element_id).is_none());
        assert!(only_text.get(b).is_none());
    }

    #[test]
    fn a_line_following_a_moved_shape_is_not_a_change() {
        let before = sample();
        let mut after = before.clone();
        let element_id = after.elements[0].id;
        crate::layout::move_elements(&mut after, &[element_id], 30.0, 0.0);
        let changes = diff(&before, &after);
        assert_eq!(
            changes,
            vec![Change::Changed(element_id, vec![Aspect::Moved])]
        );
    }

    #[test]
    fn a_turned_shape_is_a_change() {
        let before = sample();
        let mut after = before.clone();
        let element_id = after.elements[0].id;
        after.get_mut(element_id).unwrap().rotation = 90.0;
        assert_eq!(
            diff(&before, &after),
            vec![Change::Changed(element_id, vec![Aspect::Details])]
        );
    }
}
