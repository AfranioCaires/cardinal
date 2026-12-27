use std::collections::HashSet;

use crate::model::{Diagram, Element, ElementId};

/// Paints `ids` above everything else, with what they hold and their parts, keeping their own order.
pub fn bring_to_front(diagram: &mut Diagram, ids: &[ElementId]) {
    move_to_edge(diagram, ids, true);
}

/// Paints `ids` below everything else, with what they hold and their parts, keeping their own order.
pub fn send_to_back(diagram: &mut Diagram, ids: &[ElementId]) {
    move_to_edge(diagram, ids, false);
}

/// Locks or unlocks `ids`. A locked element is drawn but can't be picked, moved or selected.
pub fn set_locked(diagram: &mut Diagram, ids: &[ElementId], locked: bool) {
    for id in ids {
        if let Some(element) = diagram.get_mut(*id) {
            element.locked = locked;
        }
    }
}

fn move_to_edge(diagram: &mut Diagram, ids: &[ElementId], front: bool) {
    let mut moving: HashSet<ElementId> = ids.iter().copied().collect();
    moving.extend(diagram.held_by(ids));
    let held: Vec<ElementId> = moving.iter().copied().collect();
    moving.extend(diagram.descendants(&held));
    let (lifted, rest): (Vec<Element>, Vec<Element>) = std::mem::take(&mut diagram.elements)
        .into_iter()
        .partition(|element| moving.contains(&element.id));
    diagram.elements = if front {
        rest.into_iter().chain(lifted).collect()
    } else {
        lifted.into_iter().chain(rest).collect()
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::model::{DiagramKind, ElementKind};

    fn order(diagram: &Diagram) -> Vec<ElementId> {
        diagram.elements.iter().map(|e| e.id).collect()
    }

    #[test]
    fn a_container_goes_to_the_front_and_the_back_with_what_it_holds() {
        let mut diagram = Diagram::new(DiagramKind::Free, "t");
        let frame = diagram.add(
            ElementKind::Text,
            Rect::new(0.0, 0.0, 100.0, 100.0),
            "frame",
        );
        let inside = diagram.add(ElementKind::Text, Rect::new(10.0, 10.0, 10.0, 10.0), "in");
        let other = diagram.add(
            ElementKind::Text,
            Rect::new(200.0, 0.0, 10.0, 10.0),
            "other",
        );
        diagram.get_mut(frame).unwrap().container = true;
        diagram.adopt(&[inside]);

        bring_to_front(&mut diagram, &[frame]);
        assert_eq!(order(&diagram), vec![other, frame, inside]);

        send_to_back(&mut diagram, &[other]);
        assert_eq!(order(&diagram), vec![other, frame, inside]);
        send_to_back(&mut diagram, &[frame]);
        assert_eq!(order(&diagram), vec![frame, inside, other]);
    }

    #[test]
    fn locking_and_unlocking_flip_only_the_given_elements() {
        let mut diagram = Diagram::new(DiagramKind::Free, "t");
        let first = diagram.add(ElementKind::Text, Rect::new(0.0, 0.0, 10.0, 10.0), "a");
        let second = diagram.add(ElementKind::Text, Rect::new(20.0, 0.0, 10.0, 10.0), "b");
        set_locked(&mut diagram, &[first], true);
        assert!(diagram.get(first).unwrap().locked && !diagram.get(second).unwrap().locked);
        set_locked(&mut diagram, &[first], false);
        assert!(!diagram.get(first).unwrap().locked);
    }
}
