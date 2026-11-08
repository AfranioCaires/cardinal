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
        let c = &self.conv;
        let mut l = HashSet::new();
        let mut r = HashSet::new();
        match self.focus {
            Some(Focus::Decision(i)) => {
                if let Some(d) = c.decisions.get(i) {
                    l.extend(d.sources.iter().copied());
                    for s in c.steps.iter().filter(|s| s.decision == Some(d.key)) {
                        r.extend(s.results.iter().copied());
                    }
                }
            }
            Some(Focus::Step(i)) => {
                if let Some(s) = c.steps.get(i) {
                    l.extend(s.sources.iter().copied());
                    r.extend(s.results.iter().copied());
                }
            }
            Some(Focus::Concept(id)) => {
                l.insert(id);
                for s in c.steps.iter().filter(|s| s.sources.contains(&id)) {
                    r.extend(s.results.iter().copied());
                }
            }
            Some(Focus::Logic(id)) => {
                r.insert(id);
                for s in c.steps.iter().filter(|s| s.results.contains(&id)) {
                    l.extend(s.sources.iter().copied());
                }
            }
            None => {}
        }
        (l, r)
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
    let mut c = convert::convert(source, opts);
    cardinal_layout::layout_logical(&mut c.logical, &Default::default());
    c
}

/// Zoom and offset that center `d` inside `b` with a 28 px margin, with the zoom clamped to 0.08..=1.1.
pub(super) fn fit_view(d: &Diagram, b: gpui::Bounds<gpui::Pixels>) -> View {
    let r = scene::bounds(d);
    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
    let pad = 28.0;
    let z = ((w - pad * 2.0) / r.w.max(1.0))
        .min((h - pad * 2.0) / r.h.max(1.0))
        .clamp(0.08, 1.1);
    View {
        ox: f32::from(b.origin.x) + (w - r.w * z) / 2.0 - r.x * z,
        oy: f32::from(b.origin.y) + (h - r.h * z) / 2.0 - r.y * z,
        zoom: z,
    }
}
