//! Undo and redo for one [`Diagram`] or one [`Paper`](crate::paper::Paper).
//!
//! The history stores whole snapshots rather than operations: simple, and
//! cheap enough at the sizes seen in practice. Call [`History::record`] with
//! the state as it was *before* each edit.

use crate::model::Diagram;

/// Bounded undo/redo stacks of labeled snapshots, of diagrams unless `T` says otherwise.
pub struct History<T = Diagram> {
    undo: Vec<(String, T)>,
    redo: Vec<(String, T)>,
    limit: usize,
}

impl<T: Clone> Default for History<T> {
    fn default() -> Self {
        Self::new(200)
    }
}

impl<T: Clone> History<T> {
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
        self.record_owned(label, before.clone());
    }

    /// Like [`History::record`], taking a state the caller no longer needs instead of copying it.
    pub fn record_owned(&mut self, label: impl Into<String>, before: T) {
        self.undo.push((label.into(), before));
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Swaps `current` for the previous snapshot and returns the undone step's label, or `None` when there is nothing to undo.
    pub fn undo(&mut self, current: &mut T) -> Option<String> {
        let (label, prev) = self.undo.pop()?;
        let now = std::mem::replace(current, prev);
        self.redo.push((label.clone(), now));
        Some(label)
    }

    /// Re-applies the last undone step; mirror of [`History::undo`].
    pub fn redo(&mut self, current: &mut T) -> Option<String> {
        let (label, next) = self.redo.pop()?;
        let now = std::mem::replace(current, next);
        self.undo.push((label.clone(), now));
        Some(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paper::{BlockKind, Paper};
    use crate::project::ModelId;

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
}
