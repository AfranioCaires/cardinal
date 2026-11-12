//! Undo and redo for one [`Diagram`].
//!
//! The history stores whole-diagram snapshots rather than operations: simple, and
//! cheap enough at the diagram sizes seen in practice. Call [`History::record`] with
//! the diagram as it was *before* each edit.

use crate::model::Diagram;

/// Bounded undo/redo stacks of labeled diagram snapshots.
pub struct History {
    undo: Vec<(String, Diagram)>,
    redo: Vec<(String, Diagram)>,
    limit: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::new(200)
    }
}

impl History {
    /// Creates a history that keeps at most `limit` undo steps, dropping the oldest first.
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit,
        }
    }

    /// Pushes the pre-edit state under `label` and discards the redo stack.
    pub fn record(&mut self, label: impl Into<String>, before: &Diagram) {
        self.record_owned(label, before.clone());
    }

    /// Like [`History::record`], taking a state the caller no longer needs instead of copying it.
    pub fn record_owned(&mut self, label: impl Into<String>, before: Diagram) {
        self.undo.push((label.into(), before));
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Swaps `current` for the previous snapshot and returns the undone step's label, or `None` when there is nothing to undo.
    pub fn undo(&mut self, current: &mut Diagram) -> Option<String> {
        let (label, prev) = self.undo.pop()?;
        let now = std::mem::replace(current, prev);
        self.redo.push((label.clone(), now));
        Some(label)
    }

    /// Re-applies the last undone step; mirror of [`History::undo`].
    pub fn redo(&mut self, current: &mut Diagram) -> Option<String> {
        let (label, next) = self.redo.pop()?;
        let now = std::mem::replace(current, next);
        self.undo.push((label.clone(), now));
        Some(label)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    /// Label of the step [`History::undo`] would revert, for menu text.
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|(l, _)| l.as_str())
    }
    /// Label of the step [`History::redo`] would re-apply.
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|(l, _)| l.as_str())
    }
}
