//! Keeping a logical model in step with the conceptual model it was generated from.
//!
//! The logical model is edited by hand after conversion, so regenerating it would lose
//! work. [`plan`] instead does a three-way merge per table: *base* is the logical model
//! the last sync produced (`ModelLink::baseline`), *theirs* is a fresh conversion of
//! the current conceptual model, and *ours* is the logical model as it is now. Changes
//! made on only one side win; changes to the same thing on both sides become
//! [`ChangeKind::Conflict`] entries and leave ours untouched. Tables are matched by
//! the conceptual elements they came from (the *trace*), falling back to their name for
//! tables added by hand. The result is a [`SyncPlan`] that the UI previews before it is
//! applied.

use std::collections::{BTreeMap, BTreeSet};

use crate::convert::{Conversion, DecisionKey, Options};
use crate::model::*;
use crate::project::ModelLink;

/// One line of a sync preview.
#[derive(Clone, Debug, PartialEq)]
pub struct SyncChange {
    pub kind: ChangeKind,
    /// Affected table in [`SyncPlan::result`]; `None` for removals.
    pub table: Option<ElementId>,
    pub message: String,
}

/// Effect of a [`SyncChange`] on the logical model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Removed,
    Changed,
    /// Both sides changed the same thing; the logical model was left as it is.
    Conflict,
}

/// Outcome of [`plan`], not yet applied to the project.
pub struct SyncPlan {
    /// The merged logical diagram, to replace the current one when the user accepts.
    pub result: Diagram,
    pub changes: Vec<SyncChange>,
    /// The fresh conversion the merge used, for decisions and steps.
    pub conversion: Conversion,
    /// Link with the trace and baseline advanced to this sync. Store it together with `result`.
    pub link: ModelLink,
}

impl SyncPlan {
    /// Whether the merge changes nothing.
    pub fn is_noop(&self) -> bool {
        self.changes.is_empty()
    }
    /// Number of [`ChangeKind::Conflict`] entries.
    pub fn conflicts(&self) -> usize {
        self.changes
            .iter()
            .filter(|c| c.kind == ChangeKind::Conflict)
            .count()
    }
}

// Only the creating step counts: later steps re-list a table when adding an FK, which would change its identity.
/// Maps each logical table of `conv` to the sorted conceptual elements it came from.
pub fn trace_of(conv: &Conversion) -> BTreeMap<ElementId, Vec<ElementId>> {
    let mut trace: BTreeMap<ElementId, Vec<ElementId>> = BTreeMap::new();
    for step in &conv.steps {
        for result in &step.results {
            trace.entry(*result).or_insert_with(|| {
                let mut sources: Vec<ElementId> = step
                    .sources
                    .iter()
                    .copied()
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect();
                sources.sort_unstable();
                sources
            });
        }
    }
    trace
}

/// Builds the [`ModelLink`] for a conversion that has just been accepted, using it as both the current trace and the baseline.
pub fn link_new(
    from: crate::project::ModelId,
    to: crate::project::ModelId,
    conv: &Conversion,
    opts: &Options,
) -> ModelLink {
    ModelLink {
        from,
        to,
        choices: opts.choices.iter().map(|(k, v)| (*k, *v)).collect(),
        trace: trace_of(conv),
        baseline: Some(conv.logical.clone()),
        baseline_trace: trace_of(conv),
    }
}

/// Conversion [`Options`] stored in `link`, so re-conversion repeats the user's earlier choices.
pub fn options_of(link: &ModelLink) -> Options {
    Options {
        choices: link
            .choices
            .iter()
            .copied()
            .collect::<BTreeMap<DecisionKey, usize>>(),
    }
}

mod fks;
mod matching;
mod merge;
mod plan;

pub use plan::plan;

use fks::*;
use matching::*;
use merge::*;

#[cfg(test)]
mod tests;
