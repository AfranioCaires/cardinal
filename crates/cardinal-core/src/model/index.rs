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
        for (i, e) in elements.iter().enumerate() {
            map.entry(e.id).or_insert(i);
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
        let mut d = Diagram::new(DiagramKind::Conceptual, "t");
        let a = d.add(ElementKind::Entity, Rect::new(0.0, 0.0, 10.0, 10.0), "A");
        let b = d.add(ElementKind::Entity, Rect::new(0.0, 0.0, 10.0, 10.0), "B");
        assert_eq!(d.get(b).unwrap().text, "B");
        d.elements.remove(0);
        assert!(d.get(a).is_none());
        assert_eq!(d.get(b).unwrap().text, "B");
        d.elements.swap(0, 0);
        let c = d.add(ElementKind::Entity, Rect::new(0.0, 0.0, 10.0, 10.0), "C");
        d.elements.reverse();
        assert_eq!(d.get(c).unwrap().text, "C");
        d.get_mut(b).unwrap().text = "B2".into();
        assert_eq!(d.get(b).unwrap().text, "B2");
        assert_eq!(d.clone().get(c).unwrap().text, "C");
    }
}
