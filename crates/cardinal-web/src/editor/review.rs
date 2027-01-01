//! The conceptual-to-logical review, as the desktop's (`panels/review`): the conversion runs without touching the
//! project and shows source and result side by side, with the decisions to change and the rules applied between
//! them. Applying adds a linked logical model, or merges the changes into the one converted before.

use std::collections::{HashMap, HashSet};

use cardinal_core::convert::{self, Conversion, Options};
use cardinal_core::project::{ModelId, ModelLink};
use cardinal_core::sync::{self, ChangeKind, SyncPlan};
use cardinal_core::{layout, Diagram, DiagramKind, ElementId, Point};
use cardinal_editor::geometry::HIT_PX;
use cardinal_editor::kinds::{self, Primary};
use cardinal_i18n::{tr, tr_n};
use cardinal_scene::scene::{self, Paint};
use serde::Serialize;

use super::desk::Tone;
use super::Board;
use crate::{palette, shapes, Shape};

/// The room around a diagram fitted in a pane, and the zooms it may take, as the desktop's review panes.
const PANE_MARGIN: f32 = 28.0;
const PANE_ZOOM: (f32, f32) = (0.08, 1.1);

/// What the pointer is over in the review, lighting the related elements on both sides.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Focus {
    Decision(usize),
    Step(usize),
    Concept(ElementId),
    Logic(ElementId),
}

/// The logical model converted before, and the merge the review would apply to it.
struct SyncState {
    target: ModelId,
    ours: Diagram,
    link: ModelLink,
    plan: SyncPlan,
}

/// An open review.
pub(super) struct Review {
    model: ModelId,
    sync: Option<SyncState>,
    /// The conceptual diagram as it was when the review opened.
    source: Diagram,
    opts: Options,
    /// The conversion for `opts`, with the logical diagram laid out.
    conv: Conversion,
    focus: Option<Focus>,
    /// The size of one pane in pixels, which both share.
    pane: (f32, f32),
}

/// One pane of the review: its caption, the view that fits its diagram and what to paint.
#[derive(Serialize, Debug)]
pub struct Pane {
    label: String,
    /// `[ox, oy, zoom]`, as [`Board::view`].
    view: [f32; 3],
    shapes: Vec<Shape>,
}

/// A line of the merge into a logical model converted before.
#[derive(Serialize, Debug)]
pub struct ChangeRow {
    /// `added`, `removed`, `changed` or `conflict`.
    kind: &'static str,
    mark: &'static str,
    message: String,
}

#[derive(Serialize, Debug)]
pub struct ChoiceRow {
    label: String,
    enabled: bool,
    chosen: bool,
    recommended: bool,
}

#[derive(Serialize, Debug)]
pub struct DecisionRow {
    title: String,
    detail: String,
    choices: Vec<ChoiceRow>,
    lit: bool,
}

#[derive(Serialize, Debug)]
pub struct StepRow {
    rule: String,
    /// Whether a decision picked the rule, which shows it in the text colour rather than muted.
    chosen: bool,
    lit: bool,
}

/// Everything the review screen shows, with its words translated.
#[derive(Serialize, Debug)]
pub struct ReviewSheet {
    title: String,
    summary: String,
    cancel: String,
    apply: String,
    left: Pane,
    right: Pane,
    errors: Vec<String>,
    /// The heading and note over the merge's changes, when there is a model to merge into.
    sync: Option<(String, String)>,
    changes: Vec<ChangeRow>,
    decisions_heading: String,
    /// Said in place of the decisions when the model converts only one way.
    single: Option<String>,
    decisions: Vec<DecisionRow>,
    recommended: String,
    steps_heading: String,
    steps: Vec<StepRow>,
}

/// Converts `source` with `opts` and lays the logical result out.
fn laid_out(source: &Diagram, opts: &Options) -> Conversion {
    let mut conversion = convert::convert(source, opts);
    cardinal_layout::arrange(&mut conversion.logical, &Default::default());
    conversion
}

/// The view that centres `diagram` in a pane of `size` pixels.
pub(super) fn fit(diagram: &Diagram, size: (f32, f32)) -> [f32; 3] {
    let rect = scene::bounds(diagram);
    let zoom = ((size.0 - PANE_MARGIN * 2.0) / rect.w.max(1.0))
        .min((size.1 - PANE_MARGIN * 2.0) / rect.h.max(1.0))
        .clamp(PANE_ZOOM.0, PANE_ZOOM.1);
    [
        (size.0 - rect.w * zoom) / 2.0 - rect.x * zoom,
        (size.1 - rect.h * zoom) / 2.0 - rect.y * zoom,
        zoom,
    ]
}

impl Review {
    /// The logical diagram Apply would produce: the merge when there is a model to merge into, else the conversion.
    fn result(&self) -> &Diagram {
        match &self.sync {
            Some(state) => &state.plan.result,
            None => &self.conv.logical,
        }
    }

    fn rerun(&mut self) {
        if let Some(state) = &mut self.sync {
            let mut link = state.link.clone();
            link.choices = self.opts.choices.iter().map(|(k, v)| (*k, *v)).collect();
            state.plan = sync::plan(&self.source, &state.ours, &link);
        }
        self.conv = laid_out(&self.source, &self.opts);
    }

    /// The elements lit on the conceptual and on the logical side for the focus.
    fn highlights(&self) -> (HashSet<ElementId>, HashSet<ElementId>) {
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

    fn tables(&self) -> usize {
        self.result()
            .elements
            .iter()
            .filter(|e| e.table().is_some())
            .count()
    }

    fn pane(
        &self,
        diagram: &Diagram,
        lit: &HashSet<ElementId>,
        dim: bool,
        dark: bool,
        label: String,
    ) -> Pane {
        let prims = scene::build(
            diagram,
            &Paint {
                highlight: lit,
                dim_others: dim,
                keep_ink: false,
                ..Paint::plain(palette(dark))
            },
        );
        let view = fit(diagram, self.pane);
        let mut images = HashMap::new();
        let [_, _, zoom] = view;
        Pane {
            label,
            view,
            shapes: shapes(
                &prims,
                scene::bounds_of(diagram, &prims).inflate(1.0),
                zoom,
                &mut images,
            ),
        }
    }
}

impl Board {
    /// The words of the title bar's main action for this diagram, `None` when its kind has none. `sql_shown` says
    /// whether the SQL panel is the one shown, which turns Generate SQL into Close SQL.
    pub fn primary_label(&self, sql_shown: bool) -> Option<String> {
        Some(match kinds::ui(self.doc.diagram.kind).primary? {
            Primary::ToLogical => tr!("shell.convert_logical").to_string(),
            Primary::Sql if sql_shown => tr!("shell.close_sql").to_string(),
            Primary::Sql => tr!("shell.generate_sql").to_string(),
        })
    }

    /// Opens the review of the conceptual diagram's conversion; `false`, saying why when it matters, when there is
    /// nothing to convert.
    pub fn open_review(&mut self) -> bool {
        if self.doc.diagram.kind != DiagramKind::Conceptual {
            return false;
        }
        if !self.doc.diagram.elements.iter().any(|e| e.kind.is_entity()) {
            self.say(tr!("review.no_entities"), Tone::Info);
            return false;
        }
        let source = self.doc.diagram.clone();
        let model = self.doc.active_model.clone();
        let existing = self
            .doc
            .project_ref()
            .derived_from(&model)
            .find_map(|link| {
                self.doc
                    .model_diagram(&link.to)
                    .map(|diagram| (link.clone(), diagram.clone()))
            });
        let (opts, sync) = match existing {
            Some((link, ours)) => {
                let plan = sync::plan(&source, &ours, &link);
                (
                    sync::options_of(&link),
                    Some(SyncState {
                        target: link.to.clone(),
                        ours,
                        link,
                        plan,
                    }),
                )
            }
            None => (Options::default(), None),
        };
        let conv = laid_out(&source, &opts);
        self.review = Some(Review {
            model,
            sync,
            source,
            opts,
            conv,
            focus: None,
            pane: (0.0, 0.0),
        });
        true
    }

    pub fn reviewing(&self) -> bool {
        self.review.is_some()
    }

    /// Tells the review how big each of its two panes is, in pixels.
    pub fn set_review_pane(&mut self, w: f32, h: f32) {
        if let Some(review) = &mut self.review {
            review.pane = (w, h);
        }
    }

    /// The review screen, or `None` when no review is open.
    pub fn review_sheet(&self, dark: bool) -> Option<ReviewSheet> {
        let review = self.review.as_ref()?;
        let (lit_source, lit_result) = review.highlights();
        let dim = review.focus.is_some();
        let syncing = review.sync.is_some();
        let tables = tr_n!("review.tables", review.tables());
        let decisions = &review.conv.decisions;
        let changed = decisions
            .iter()
            .filter(|d| d.chosen != d.recommended)
            .count();
        let left = review.pane(
            &review.source,
            &lit_source,
            dim,
            dark,
            tr!("review.pane_conceptual", name = review.source.name),
        );
        let right_label = if syncing {
            tr!("review.pane_synced", tables = tables)
        } else {
            tr!("review.pane_preview", tables = tables)
        };
        let right = if syncing {
            review.pane(review.result(), &HashSet::new(), false, dark, right_label)
        } else {
            review.pane(review.result(), &lit_result, dim, dark, right_label)
        };
        let changes = review
            .sync
            .as_ref()
            .map(|state| {
                state
                    .plan
                    .changes
                    .iter()
                    .map(|change| {
                        let (kind, mark) = match change.kind {
                            ChangeKind::Added => ("added", "+"),
                            ChangeKind::Removed => ("removed", "−"),
                            ChangeKind::Changed => ("changed", "~"),
                            ChangeKind::Conflict => ("conflict", "!"),
                        };
                        ChangeRow {
                            kind,
                            mark,
                            message: change.message.clone(),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let sync = review.sync.as_ref().map(|state| {
            let count = state.plan.changes.len();
            let heading = if count == 0 {
                tr!("review.nothing_changed").to_string()
            } else {
                tr!("review.changes_heading", count = count)
            };
            (heading, tr!("review.keep_edits").to_string())
        });
        let steps = review
            .conv
            .steps
            .iter()
            .enumerate()
            .map(|(i, step)| StepRow {
                rule: step.rule.clone(),
                chosen: step.decision.is_some(),
                lit: match review.focus {
                    Some(Focus::Step(focused)) => focused == i,
                    Some(Focus::Concept(id)) => step.sources.contains(&id),
                    Some(Focus::Logic(id)) => step.results.contains(&id),
                    _ => false,
                },
            })
            .collect();
        Some(ReviewSheet {
            title: if syncing {
                tr!("review.title_sync")
            } else {
                tr!("review.title_review")
            }
            .to_string(),
            summary: tr!(
                "review.summary",
                decisions = tr_n!("review.decisions", decisions.len()),
                tables = tables,
                changed = if changed > 0 {
                    tr!("review.changed_suffix", n = changed)
                } else {
                    String::new()
                }
            ),
            cancel: tr!("review.cancel").to_string(),
            apply: if syncing {
                tr!("review.apply_changes")
            } else {
                tr!("review.create_logical")
            }
            .to_string(),
            left,
            right,
            errors: review.conv.errors.clone(),
            sync,
            changes,
            decisions_heading: if decisions.is_empty() {
                tr!("review.no_decisions").to_string()
            } else {
                tr!("review.decisions_heading", count = decisions.len())
            },
            single: decisions
                .is_empty()
                .then(|| tr!("review.single_translation").to_string()),
            decisions: decisions
                .iter()
                .enumerate()
                .map(|(i, decision)| DecisionRow {
                    title: decision.title.clone(),
                    detail: decision.detail.clone(),
                    choices: decision
                        .options
                        .iter()
                        .enumerate()
                        .map(|(option, choice)| ChoiceRow {
                            label: choice.label.clone(),
                            enabled: choice.enabled,
                            chosen: decision.chosen == option,
                            recommended: decision.recommended == option,
                        })
                        .collect(),
                    lit: review.focus == Some(Focus::Decision(i)),
                })
                .collect(),
            recommended: tr!("review.recommended").to_string(),
            steps_heading: tr!("review.rules_applied", count = review.conv.steps.len()),
            steps,
        })
    }

    /// Answers decision `decision` with its choice `choice` and converts again.
    pub fn review_choose(&mut self, decision: usize, choice: usize) -> bool {
        let Some(review) = &mut self.review else {
            return false;
        };
        let Some(key) = review.conv.decisions.get(decision).map(|d| d.key) else {
            return false;
        };
        review.opts.choices.insert(key, choice);
        review.rerun();
        true
    }

    /// Lights decision (`step` false) or rule (`step` true) number `index`, or nothing for a negative one. `true` when
    /// that changes what is lit.
    pub fn review_focus_row(&mut self, step: bool, index: i32) -> bool {
        let focus = usize::try_from(index).ok().map(|i| {
            if step {
                Focus::Step(i)
            } else {
                Focus::Decision(i)
            }
        });
        self.set_review_focus(focus)
    }

    /// Lights what is under pixel (`x`, `y`) of the conceptual pane (`left`) or the logical one. A row lit from the
    /// list stays lit while the pointer is over nothing.
    pub fn review_hover(&mut self, left: bool, x: f32, y: f32) -> bool {
        let Some(review) = &self.review else {
            return false;
        };
        let diagram = if left {
            &review.source
        } else {
            review.result()
        };
        let [ox, oy, zoom] = fit(diagram, review.pane);
        let point = Point::new((x - ox) / zoom, (y - oy) / zoom);
        let focus = layout::hit(diagram, point, HIT_PX / zoom)
            .map(|hit| hit.id())
            .filter(|id| diagram.get(*id).is_some_and(|e| !e.kind.is_connector()))
            .map(|id| {
                if left {
                    Focus::Concept(id)
                } else {
                    Focus::Logic(id)
                }
            });
        let keep =
            matches!(review.focus, Some(Focus::Decision(_) | Focus::Step(_))) && focus.is_none();
        !keep && self.set_review_focus(focus)
    }

    fn set_review_focus(&mut self, focus: Option<Focus>) -> bool {
        let Some(review) = &mut self.review else {
            return false;
        };
        if review.focus == focus {
            return false;
        }
        review.focus = focus;
        true
    }

    pub fn close_review(&mut self) {
        self.review = None;
    }

    /// Closes the review and commits it: the merge into the logical model converted before, or a new logical model
    /// linked to its conceptual source.
    pub fn apply_review(&mut self) -> bool {
        let Some(review) = self.review.take() else {
            return false;
        };
        if let Some(state) = review.sync {
            let count = state.plan.changes.len();
            let conflicts = state.plan.conflicts();
            let mut link = state.plan.link.clone();
            link.choices = review.opts.choices.iter().map(|(k, v)| (*k, *v)).collect();
            self.doc
                .replace_model(&state.target, tr!("review.edit_sync"), state.plan.result);
            self.doc.edit_project(|project| {
                if let Some(model_link) = project.link_to_mut(&state.target) {
                    *model_link = link;
                }
            });
            self.doc.switch_model(&state.target);
            let message = match (count, conflicts) {
                (0, _) => tr!("review.sync_up_to_date").to_string(),
                (count, 0) => tr!("review.synced", n = count),
                (count, conflicts) => {
                    tr!("review.synced_conflicts", n = count, conflicts = conflicts)
                }
            };
            self.say(message, Tone::Ok);
        } else {
            let tables = review
                .conv
                .logical
                .elements
                .iter()
                .filter(|e| e.table().is_some())
                .count();
            let mut logical = review.conv.logical.clone();
            logical.name = tr!("review.logical_name", name = review.source.name);
            let to = self.doc.add_model(logical);
            let link = sync::link_new(review.model.clone(), to, &review.conv, &review.opts);
            self.doc.edit_project(|project| project.links.push(link));
            self.say(
                tr!("review.created", tables = tr_n!("review.tables", tables)),
                Tone::Ok,
            );
        }
        self.fit();
        true
    }
}

#[cfg(test)]
mod tests;
