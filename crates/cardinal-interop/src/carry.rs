use std::collections::HashMap;

use cardinal_core::extra::{eraser, mermaid};
use cardinal_core::layout::anchor;
use cardinal_core::{Diagram, Element, ElementId, Point};

/// Gap between the existing drawing and the block of new elements.
const GAP: f32 = 80.0;
/// Margin kept between a container's border and a member that grew it.
const PAD: f32 = 20.0;

/// The name an element is written with in the text: its kept Mermaid id or Eraser name, else its label.
fn name(element: &Element) -> &str {
    element
        .extra
        .get(mermaid::ID)
        .or_else(|| element.extra.get(eraser::NAME))
        .map_or(element.text.as_str(), String::as_str)
}

/// A key for every shape of `diagram`, its name and how many shapes before it share the name, and for every line
/// between two keyed shapes, the keys of its ends and how many lines before it join the same two.
fn keys(diagram: &Diagram) -> HashMap<ElementId, String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out = HashMap::new();
    let mut count = |key: String| {
        let n = seen.entry(key.clone()).or_default();
        *n += 1;
        format!("{key}#{n}")
    };
    for element in diagram.elements.iter().filter(|e| e.line().is_none()) {
        out.insert(element.id, count(format!("shape {}", name(element))));
    }
    for element in &diagram.elements {
        let Some(line) = element.line() else {
            continue;
        };
        let ends = line
            .a
            .element
            .and_then(|a| out.get(&a))
            .zip(line.line_end.element.and_then(|b| out.get(&b)));
        let Some((from, to)) = ends else {
            continue;
        };
        let key = count(format!("line {from} {to}"));
        out.insert(element.id, key);
    }
    out
}

/// Gives the elements of `fresh`, a diagram read anew from text, the places their matches had in `existing`, so
/// re-applying the text leaves what the user moved or resized where it was.
///
/// Elements match by the name the text gives them. A new element inside a matched container moves with it; the
/// other new elements keep their layout as one block below the existing drawing. Matched containers grow to hold
/// new members, and a line between two matched shapes takes the bends its match had.
pub(crate) fn keep_positions(fresh: &mut Diagram, existing: &Diagram) {
    let old: HashMap<String, ElementId> = keys(existing).into_iter().map(|(k, v)| (v, k)).collect();
    let matched: HashMap<ElementId, &Element> = keys(fresh)
        .into_iter()
        .filter_map(|(id, key)| Some((id, existing.get(*old.get(&key)?)?)))
        .collect();
    if matched.is_empty() {
        return;
    }
    let shapes: Vec<ElementId> = fresh
        .elements
        .iter()
        .filter(|e| e.line().is_none())
        .map(|e| e.id)
        .collect();
    let holder = |id: ElementId| {
        fresh
            .owner_path(id)
            .into_iter()
            .find(|p| matched.contains_key(p))
    };
    let unplaced = shapes
        .iter()
        .filter(|id| holder(**id).is_none())
        .filter_map(|id| fresh.get(*id).map(|e| e.bounds))
        .reduce(|a, b| a.union(&b));
    let below = match (unplaced, existing.extent()) {
        (Some(block), Some(drawing)) => {
            Point::new(drawing.x - block.x, drawing.bottom() + GAP - block.y)
        }
        _ => Point::default(),
    };
    let moves: Vec<(ElementId, Point)> = shapes
        .iter()
        .map(|&id| {
            let by = holder(id)
                .and_then(|a| Some((fresh.get(a)?.bounds, matched.get(&a)?.bounds)))
                .map_or(below, |(now, was)| Point::new(was.x - now.x, was.y - now.y));
            (id, by)
        })
        .collect();
    for (id, by) in moves {
        let Some(element) = fresh.get_mut(id) else {
            continue;
        };
        element.bounds = match matched.get(&id) {
            Some(was) => was.bounds,
            None => element.bounds.translate(by.x, by.y),
        };
    }
    grow_containers(fresh, &matched);
    bend_lines(fresh, &matched);
}

/// Grows every matched container, innermost first, around members that stick out of it.
fn grow_containers(diagram: &mut Diagram, matched: &HashMap<ElementId, &Element>) {
    let mut containers: Vec<(usize, ElementId)> = matched
        .keys()
        .map(|&id| (diagram.owner_path(id).len(), id))
        .collect();
    containers.sort_by(|a, b| b.cmp(a));
    for (_, id) in containers {
        let Some(bounds) = diagram.get(id).map(|e| e.bounds) else {
            continue;
        };
        let outside = diagram
            .elements
            .iter()
            .filter(|e| e.owner == Some(id) && e.line().is_none())
            .filter(|e| bounds.union(&e.bounds) != bounds)
            .map(|e| e.bounds.inflate(PAD))
            .reduce(|a, b| a.union(&b));
        let (Some(outside), Some(element)) = (outside, diagram.get_mut(id)) else {
            continue;
        };
        element.bounds = bounds.union(&outside);
    }
}

/// Gives each line between two matched shapes the bends of its match, and resets the others to a straight segment
/// for the router.
fn bend_lines(diagram: &mut Diagram, matched: &HashMap<ElementId, &Element>) {
    let points: Vec<(ElementId, Vec<Point>)> = diagram
        .elements
        .iter()
        .filter_map(|element| {
            let line = element.line()?;
            if let Some(was) = matched.get(&element.id).and_then(|m| m.line()) {
                return Some((element.id, was.points.clone()));
            }
            let from = diagram.get(line.a.element?)?;
            let to = diagram.get(line.line_end.element?)?;
            Some((element.id, vec![anchor(from), anchor(to)]))
        })
        .collect();
    for (id, points) in points {
        if let Some(line) = diagram.get_mut(id).and_then(Element::line_mut) {
            line.points = points;
        }
    }
}
