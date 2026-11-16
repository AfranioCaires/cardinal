use std::cell::RefCell;
use std::collections::HashMap;

use super::{Element, ElementId};

/// Positions of elements by id, so lookups don't scan the list.
///
/// The element list is public and edited in place, so the index is never trusted: every hit is checked against
/// the list, and a stale or missing entry rebuilds the whole index. It can be slow to answer but never wrong.
#[derive(Default)]
pub(crate) struct IdIndex(RefCell<HashMap<ElementId, usize>>);

impl IdIndex {
    /// Position of `id` in `elements`, the first one when ids repeat.
    pub(crate) fn find(&self, elements: &[Element], id: ElementId) -> Option<usize> {
        let hit = self.0.borrow().get(&id).copied();
        if let Some(i) = hit.filter(|&i| elements.get(i).is_some_and(|e| e.id == id)) {
            return Some(i);
        }
        let mut map = self.0.borrow_mut();
        map.clear();
        for (i, element) in elements.iter().enumerate() {
            map.entry(element.id).or_insert(i);
        }
        map.get(&id).copied()
    }
}

/// A copy starts empty and builds itself on first use: history snapshots are cloned far more often than searched.
impl Clone for IdIndex {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// A cache, so it never makes two diagrams differ.
impl PartialEq for IdIndex {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for IdIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("IdIndex")
    }
}

#[cfg(test)]
mod tests {
    use crate::{Diagram, DiagramKind, ElementKind, Rect};

    #[test]
    fn lookups_follow_edits_made_straight_on_the_list() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let first = diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 10.0, 10.0), "A");
        let second = diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 10.0, 10.0), "B");
        assert_eq!(diagram.get(second).unwrap().text, "B");
        diagram.elements.remove(0);
        assert!(diagram.get(first).is_none());
        assert_eq!(diagram.get(second).unwrap().text, "B");
        diagram.elements.swap(0, 0);
        let third = diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 10.0, 10.0), "C");
        diagram.elements.reverse();
        assert_eq!(diagram.get(third).unwrap().text, "C");
        diagram.get_mut(second).unwrap().text = "B2".into();
        assert_eq!(diagram.get(second).unwrap().text, "B2");
        assert_eq!(diagram.clone().get(third).unwrap().text, "C");
    }
}
