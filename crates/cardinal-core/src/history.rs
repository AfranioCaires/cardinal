//! Undo and redo for one [`Diagram`] or one [`Paper`](crate::paper::Paper).
//!
//! The history stores whole snapshots rather than operations, so undo puts back exactly what was recorded. A
//! diagram's snapshot shares every element that equals the one in the snapshot next to it: a step that changed one
//! element costs about one element, not a copy of the diagram. Call [`History::record`] with the state as it was
//! *before* each edit.

use std::collections::HashMap;
use std::sync::Arc;

use crate::model::{Diagram, Element, ElementId};

/// A state the history can keep, and the form it is kept in.
pub trait Undoable: Sized {
    type Kept;

    /// A copy of `state` to keep, sharing what it can with `near`, the kept state of the step next to it.
    fn keep(state: &Self, near: Option<&Self::Kept>) -> Self::Kept;

    /// Like [`Undoable::keep`], taking a state the caller no longer needs instead of copying it.
    fn keep_owned(state: Self, near: Option<&Self::Kept>) -> Self::Kept;

    /// The state `kept` holds.
    fn restore(kept: Self::Kept) -> Self;
}

/// A diagram as the history keeps it: its elements behind [`Arc`]s shared with neighboring steps.
pub struct KeptDiagram {
    /// Everything but the elements.
    rest: Diagram,
    elements: Vec<Arc<Element>>,
}

/// The elements of a neighboring step, looked up by position first and by id when the position does not match.
struct Near<'a> {
    elements: &'a [Arc<Element>],
    by_id: Option<HashMap<ElementId, &'a Arc<Element>>>,
}

impl<'a> Near<'a> {
    fn new(near: Option<&'a KeptDiagram>) -> Self {
        Self {
            elements: near.map_or(&[], |kept| kept.elements.as_slice()),
            by_id: None,
        }
    }

    /// The neighbor's copy of `element`, at position `i` in its list, when the two are equal.
    fn equal(&mut self, i: usize, element: &Element) -> Option<Arc<Element>> {
        let elements = self.elements;
        let found = match elements.get(i).filter(|other| other.id == element.id) {
            Some(other) => Some(other),
            None => self
                .by_id
                .get_or_insert_with(|| elements.iter().map(|other| (other.id, other)).collect())
                .get(&element.id)
                .copied(),
        };
        // Geometry and text are what edits change most: comparing them first turns a moved or retyped element away
        // before the deep comparison of its kind, which for a table walks every field.
        found
            .filter(|other| {
                other.bounds == element.bounds && other.text == element.text && ***other == *element
            })
            .cloned()
    }
}

impl Undoable for Diagram {
    type Kept = KeptDiagram;

    fn keep(state: &Self, near: Option<&KeptDiagram>) -> KeptDiagram {
        let mut near = Near::new(near);
        let elements = state
            .elements
            .iter()
            .enumerate()
            .map(|(i, element)| {
                near.equal(i, element)
                    .unwrap_or_else(|| Arc::new(element.clone()))
            })
            .collect();
        KeptDiagram {
            rest: state.without_elements(),
            elements,
        }
    }

    fn keep_owned(mut state: Self, near: Option<&KeptDiagram>) -> KeptDiagram {
        let mut near = Near::new(near);
        let elements = state
            .take_elements()
            .into_iter()
            .enumerate()
            .map(|(i, element)| near.equal(i, &element).unwrap_or_else(|| Arc::new(element)))
            .collect();
        KeptDiagram {
            rest: state,
            elements,
        }
    }

    fn restore(kept: KeptDiagram) -> Self {
        let mut diagram = kept.rest;
        diagram.elements = kept
            .elements
            .into_iter()
            .map(Arc::unwrap_or_clone)
            .collect();
        diagram
    }
}

/// Implements [`Undoable`] for states kept whole, as they are.
macro_rules! kept_whole {
    ($($state:ty),*) => {$(
        impl Undoable for $state {
            type Kept = $state;

            fn keep(state: &Self, _: Option<&Self>) -> Self {
                state.clone()
            }

            fn keep_owned(state: Self, _: Option<&Self>) -> Self {
                state
            }

            fn restore(kept: Self) -> Self {
                kept
            }
        }
    )*};
}

kept_whole!(crate::paper::Paper, crate::presentation::Presentation);

/// Bounded undo/redo stacks of labeled snapshots, of diagrams unless `T` says otherwise.
pub struct History<T: Undoable = Diagram> {
    undo: Vec<(String, T::Kept)>,
    redo: Vec<(String, T::Kept)>,
    limit: usize,
}

impl<T: Undoable> Default for History<T> {
    fn default() -> Self {
        Self::new(200)
    }
}

impl<T: Undoable> History<T> {
    /// Creates a history that keeps at most `limit` undo steps, dropping the oldest first.
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit,
        }
    }

    /// Pushes the pre-edit state under `label` and discards the redo stack.
    pub fn record(&mut self, label: impl Into<String>, before: &T) {
        let kept = T::keep(before, self.undo.last().map(|(_, kept)| kept));
        self.push(label.into(), kept);
    }

    /// Like [`History::record`], taking a state the caller no longer needs instead of copying it.
    pub fn record_owned(&mut self, label: impl Into<String>, before: T) {
        let kept = T::keep_owned(before, self.undo.last().map(|(_, kept)| kept));
        self.push(label.into(), kept);
    }

    fn push(&mut self, label: String, kept: T::Kept) {
        self.undo.push((label, kept));
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Whether there is a step to undo.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether there is an undone step to reapply.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Swaps `current` for the previous snapshot and returns the undone step's label, or `None` when there is nothing to undo.
    pub fn undo(&mut self, current: &mut T) -> Option<String> {
        let (label, prev) = self.undo.pop()?;
        let now = std::mem::replace(current, T::restore(prev));
        let near = self.redo.last().or(self.undo.last()).map(|(_, kept)| kept);
        let kept = T::keep_owned(now, near);
        self.redo.push((label.clone(), kept));
        Some(label)
    }

    /// Re-applies the last undone step; mirror of [`History::undo`].
    pub fn redo(&mut self, current: &mut T) -> Option<String> {
        let (label, next) = self.redo.pop()?;
        let now = std::mem::replace(current, T::restore(next));
        let near = self.undo.last().or(self.redo.last()).map(|(_, kept)| kept);
        let kept = T::keep_owned(now, near);
        self.undo.push((label.clone(), kept));
        Some(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::connect_shapes;
    use crate::layout::move_elements;
    use crate::paper::{BlockKind, Paper};
    use crate::project::ModelId;
    use crate::{Color, DiagramKind, ElementKind, Rect};

    fn flowchart() -> Diagram {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "flow");
        let mut previous = None;
        for i in 0..12 {
            let bounds = Rect::new(i as f32 * 120.0, 0.0, 100.0, 60.0);
            let id = diagram.add(
                ElementKind::Shape {
                    shape: "process".into(),
                },
                bounds,
                format!("step {i}"),
            );
            if let Some(from) = previous {
                connect_shapes(&mut diagram, from, id).unwrap();
            }
            previous = Some(id);
        }
        diagram
    }

    /// Edits of every sort the editor makes: moves, text, styles, settings, additions, removals, reordering,
    /// layers, metadata and a whole replacement.
    fn edits() -> Vec<Box<dyn Fn(&mut Diagram)>> {
        vec![
            Box::new(|d| move_elements(d, &[ElementId(1)], 15.0, -5.0)),
            Box::new(|d| d.get_mut(ElementId(3)).unwrap().text.push_str(" and more")),
            Box::new(|d| d.get_mut(ElementId(5)).unwrap().style.fill = Color::from_hex("#ff0000")),
            Box::new(|d| {
                let id = d.add(
                    ElementKind::Shape {
                        shape: "decision".into(),
                    },
                    Rect::new(0.0, 200.0, 80.0, 80.0),
                    "new",
                );
                connect_shapes(d, ElementId(2), id).unwrap();
            }),
            Box::new(|d| d.remove(&[ElementId(4)])),
            Box::new(|d| {
                let last = d.elements.pop().unwrap();
                d.elements.insert(0, last);
            }),
            Box::new(|d| d.elements.reverse()),
            Box::new(|d| {
                let layer = d.add_layer("front", "back");
                d.get_mut(ElementId(6)).unwrap().layer = Some(layer);
            }),
            Box::new(|d| {
                d.extra.insert("grid".into(), "8".into());
                d.name = "renamed".into();
                d.notes = "notes".into();
            }),
            Box::new(|d| {
                let all: Vec<ElementId> = d.elements.iter().map(|e| e.id).collect();
                move_elements(d, &all, 3.0, 4.0);
            }),
            Box::new(|d| {
                d.get_mut(ElementId(9))
                    .unwrap()
                    .extra
                    .insert("k".into(), "v".into());
            }),
            Box::new(|d| *d = flowchart()),
            Box::new(|d| d.elements.clear()),
        ]
    }

    fn json(diagram: &Diagram) -> String {
        serde_json::to_string(diagram).unwrap()
    }

    #[test]
    fn a_history_tells_whether_it_has_a_step_either_way() {
        let mut diagram = flowchart();
        let mut history = History::default();
        assert_eq!((history.can_undo(), history.can_redo()), (false, false));
        history.record("rename", &diagram);
        diagram.name = "renamed".into();
        assert_eq!((history.can_undo(), history.can_redo()), (true, false));
        assert!(history.undo(&mut diagram).is_some());
        assert_eq!((history.can_undo(), history.can_redo()), (false, true));
    }

    #[test]
    fn a_paper_history_undoes_and_redoes_one_step_at_a_time() {
        let mut history: History<Paper> = History::new(10);
        let mut paper = Paper::new(ModelId("m1".into()), "doc");
        history.record("add", &paper);
        paper.push(BlockKind::paragraph("one"));
        history.record("add", &paper);
        paper.push(BlockKind::paragraph("two"));

        assert_eq!(history.undo(&mut paper).as_deref(), Some("add"));
        assert_eq!(paper.blocks.len(), 1);
        assert_eq!(history.redo(&mut paper).as_deref(), Some("add"));
        assert_eq!(paper.blocks.len(), 2);
        history.undo(&mut paper);
        history.undo(&mut paper);
        assert!(paper.blocks.is_empty());
        assert_eq!(history.undo(&mut paper), None);
    }

    #[test]
    fn undo_and_redo_give_back_every_state_of_many_kinds_of_edit() {
        let mut history: History = History::new(200);
        let mut diagram = flowchart();
        let mut states = vec![json(&diagram)];
        for edit in edits() {
            history.record("edit", &diagram);
            edit(&mut diagram);
            states.push(json(&diagram));
        }
        for state in states.iter().rev().skip(1) {
            assert!(history.undo(&mut diagram).is_some());
            assert_eq!(json(&diagram), *state);
        }
        assert_eq!(history.undo(&mut diagram), None);
        for state in states.iter().skip(1) {
            assert!(history.redo(&mut diagram).is_some());
            assert_eq!(json(&diagram), *state);
        }
        assert_eq!(history.redo(&mut diagram), None);
    }

    #[test]
    fn owned_records_and_edits_between_undos_keep_every_state() {
        let mut history: History = History::new(200);
        let mut diagram = flowchart();
        let start = json(&diagram);
        let mut next = diagram.clone();
        move_elements(&mut next, &[ElementId(2)], 40.0, 0.0);
        history.record_owned("move", std::mem::replace(&mut diagram, next));
        let moved = json(&diagram);
        history.record("text", &diagram);
        diagram.get_mut(ElementId(2)).unwrap().text = "renamed".into();
        let renamed = json(&diagram);

        history.undo(&mut diagram);
        assert_eq!(json(&diagram), moved);
        history.record("remove", &diagram);
        diagram.remove(&[ElementId(1)]);
        let removed = json(&diagram);
        assert_eq!(history.redo(&mut diagram), None);
        assert_ne!(removed, renamed);

        history.undo(&mut diagram);
        assert_eq!(json(&diagram), moved);
        history.undo(&mut diagram);
        assert_eq!(json(&diagram), start);
        history.redo(&mut diagram);
        history.redo(&mut diagram);
        assert_eq!(json(&diagram), removed);
    }

    #[test]
    fn a_step_that_moved_one_element_shares_the_untouched_ones_with_the_step_before() {
        let mut history: History = History::new(200);
        let mut diagram = flowchart();
        history.record("move", &diagram);
        move_elements(&mut diagram, &[ElementId(1)], 10.0, 0.0);
        history.record("move", &diagram);
        let [(_, first), (_, second)] = history.undo.as_slice() else {
            panic!("two steps");
        };
        let mut copied = Vec::new();
        for (before, after) in first.elements.iter().zip(&second.elements) {
            if !Arc::ptr_eq(before, after) {
                copied.push(before.id);
            }
        }
        // The line from the moved shape follows its end.
        assert_eq!(copied, [ElementId(1), ElementId(3)]);
    }

    #[test]
    fn the_step_undone_shares_its_untouched_elements_on_the_redo_stack() {
        let mut history: History = History::new(200);
        let mut diagram = flowchart();
        for id in [1, 2, 3] {
            history.record("move", &diagram);
            move_elements(&mut diagram, &[ElementId(id)], 10.0, 0.0);
        }
        history.undo(&mut diagram);
        history.undo(&mut diagram);
        let [(_, later), (_, earlier)] = history.redo.as_slice() else {
            panic!("two steps undone");
        };
        let shared = earlier
            .elements
            .iter()
            .zip(&later.elements)
            .filter(|(a, b)| Arc::ptr_eq(a, b))
            .count();
        assert_eq!(shared, earlier.elements.len() - 1);
    }
}
