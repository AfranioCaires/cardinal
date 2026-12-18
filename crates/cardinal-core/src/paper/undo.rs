//! Undo and redo for text editing: each step keeps the selection with the snapshot, so undoing puts the caret back
//! where it was, and consecutive typing or deleting at the caret coalesces into one step per word.
//!
//! Coalescing is decided by what was done and where, never by a clock, so it behaves the same on every platform
//! (the web build has no monotonic clock in `std`). A caller that also wants a pause to end a step calls
//! [`EditHistory::seal`].

use crate::history::{History, Undoable};

use super::selection::Selection;

/// What an edit does, which decides whether it joins the step before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    /// Typed text with no line break; see [`EditKind::typing`].
    Typing {
        starts_word: bool,
        ends_with_space: bool,
    },
    /// Backspace at a caret.
    DeleteBackward,
    /// Delete at a caret.
    DeleteForward,
    /// Anything else: Enter, paste, cut, styles, block kinds. It is always a step of its own.
    Other,
}

impl EditKind {
    /// The kind for typing `text` at a caret.
    pub fn typing(text: &str) -> Self {
        EditKind::Typing {
            starts_word: text.chars().next().is_some_and(|c| !c.is_whitespace()),
            ends_with_space: text.chars().last().is_some_and(char::is_whitespace),
        }
    }
}

/// A state as it was, with the selection it had.
#[derive(Clone)]
struct Snapshot<T> {
    state: T,
    selection: Option<Selection>,
}

impl<T: Clone> Undoable for Snapshot<T> {
    type Kept = Self;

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

/// The open run of coalesced edits: their kind, and the selection the last one left.
struct Run {
    kind: EditKind,
    after: Selection,
}

impl Run {
    /// Whether an edit of `kind` starting at `selection` continues this run. Typing continues until a new word
    /// starts after a space, so each word with the space after it undoes in one go.
    fn continued_by(&self, kind: EditKind, selection: &Selection) -> bool {
        if self.after != *selection || !selection.is_collapsed() {
            return false;
        }
        match (self.kind, kind) {
            (
                EditKind::Typing {
                    ends_with_space, ..
                },
                EditKind::Typing { starts_word, .. },
            ) => !(ends_with_space && starts_word),
            (EditKind::DeleteBackward, EditKind::DeleteBackward)
            | (EditKind::DeleteForward, EditKind::DeleteForward) => true,
            _ => false,
        }
    }
}

/// Bounded undo and redo of a paper (or any block list `T`) together with its selection.
pub struct EditHistory<T: Clone> {
    steps: History<Snapshot<T>>,
    run: Option<Run>,
}

impl<T: Clone> Default for EditHistory<T> {
    fn default() -> Self {
        Self::new(200)
    }
}

impl<T: Clone> EditHistory<T> {
    /// Keeps at most `limit` undo steps, dropping the oldest first.
    pub fn new(limit: usize) -> Self {
        Self {
            steps: History::new(limit),
            run: None,
        }
    }

    /// Runs `change` on `state`, an edit of `kind` made at `selection`, and records it under `label` unless it
    /// continues the step before. `change` returns the selection after the edit, or `None` when it changed
    /// nothing; nothing is recorded then. Returns what `change` returned.
    pub fn edit(
        &mut self,
        label: &str,
        kind: EditKind,
        state: &mut T,
        selection: &Selection,
        change: impl FnOnce(&mut T) -> Option<Selection>,
    ) -> Option<Selection> {
        let continues = self
            .run
            .as_ref()
            .is_some_and(|run| run.continued_by(kind, selection));
        if continues {
            let after = change(state)?;
            if let Some(run) = &mut self.run {
                run.kind = kind;
                run.after = after;
            }
            return Some(after);
        }
        let before = state.clone();
        let after = change(state)?;
        self.steps.record_owned(
            label,
            Snapshot {
                state: before,
                selection: Some(*selection),
            },
        );
        self.run = (kind != EditKind::Other).then_some(Run { kind, after });
        Some(after)
    }

    /// Records `before`, the state as it was before an edit made elsewhere, with the selection it had, as one step
    /// named `label`.
    pub fn record(&mut self, label: &str, before: T, selection: Option<Selection>) {
        self.steps.record_owned(
            label,
            Snapshot {
                state: before,
                selection,
            },
        );
        self.run = None;
    }

    /// Ends the open run, so the next edit starts a step of its own.
    pub fn seal(&mut self) {
        self.run = None;
    }

    /// Puts back the state and selection before the last step and returns its label, or `None` when there is
    /// nothing to undo.
    pub fn undo(&mut self, state: &mut T, selection: &mut Option<Selection>) -> Option<String> {
        self.travel(state, selection, false)
    }

    /// Reapplies the last undone step with the selection it left; mirror of [`EditHistory::undo`].
    pub fn redo(&mut self, state: &mut T, selection: &mut Option<Selection>) -> Option<String> {
        self.travel(state, selection, true)
    }

    fn travel(
        &mut self,
        state: &mut T,
        selection: &mut Option<Selection>,
        redo: bool,
    ) -> Option<String> {
        self.run = None;
        let mut current = Snapshot {
            state: state.clone(),
            selection: *selection,
        };
        let label = if redo {
            self.steps.redo(&mut current)
        } else {
            self.steps.undo(&mut current)
        }?;
        *state = current.state;
        *selection = current.selection;
        Some(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paper::selection::{Position, Target, Unit};
    use crate::paper::typing;
    use crate::paper::{BlockId, BlockKind, Paper};
    use crate::project::ModelId;

    fn caret(offset: usize) -> Selection {
        Selection::caret(Position::new(Target::Block(BlockId(1)), offset))
    }

    fn paper(text: &str) -> Paper {
        let mut paper = Paper::new(ModelId("m1".into()), "doc");
        paper.push(BlockKind::paragraph(text));
        paper
    }

    fn text(paper: &Paper) -> &str {
        paper.blocks[0].kind.text().unwrap()
    }

    /// Types `typed` one character at a time from `selection`, as a keyboard does, and returns the caret after.
    fn type_keys(
        history: &mut EditHistory<Paper>,
        paper: &mut Paper,
        mut selection: Selection,
        typed: &str,
    ) -> Selection {
        for c in typed.chars() {
            let key = c.to_string();
            let from = selection;
            selection = history
                .edit("type", EditKind::typing(&key), paper, &from, |paper| {
                    typing::insert(paper, &from, &key, &[])
                })
                .unwrap();
        }
        selection
    }

    fn backspace(
        history: &mut EditHistory<Paper>,
        paper: &mut Paper,
        from: Selection,
    ) -> Option<Selection> {
        history.edit("delete", EditKind::DeleteBackward, paper, &from, |paper| {
            typing::delete_backward(paper, &from, Unit::Character)
        })
    }

    #[test]
    fn typing_coalesces_into_one_step_per_word_and_undo_puts_the_caret_back() {
        let mut history = EditHistory::new(10);
        let mut paper = paper("");
        let after = type_keys(&mut history, &mut paper, caret(0), "olá mundo");
        assert_eq!(text(&paper), "olá mundo");
        assert_eq!(after, caret("olá mundo".len()));

        let mut selection = Some(after);
        assert_eq!(
            history.undo(&mut paper, &mut selection).as_deref(),
            Some("type")
        );
        assert_eq!(text(&paper), "olá ");
        assert_eq!(selection, Some(caret("olá ".len())));
        history.undo(&mut paper, &mut selection);
        assert_eq!(text(&paper), "");
        assert_eq!(selection, Some(caret(0)));
        assert_eq!(history.undo(&mut paper, &mut selection), None);

        history.redo(&mut paper, &mut selection);
        assert_eq!(text(&paper), "olá ");
        assert_eq!(selection, Some(caret("olá ".len())));
    }

    #[test]
    fn moving_the_caret_ends_the_typing_step() {
        let mut history = EditHistory::new(10);
        let mut paper = paper("");
        type_keys(&mut history, &mut paper, caret(0), "ab");
        type_keys(&mut history, &mut paper, caret(0), "X");
        assert_eq!(text(&paper), "Xab");
        let mut selection = None;
        history.undo(&mut paper, &mut selection);
        assert_eq!(text(&paper), "ab");
        assert_eq!(selection, Some(caret(0)));
    }

    #[test]
    fn backspaces_coalesce_but_not_with_typing() {
        let mut history = EditHistory::new(10);
        let mut paper = paper("");
        let mut selection = type_keys(&mut history, &mut paper, caret(0), "abc");
        for _ in 0..2 {
            selection = backspace(&mut history, &mut paper, selection).unwrap();
        }
        assert_eq!(text(&paper), "a");
        let mut restored = Some(selection);
        history.undo(&mut paper, &mut restored);
        assert_eq!(text(&paper), "abc");
        assert_eq!(restored, Some(caret(3)));
        history.undo(&mut paper, &mut restored);
        assert_eq!(text(&paper), "");
    }

    #[test]
    fn other_edits_are_always_steps_of_their_own() {
        let mut history = EditHistory::new(10);
        let mut paper = paper("ab");
        for _ in 0..2 {
            let at = caret(1);
            history.edit("enter", EditKind::Other, &mut paper, &at, |paper| {
                typing::enter(paper, &at)
            });
        }
        assert_eq!(paper.blocks.len(), 3);
        let mut selection = None;
        history.undo(&mut paper, &mut selection);
        assert_eq!(paper.blocks.len(), 2);
        assert_eq!(selection, Some(caret(1)));
    }

    #[test]
    fn an_edit_that_changes_nothing_records_no_step() {
        let mut history = EditHistory::new(10);
        let mut paper = paper("ab");
        assert_eq!(backspace(&mut history, &mut paper, caret(0)), None);
        let mut selection = None;
        assert_eq!(history.undo(&mut paper, &mut selection), None);
    }

    #[test]
    fn sealing_starts_a_new_step_and_recorded_edits_restore_their_selection() {
        let mut history = EditHistory::new(10);
        let mut paper = paper("");
        let after = type_keys(&mut history, &mut paper, caret(0), "a");
        history.seal();
        type_keys(&mut history, &mut paper, after, "b");
        let before = paper.clone();
        paper.blocks.clear();
        history.record("clear", before, None);

        let mut selection = Some(caret(0));
        history.undo(&mut paper, &mut selection);
        assert_eq!(text(&paper), "ab");
        assert_eq!(selection, None);
        history.undo(&mut paper, &mut selection);
        assert_eq!(text(&paper), "a");
        assert_eq!(selection, Some(caret(1)));
    }

    #[test]
    fn typing_after_an_undo_starts_a_new_step() {
        let mut history = EditHistory::new(10);
        let mut paper = paper("");
        let after = type_keys(&mut history, &mut paper, caret(0), "ab");
        let mut selection = Some(after);
        history.undo(&mut paper, &mut selection);
        type_keys(&mut history, &mut paper, caret(0), "c");
        history.undo(&mut paper, &mut selection);
        assert_eq!(text(&paper), "");
        assert_eq!(
            history.redo(&mut paper, &mut selection).as_deref(),
            Some("type")
        );
        assert_eq!(text(&paper), "c");
    }
}
