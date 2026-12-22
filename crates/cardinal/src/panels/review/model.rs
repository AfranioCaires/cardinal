//! State of an open review.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
/// What the pointer is over in the review, used to highlight related elements on both sides.
pub enum Focus {
    /// Index into `Conversion::decisions`.
    Decision(usize),
    /// Index into `Conversion::steps`.
    Step(usize),
    Concept(ElementId),
    Logic(ElementId),
}

/// Re-synchronisation data, present when the conceptual model already has a derived logical model.
pub struct SyncState {
    /// Existing logical model that will be updated.
    pub target: ModelId,
    /// Current content of the target model, including the user's manual edits.
    pub ours: Diagram,
    pub link: ModelLink,
    /// Proposed three-way merge between the new conversion and `ours`.
    pub plan: SyncPlan,
}

/// An open review.
pub struct Review {
    /// Id of the document being reviewed, which stays valid if tabs are reordered.
    pub doc_id: u64,
    pub model: ModelId,
    pub sync: Option<SyncState>,
    /// Snapshot of the conceptual diagram taken when the review opened.
    pub source: Diagram,
    /// Decisions chosen so far for ambiguous constructs.
    pub opts: Options,
    /// Conversion for the current `opts`, with the logical diagram already laid out.
    pub conv: Conversion,
    pub focus: Option<Focus>,
    pub(super) lview: Rc<Cell<Option<View>>>,
    pub(super) rview: Rc<Cell<Option<View>>>,
}

impl Review {
    pub(super) fn highlights(&self) -> (HashSet<ElementId>, HashSet<ElementId>) {
        let conversion = &self.conv;
        let mut sources = HashSet::new();
        let mut results = HashSet::new();
        match self.focus {
            Some(Focus::Decision(i)) => {
                if let Some(decision) = conversion.decisions.get(i) {
                    sources.extend(decision.sources.iter().copied());
                    for step in conversion
                        .steps
                        .iter()
                        .filter(|s| s.decision == Some(decision.key))
                    {
                        results.extend(step.results.iter().copied());
                    }
                }
            }
            Some(Focus::Step(i)) => {
                if let Some(step) = conversion.steps.get(i) {
                    sources.extend(step.sources.iter().copied());
                    results.extend(step.results.iter().copied());
                }
            }
            Some(Focus::Concept(id)) => {
                sources.insert(id);
                for step in conversion.steps.iter().filter(|s| s.sources.contains(&id)) {
                    results.extend(step.results.iter().copied());
                }
            }
            Some(Focus::Logic(id)) => {
                results.insert(id);
                for step in conversion.steps.iter().filter(|s| s.results.contains(&id)) {
                    sources.extend(step.sources.iter().copied());
                }
            }
            None => {}
        }
        (sources, results)
    }

    pub(super) fn rerun(&mut self) {
        match &mut self.sync {
            Some(st) => {
                let mut link = st.link.clone();
                link.choices = self.opts.choices.iter().map(|(k, v)| (*k, *v)).collect();
                st.plan = sync::plan(&self.source, &st.ours, &link);
                self.conv = laid_out(&self.source, &self.opts);
            }
            None => self.conv = laid_out(&self.source, &self.opts),
        }
    }

    /// The logical diagram that Apply would produce: the sync result when syncing, otherwise the fresh conversion.
    pub fn result(&self) -> &Diagram {
        match &self.sync {
            Some(st) => &st.plan.result,
            None => &self.conv.logical,
        }
    }
}

/// Converts `source` with `opts` and lays the logical result out.
pub(super) fn laid_out(source: &Diagram, opts: &Options) -> convert::Conversion {
    let mut conversion = convert::convert(source, opts);
    cardinal_layout::arrange(&mut conversion.logical, &Default::default());
    conversion
}

/// Zoom and offset that center `diagram` inside `bounds` with a 28 px margin, with the zoom clamped to 0.08..=1.1.
pub(crate) fn fit_view(diagram: &Diagram, bounds: gpui::Bounds<gpui::Pixels>) -> View {
    View::fit(scene::bounds(diagram), bounds, 28.0, 0.08..=1.1)
}
