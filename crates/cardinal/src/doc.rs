//! An open file: its project, working diagram, undo history and view state.
//!
//! A [`Document`] wraps a [`Project`], which may hold several models. Only one
//! model is active at a time; its diagram lives in `Document::diagram`, where all
//! edits happen, and the others stay in the project. Switching models parks the
//! outgoing model's history, selection and viewport so each model keeps its own
//! undo stack.
//!
//! A project may also hold papers (documents) and presentations. Opening one sets [`Document::active_paper`] or
//! [`Document::active_presentation`]; the active model stays where it was underneath, so closing it returns to the
//! model. A project without models has a placeholder diagram that is not in the project.
//!
//! Every mutation must go through [`Document::edit`], [`Document::edit_coalesced`],
//! [`Document::edit_paper`], [`Document::edit_presentation`] or [`Document::edit_project`] so that history is recorded and `rev` advances;
//! the autosave and the dirty marker depend on that counter.

use std::collections::HashMap;
use std::path::PathBuf;
use web_time::Instant;

use cardinal_core::disk::{DiskWatch, WriteBack};
use cardinal_core::history::History;
use cardinal_core::layout::HitIndex;
#[cfg(any(test, target_family = "wasm"))]
use cardinal_core::merge::Conflict;
use cardinal_core::merge::{merge3, merge3_preferring, MergeError, Prefer};
use cardinal_core::paper::selection::Selection;
use cardinal_core::paper::undo::{EditHistory, EditKind};
use cardinal_core::paper::Paper;
use cardinal_core::presentation::Presentation;
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{Diagram, DiagramKind, ElementId};
use cardinal_i18n::tr;

/// How many steps each model can undo.
const UNDO_DEPTH: usize = 200;

/// What a merge with the file on disk left for the user to settle.
pub struct DiskConflicts {
    /// The base the merge started from, kept so the disk's side of the conflicts can be taken later.
    base: Project,
    /// The file's content that was merged.
    theirs: Project,
    /// How many places could not be merged on their own.
    pub count: usize,
    /// The places that could not be merged on their own.
    #[cfg(any(test, target_family = "wasm"))]
    pub places: Vec<Conflict>,
    /// The elements of the active model that are in conflict.
    pub elements: Vec<ElementId>,
    model: ModelId,
}

/// Where a document imported from another tool's format came from.
#[derive(Clone, Debug)]
pub struct ImportOrigin {
    /// Human-readable origin such as `brModelo 3 · .brM3`, shown next to the title.
    pub label: String,
    /// Problems the importer found and worked around, shown to the user after opening.
    pub warnings: Vec<String>,
}

/// Editing state of a model that is not active, restored when it is switched back to.
struct Parked {
    history: History,
    selection: Vec<ElementId>,
    ox: f32,
    oy: f32,
    zoom: f32,
    needs_fit: bool,
}

/// What is left to say about a model once it is removed from the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedModel {
    pub name: String,
    /// The time of day it was removed, as `HH:MM`.
    pub at: String,
}

/// What a [`HitIndex`] was built from: the document, its revision, its active model, its element count and the
/// routings that had arrived.
type HitKey = (u64, u64, ModelId, usize, u64);

/// An open document. See the [module docs](self) for how the active model is held.
pub struct Document {
    /// Unique within the running app; names the autosave files.
    pub id: u64,
    /// Snapshot of the project; the active model's entry is stale while it is being edited, so read through [`Document::project`] for an up-to-date copy.
    project: Project,
    pub active_model: ModelId,
    pub diagram: Diagram,
    /// Native file this document is saved to, or `None` before the first save.
    pub path: Option<PathBuf>,
    /// Imported file the content came from. Saving never writes back to it.
    pub source: Option<PathBuf>,
    /// The format `path` is written in when it is not Cardinal's own, by format id, so saving writes the file back
    /// in the format it was read in (`.xml` alone does not say whether it is draw.io or brModelo).
    pub format: Option<String>,
    pub imported: Option<ImportOrigin>,
    /// True when there are changes not yet saved to `path`.
    pub dirty: bool,
    /// Refuses edits made through [`Document::edit`] and its siblings; set when a host page locks the document.
    pub read_only: bool,
    pub history: History,
    pub selection: Vec<ElementId>,
    /// Id of the saved view that filters the canvas to a subset of elements, or `None` to show everything.
    pub view: Option<String>,
    /// Selected table field as (table, index into its fields), cleared whenever the selection or model changes.
    pub field: Option<(ElementId, usize)>,
    /// Screen offset of the diagram origin from the canvas top-left corner, in pixels.
    pub ox: f32,
    pub oy: f32,
    /// Scale factor from diagram units to pixels; 1.0 is 100%.
    pub zoom: f32,
    /// Asks the canvas to fit the whole diagram in view on its next paint, once it has a real size.
    pub needs_fit: bool,
    /// Layer that new elements go on; `None`, or a layer that no longer exists, means the first one.
    pub layer: Option<cardinal_core::LayerId>,
    last_edit: Option<(String, Instant)>,
    /// Counts every change to the document, including undo and redo.
    pub rev: u64,
    /// Value of `rev` when the autosave last ran; differing values mean an autosave is due.
    pub autosaved_rev: u64,
    /// The name and the time of day of each model removed in this session, which a paper's block that showed it
    /// tells.
    pub removed_models: HashMap<ModelId, RemovedModel>,
    /// How `path` on disk relates to what the document shows; drives reloading when another program rewrites it.
    pub disk: DiskWatch,
    /// Debounce of the writes of edits to `path`.
    pub write_back: WriteBack,
    /// The hit index of the diagram as of one revision, built when a hover first needs it.
    hit_cache: std::sync::Mutex<Option<(HitKey, std::sync::Arc<HitIndex>)>>,
    /// The project as last read from or written to `path`: the common ancestor of a merge with the file.
    base: Project,
    /// Conflicts of the last merge with the file, until the user chooses a side or saves.
    pub conflicts: Option<DiskConflicts>,
    parked: HashMap<ModelId, Parked>,
    /// The paper open in the editor in place of the active model, if any.
    pub active_paper: Option<ModelId>,
    /// Undo history of each paper edited since the document opened, with the selection of each step.
    paper_histories: HashMap<ModelId, EditHistory<Paper>>,
    /// Where the caret is in the open paper and what is selected, which undo and redo put back.
    pub paper_selection: Option<Selection>,
    /// The presentation open in the editor in place of the active model, if any.
    pub active_presentation: Option<ModelId>,
    /// Undo history of each presentation edited since the document opened.
    presentation_histories: HashMap<ModelId, History<Presentation>>,
}

impl Document {
    /// Creates a single-model document that is not dirty and will be fitted to the view.
    pub fn new(id: u64, diagram: Diagram) -> Self {
        Self::from_project(id, Project::single(diagram))
    }

    /// Creates a document from a project, activating its first model, or its first paper or presentation when it
    /// has no model.
    ///
    /// An empty project gets a blank conceptual model so there is always something open.
    pub fn from_project(id: u64, mut project: Project) -> Self {
        if item_count(&project) == 0 {
            project.add_model(Diagram::new(DiagramKind::Conceptual, project.name.clone()));
        }
        let (active_model, diagram) = match project.models.first() {
            Some(first) => (first.id.clone(), first.diagram.clone()),
            None => (ModelId::default(), placeholder(&project)),
        };
        let (active_paper, active_presentation) = fallback_item(&project);
        Self {
            id,
            base: project.clone(),
            project,
            active_model,
            diagram,
            path: None,
            source: None,
            format: None,
            imported: None,
            dirty: false,
            read_only: false,
            history: History::new(UNDO_DEPTH),
            selection: Vec::new(),
            view: None,
            field: None,
            ox: 40.0,
            oy: 40.0,
            zoom: 1.0,
            needs_fit: true,
            layer: None,
            last_edit: None,
            rev: 0,
            autosaved_rev: 0,
            removed_models: HashMap::new(),
            disk: DiskWatch::default(),
            write_back: WriteBack::default(),
            hit_cache: std::sync::Mutex::new(None),
            conflicts: None,
            parked: HashMap::new(),
            active_paper,
            paper_histories: HashMap::new(),
            paper_selection: None,
            active_presentation,
            presentation_histories: HashMap::new(),
        }
    }

    /// Creates an empty document of `kind` named `<kind label>_<n>`, keeping the default viewport instead of fitting.
    pub fn blank(id: u64, kind: DiagramKind, number: usize) -> Self {
        let mut doc = Self::new(id, Diagram::new(kind, format!("{}_{number}", kind.label())));
        doc.needs_fit = false;
        doc
    }

    /// Returns the project with the active model's current diagram merged in. Clones everything, so avoid it in per-frame code.
    pub fn project(&self) -> Project {
        let mut project = self.project.clone();
        if let Some(model) = project.model_mut(&self.active_model) {
            model.diagram = self.diagram.clone();
        }
        project
    }

    /// Borrows the stored project without merging the active diagram, so the active model's diagram inside it may be stale: use `self.diagram` for that one.
    pub fn project_ref(&self) -> &Project {
        &self.project
    }

    /// Gives a project setting that is not set yet a starting value, without marking the document changed.
    pub fn seed_setting(&mut self, key: &str, value: &str) {
        for project in [&mut self.project, &mut self.base] {
            project
                .settings
                .entry(key.to_string())
                .or_insert_with(|| value.into());
        }
    }

    /// Applies `change` to the project itself (for example renaming or reordering models) and marks the document changed. Does not record undo history.
    pub fn edit_project(&mut self, change: impl FnOnce(&mut Project)) {
        if self.read_only {
            return;
        }
        change(&mut self.project);
        self.touch();
    }

    /// Lists every model as (id, kind, name), reading the active one from the live diagram.
    pub fn models(&self) -> Vec<(ModelId, DiagramKind, String)> {
        self.project
            .models
            .iter()
            .map(|m| {
                let diagram = if m.id == self.active_model {
                    &self.diagram
                } else {
                    &m.diagram
                };
                (m.id.clone(), diagram.kind, diagram.name.clone())
            })
            .collect()
    }

    /// Returns the diagram of model `id`, preferring the live copy for the active model, or `None` if the id is unknown.
    pub fn model_diagram(&self, id: &ModelId) -> Option<&Diagram> {
        if *id == self.active_model {
            Some(&self.diagram)
        } else {
            self.project.model(id).map(|m| &m.diagram)
        }
    }

    /// Makes `id` the active model, parking the current model's state and restoring the target's if it was parked.
    /// An open paper is closed.
    ///
    /// Returns `false` and does nothing when `id` is already active and no paper is open, or unknown. A model
    /// never shown before starts with an empty selection and requests a fit.
    pub fn switch_model(&mut self, id: &ModelId) -> bool {
        if self.project.model(id).is_none() {
            return false;
        }
        if *id == self.active_model {
            let paper = self.active_paper.take().is_some();
            let presentation = self.active_presentation.take().is_some();
            return paper || presentation;
        }
        self.active_paper = None;
        self.active_presentation = None;
        let cur = self.active_model.clone();
        if let Some(model) = self.project.model_mut(&cur) {
            model.diagram =
                std::mem::replace(&mut self.diagram, Diagram::new(DiagramKind::Conceptual, ""));
        }
        let parked = Parked {
            history: std::mem::replace(&mut self.history, History::new(UNDO_DEPTH)),
            selection: std::mem::take(&mut self.selection),
            ox: self.ox,
            oy: self.oy,
            zoom: self.zoom,
            needs_fit: self.needs_fit,
        };
        self.parked.insert(cur, parked);
        self.diagram = self
            .project
            .model(id)
            .map(|m| m.diagram.clone())
            .unwrap_or_else(|| Diagram::new(DiagramKind::Conceptual, ""));
        self.active_model = id.clone();
        self.view = None;
        self.field = None;
        self.layer = None;
        self.last_edit = None;
        let Some(parked) = self.parked.remove(id) else {
            self.selection.clear();
            self.needs_fit = true;
            return true;
        };
        self.history = parked.history;
        self.selection = parked.selection;
        self.ox = parked.ox;
        self.oy = parked.oy;
        self.zoom = parked.zoom;
        self.needs_fit = parked.needs_fit;
        true
    }

    /// Adds `diagram` as a new model, switches to it and returns its id.
    pub fn add_model(&mut self, diagram: Diagram) -> ModelId {
        let id = self.project.add_model(diagram);
        self.switch_model(&id);
        self.touch();
        id
    }

    /// The papers of the project as (id, name), in project order.
    pub fn papers(&self) -> Vec<(ModelId, String)> {
        self.project
            .papers
            .iter()
            .map(|p| (p.id.clone(), p.name.clone()))
            .collect()
    }

    /// The paper open in the editor, if any.
    pub fn paper(&self) -> Option<&Paper> {
        self.project.paper(self.active_paper.as_ref()?)
    }

    /// Whether this is an untouched new document: one empty diagram, no file, no edits and no paper open.
    pub fn is_blank(&self) -> bool {
        self.path.is_none()
            && self.source.is_none()
            && self.imported.is_none()
            && !self.dirty
            && self.paper().is_none()
            && self.diagram.elements.is_empty()
            && self.models().len() == 1
    }

    /// Whether item `id` differs from the version last saved.
    pub fn item_changed(&self, id: &ModelId) -> bool {
        if !self.dirty {
            return false;
        }
        if let Some(paper) = self.project.paper(id) {
            return self.base.paper(id) != Some(paper);
        }
        if let Some(presentation) = self.project.presentation(id) {
            return self.base.presentation(id) != Some(presentation);
        }
        let Some(saved) = self.base.model(id) else {
            return true;
        };
        let Some(model) = self.project.model(id) else {
            return false;
        };
        if *id == self.active_model {
            return saved.diagram != self.diagram || saved.views != model.views;
        }
        model != saved
    }

    /// Adds a copy of item `id` named `name` after the others and opens it. Returns `false` when `id` is unknown.
    pub fn duplicate_item(&mut self, id: &ModelId, name: String) -> bool {
        if let Some(paper) = self.project.paper(id) {
            let mut copy = paper.clone();
            copy.name = name;
            self.add_paper(copy);
            return true;
        }
        if let Some(presentation) = self.project.presentation(id) {
            let mut copy = presentation.clone();
            copy.name = name;
            self.add_presentation(copy);
            return true;
        }
        let diagram = if *id == self.active_model {
            Some(self.diagram.clone())
        } else {
            self.project.model(id).map(|model| model.diagram.clone())
        };
        let Some(mut diagram) = diagram else {
            return false;
        };
        diagram.name = name;
        self.add_model(diagram);
        true
    }

    /// The model, paper or presentation the editor shows: comments and the side panels follow it.
    pub fn open_item(&self) -> &ModelId {
        self.active_paper
            .as_ref()
            .or(self.active_presentation.as_ref())
            .unwrap_or(&self.active_model)
    }

    /// The short code of what the editor shows, for its tab: the paper or presentation code, else the model kind's.
    pub fn open_chip(&self) -> &'static str {
        if self.active_paper.is_some() {
            return tr!("shell.chip.paper");
        }
        if self.active_presentation.is_some() {
            return tr!("shell.chip.presentation");
        }
        (crate::kinds::ui(self.diagram.kind).chip)()
    }

    /// Opens paper `id` in the editor. Returns `false` when it is unknown or already open.
    pub fn open_paper(&mut self, id: &ModelId) -> bool {
        if self.project.paper(id).is_none() || self.active_paper.as_ref() == Some(id) {
            return false;
        }
        self.active_paper = Some(id.clone());
        self.active_presentation = None;
        self.paper_selection = None;
        self.last_edit = None;
        true
    }

    /// Adds `paper` to the project under a fresh id, opens it and returns the id.
    pub fn add_paper(&mut self, mut paper: Paper) -> ModelId {
        let id = self.project.next_model_id();
        paper.id = id.clone();
        self.project.papers.push(paper);
        self.active_paper = Some(id.clone());
        self.active_presentation = None;
        self.paper_selection = None;
        self.touch();
        id
    }

    /// Removes paper `id` with its comments and history. Refuses, returning `false`, when it is the last thing in the
    /// project. When it was open, the editor goes back to the active model, or to another item in a project without
    /// models.
    pub fn remove_paper(&mut self, id: &ModelId) -> bool {
        if self.project.paper(id).is_none() || item_count(&self.project) < 2 {
            return false;
        }
        self.project.remove_paper(id);
        self.paper_histories.remove(id);
        if self.active_paper.as_ref() == Some(id) {
            (self.active_paper, self.active_presentation) = fallback_item(&self.project);
        }
        self.touch();
        true
    }

    /// The presentations of the project as (id, name), in project order.
    pub fn presentations(&self) -> Vec<(ModelId, String)> {
        self.project
            .presentations
            .iter()
            .map(|p| (p.id.clone(), p.name.clone()))
            .collect()
    }

    /// The presentation open in the editor, if any.
    pub fn presentation(&self) -> Option<&Presentation> {
        self.project
            .presentation(self.active_presentation.as_ref()?)
    }

    /// Opens presentation `id` in the editor. Returns `false` when it is unknown or already open.
    pub fn open_presentation(&mut self, id: &ModelId) -> bool {
        if self.project.presentation(id).is_none() || self.active_presentation.as_ref() == Some(id)
        {
            return false;
        }
        self.active_presentation = Some(id.clone());
        self.active_paper = None;
        self.last_edit = None;
        true
    }

    /// Adds `presentation` to the project under a fresh id, opens it and returns the id.
    pub fn add_presentation(&mut self, mut presentation: Presentation) -> ModelId {
        let id = self.project.next_model_id();
        presentation.id = id.clone();
        self.project.presentations.push(presentation);
        self.active_presentation = Some(id.clone());
        self.active_paper = None;
        self.touch();
        id
    }

    /// Removes presentation `id` with its comments and history. Refuses, returning `false`, when it is the last
    /// thing in the project. When it was open, the editor goes back to the active model, or to another item in a
    /// project without models.
    pub fn remove_presentation(&mut self, id: &ModelId) -> bool {
        if self.project.presentation(id).is_none() || item_count(&self.project) < 2 {
            return false;
        }
        self.project.remove_presentation(id);
        self.presentation_histories.remove(id);
        if self.active_presentation.as_ref() == Some(id) {
            (self.active_paper, self.active_presentation) = fallback_item(&self.project);
        }
        self.touch();
        true
    }

    /// Records `label` as an undo step of the open presentation, applies `change` to it and marks the document
    /// changed. Returns what `change` returned, or `None` when no presentation is open or the document is read-only.
    pub fn edit_presentation<R>(
        &mut self,
        label: &str,
        change: impl FnOnce(&mut Presentation) -> R,
    ) -> Option<R> {
        let before = self.presentation()?.clone();
        let result = self.presentation_live(change)?;
        self.record_presentation(label, before);
        Some(result)
    }

    /// Applies `change` to the open presentation without an undo step, for typing whose step
    /// [`Document::record_presentation`] takes once the text is left.
    pub fn presentation_live<R>(
        &mut self,
        change: impl FnOnce(&mut Presentation) -> R,
    ) -> Option<R> {
        if self.read_only {
            return None;
        }
        let id = self.active_presentation.clone()?;
        let result = change(self.project.presentation_mut(&id)?);
        self.touch();
        self.last_edit = None;
        Some(result)
    }

    /// Records `before`, the open presentation as it was before edits made with [`Document::presentation_live`],
    /// as one undo step named `label`. Does nothing when the presentation did not change.
    pub fn record_presentation(&mut self, label: &str, before: Presentation) {
        let Some(id) = self.active_presentation.clone() else {
            return;
        };
        if self.project.presentation(&id) == Some(&before) {
            return;
        }
        self.presentation_histories
            .entry(id)
            .or_insert_with(|| History::new(UNDO_DEPTH))
            .record_owned(label, before);
    }

    /// Undoes (or, with `redo`, redoes) one step of the open presentation and returns its label.
    fn presentation_history(&mut self, redo: bool) -> Option<String> {
        let id = self.active_presentation.clone()?;
        let history = self.presentation_histories.get_mut(&id)?;
        let presentation = self.project.presentation_mut(&id)?;
        let label = if redo {
            history.redo(presentation)
        } else {
            history.undo(presentation)
        };
        if label.is_some() {
            self.touch();
            self.last_edit = None;
        }
        label
    }

    /// Records `label` as an undo step of the open paper, applies `change` to it and marks the document changed.
    /// Returns what `change` returned, or `None` when no paper is open or the document is read-only.
    pub fn edit_paper<R>(
        &mut self,
        label: &str,
        change: impl FnOnce(&mut Paper) -> R,
    ) -> Option<R> {
        let before = self.paper()?.clone();
        let result = self.paper_live(change)?;
        self.record_paper(label, before);
        Some(result)
    }

    /// Applies `change` to the open paper without an undo step, for an edit whose step [`Document::record_paper`]
    /// takes afterwards.
    pub fn paper_live<R>(&mut self, change: impl FnOnce(&mut Paper) -> R) -> Option<R> {
        if self.read_only {
            return None;
        }
        let id = self.active_paper.clone()?;
        let result = change(self.project.paper_mut(&id)?);
        self.touch();
        self.last_edit = None;
        Some(result)
    }

    /// Records `before`, the open paper as it was before edits made with [`Document::paper_live`], as one undo
    /// step named `label`, with the selection as it is now. Does nothing when the paper did not change.
    pub fn record_paper(&mut self, label: &str, before: Paper) {
        let Some(id) = self.active_paper.clone() else {
            return;
        };
        if self.project.paper(&id) == Some(&before) {
            return;
        }
        let selection = self.paper_selection;
        self.paper_histories
            .entry(id)
            .or_insert_with(|| EditHistory::new(UNDO_DEPTH))
            .record(label, before, selection);
    }

    /// Edits the open paper at [`Document::paper_selection`] as a step named `label`, which typing and deleting at
    /// the caret join while they go on (see [`EditKind`]). `change` returns the selection after the edit, which
    /// becomes the document's, or `None` when it changed nothing. Returns whether the paper changed.
    pub fn edit_paper_text(
        &mut self,
        label: &str,
        kind: EditKind,
        change: impl FnOnce(&mut Paper, &Selection) -> Option<Selection>,
    ) -> bool {
        if self.read_only {
            return false;
        }
        let (Some(id), Some(selection)) = (self.active_paper.clone(), self.paper_selection) else {
            return false;
        };
        let Some(paper) = self.project.papers.iter_mut().find(|p| p.id == id) else {
            return false;
        };
        let history = self
            .paper_histories
            .entry(id)
            .or_insert_with(|| EditHistory::new(UNDO_DEPTH));
        let Some(after) = history.edit(label, kind, paper, &selection, |paper| {
            change(paper, &selection)
        }) else {
            return false;
        };
        self.paper_selection = Some(after);
        self.touch();
        self.last_edit = None;
        true
    }

    /// Ends the run of typing that the next text edit of the open paper would join, as moving the caret does.
    pub fn seal_paper(&mut self) {
        if let Some(history) = self
            .active_paper
            .as_ref()
            .and_then(|id| self.paper_histories.get_mut(id))
        {
            history.seal();
        }
    }

    /// Undoes (or, with `redo`, redoes) one step of the open paper, puts back its selection and returns its label.
    fn paper_history(&mut self, redo: bool) -> Option<String> {
        let id = self.active_paper.clone()?;
        let history = self.paper_histories.get_mut(&id)?;
        let paper = self.project.papers.iter_mut().find(|p| p.id == id)?;
        let label = if redo {
            history.redo(paper, &mut self.paper_selection)
        } else {
            history.undo(paper, &mut self.paper_selection)
        };
        if label.is_some() {
            self.touch();
            self.last_edit = None;
        }
        label
    }

    /// Replaces the diagram of model `id`, recording one undo step named `label` in that model's own history.
    ///
    /// For an inactive model the history is created on demand and its selection is cleared.
    pub fn replace_model(&mut self, id: &ModelId, label: &str, diagram: Diagram) {
        if *id == self.active_model {
            self.edit(label, |d| *d = diagram);
            return;
        }
        if let Some(model) = self.project.model_mut(id) {
            let parked = self.parked.entry(id.clone()).or_insert_with(|| Parked {
                history: History::new(UNDO_DEPTH),
                selection: Vec::new(),
                ox: 40.0,
                oy: 40.0,
                zoom: 1.0,
                needs_fit: true,
            });
            parked.history.record(label, &model.diagram);
            parked.selection.clear();
            model.diagram = diagram;
            self.touch();
        }
    }

    /// Replaces the content with `project`, read from the file after another program changed it, and marks the document clean.
    ///
    /// The active model's change is one undo step named `label`; zoom, scroll and the selection of ids that still exist
    /// stay. The other models are replaced without undo, and their histories restart. When the active model is gone, the
    /// first one takes its place with a fresh history and a fit.
    pub fn reload(&mut self, label: &str, project: Project) {
        self.base = project.clone();
        self.conflicts = None;
        self.replace_content(label, project, false);
    }

    /// The project as last read from or written to the file.
    #[cfg(target_family = "wasm")]
    pub fn base(&self) -> &Project {
        &self.base
    }

    /// Records `project` as what the file on disk holds, after the app wrote it.
    pub fn set_base(&mut self, project: Project) {
        self.base = project;
        self.conflicts = None;
    }

    /// Merges the file's content `theirs` into the open project, keeping the unsaved edits, as one undo step named
    /// `label`. What conflicts keeps this document's value and is left in [`Document::conflicts`]; `theirs` becomes the
    /// base. The document stays changed unless the merge came out equal to the file.
    ///
    /// When the two cannot be combined into a valid project the document is left exactly as it was.
    pub fn merge_disk(&mut self, label: &str, theirs: Project) -> Result<(), MergeError> {
        let mine = self.project();
        let outcome = merge3(&self.base, &mine, &theirs)?;
        let model = self.active_model.clone();
        let base = std::mem::replace(&mut self.base, theirs.clone());
        let conflicts = (!outcome.conflicts.is_empty()).then(|| DiskConflicts {
            count: outcome.conflicts.len(),
            #[cfg(any(test, target_family = "wasm"))]
            places: outcome.conflicts.clone(),
            elements: outcome.conflicting_elements(&model),
            model,
            base,
            theirs: theirs.clone(),
        });
        let dirty = outcome.merged != theirs;
        self.replace_content(label, outcome.merged, dirty);
        self.conflicts = conflicts;
        Ok(())
    }

    /// Swaps the values in conflict for the file's, as one undo step named `label`. Does nothing without conflicts,
    /// and keeps them when the swap cannot be combined into a valid project.
    pub fn take_disk_side(&mut self, label: &str) -> Result<(), MergeError> {
        let Some(conflicts) = self.conflicts.take() else {
            return Ok(());
        };
        let mine = self.project();
        let outcome =
            match merge3_preferring(&conflicts.base, &mine, &conflicts.theirs, Prefer::Theirs) {
                Ok(outcome) => outcome,
                Err(error) => {
                    self.conflicts = Some(conflicts);
                    return Err(error);
                }
            };
        let dirty = outcome.merged != conflicts.theirs;
        self.replace_content(label, outcome.merged, dirty);
        Ok(())
    }

    /// Selects the elements of the active model that conflict with the file.
    pub fn select_conflicts(&mut self) {
        let Some(conflicts) = &self.conflicts else {
            return;
        };
        if conflicts.model != self.active_model {
            return;
        }
        let ids: Vec<ElementId> = conflicts
            .elements
            .iter()
            .copied()
            .filter(|id| self.diagram.get(*id).is_some())
            .collect();
        self.select(ids);
    }

    fn replace_content(&mut self, label: &str, mut project: Project, dirty: bool) {
        if item_count(&project) == 0 {
            project.add_model(Diagram::new(DiagramKind::Conceptual, project.name.clone()));
        }
        self.paper_histories.clear();
        self.presentation_histories.clear();
        if self
            .active_paper
            .as_ref()
            .is_some_and(|id| project.paper(id).is_none())
        {
            self.active_paper = None;
        }
        if self
            .active_presentation
            .as_ref()
            .is_some_and(|id| project.presentation(id).is_none())
        {
            self.active_presentation = None;
        }
        if project.models.is_empty()
            && self.active_paper.is_none()
            && self.active_presentation.is_none()
        {
            (self.active_paper, self.active_presentation) = fallback_item(&project);
        }
        self.parked.retain(|id, _| project.model(id).is_some());
        for parked in self.parked.values_mut() {
            parked.history = History::new(UNDO_DEPTH);
            parked.selection.clear();
        }
        if let Some(next) = project.model(&self.active_model).map(|m| m.diagram.clone()) {
            let before = std::mem::replace(&mut self.diagram, next);
            self.history.record_owned(label, before);
            let diagram = &self.diagram;
            self.selection.retain(|id| diagram.get(*id).is_some());
        } else {
            (self.active_model, self.diagram) = project.models.first().map_or_else(
                || (ModelId::default(), placeholder(&project)),
                |first| (first.id.clone(), first.diagram.clone()),
            );
            self.history = History::new(UNDO_DEPTH);
            self.selection.clear();
            self.needs_fit = true;
            self.parked.clear();
        }
        self.project = project;
        self.field = None;
        self.last_edit = None;
        self.rev += 1;
        if !dirty {
            self.autosaved_rev = self.rev;
        }
        self.dirty = dirty;
    }

    /// Removes a model, switching to another first if it is the active one.
    ///
    /// Returns `false` and keeps everything when it is the only model left.
    pub fn remove_model(&mut self, id: &ModelId) -> bool {
        if self.project.models.len() < 2 {
            return false;
        }
        if *id == self.active_model {
            let other = self
                .project
                .models
                .iter()
                .find(|m| m.id != *id)
                .map(|m| m.id.clone());
            if let Some(model_id) = other {
                self.switch_model(&model_id);
            }
        }
        if let Some(model) = self.project.models.iter().find(|m| m.id == *id) {
            self.removed_models.insert(
                id.clone(),
                RemovedModel {
                    name: model.diagram.name.clone(),
                    at: chrono::Local::now().format("%H:%M").to_string(),
                },
            );
        }
        self.project.remove_model(id);
        self.parked.remove(id);
        self.touch();
        true
    }

    /// Display name: the file stem of `path` or `source`, else the project name for multi-model documents, else the diagram name.
    pub fn title(&self) -> String {
        self.path
            .as_ref()
            .or(self.source.as_ref())
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| match self.project.models.len() {
                0 => self
                    .project
                    .papers
                    .first()
                    .map(|p| p.name.clone())
                    .or_else(|| self.project.presentations.first().map(|p| p.name.clone()))
                    .unwrap_or_else(|| self.project.name.clone()),
                1 if self.project.papers.is_empty() && self.project.presentations.is_empty() => {
                    self.diagram.name.clone()
                }
                _ => self.project.name.clone(),
            })
    }

    /// Gives the document the name [`Document::title`] shows, without an undo step: the project's name, and the
    /// diagram's too when it is the document's only item, or the first document's or presentation's when it has no
    /// diagram.
    pub fn rename(&mut self, name: String) {
        let alone = self.project.models.len() <= 1
            && self.project.papers.is_empty()
            && self.project.presentations.is_empty();
        if alone {
            self.diagram.name = name.clone();
        }
        if self.project.models.is_empty() {
            let papers = self.project.papers.iter_mut().map(|paper| &mut paper.name);
            let presentations = self.project.presentations.iter_mut().map(|p| &mut p.name);
            if let Some(shown) = papers.chain(presentations).next() {
                shown.clone_from(&name);
            }
        }
        self.project.name = name;
        self.path = None;
        self.source = None;
        self.touch();
    }

    /// Records `label` as an undo step, applies `change` to the diagram and marks the document changed.
    pub fn edit(&mut self, label: &str, change: impl FnOnce(&mut Diagram)) {
        if self.read_only {
            return;
        }
        self.history.record(label, &self.diagram);
        change(&mut self.diagram);
        self.touch();
        self.last_edit = None;
    }

    /// Records an undo step named `label` for a change the caller is about to make itself, and ends any coalesced run.
    pub fn record(&mut self, label: &str) {
        self.history.record(label, &self.diagram);
        self.last_edit = None;
    }

    /// Replaces the diagram with `next`, an edited copy, as one undo step named `label`, without copying it again.
    pub fn commit(&mut self, label: &str, next: Diagram) {
        if self.read_only {
            return;
        }
        let before = std::mem::replace(&mut self.diagram, next);
        self.history.record_owned(label, before);
        self.touch();
        self.last_edit = None;
    }

    /// Like [`Document::edit`], but consecutive calls with the same `key` within two seconds share one undo step.
    ///
    /// Used for continuous input such as typing or dragging a slider, so one gesture undoes in one go.
    pub fn edit_coalesced(&mut self, key: &str, label: &str, change: impl FnOnce(&mut Diagram)) {
        if self.read_only {
            return;
        }
        let fresh =
            !matches!(&self.last_edit, Some((k, t)) if k == key && t.elapsed().as_secs_f32() < 2.0);
        if fresh {
            self.history.record(label, &self.diagram);
        }
        change(&mut self.diagram);
        self.touch();
        self.last_edit = Some((key.to_string(), Instant::now()));
    }

    /// The hit index of the current diagram, rebuilt when the revision, the active model, the element count or the
    /// routings that arrived ([`cardinal_core::route::settled`]) changed.
    pub fn hit_index(&self) -> std::sync::Arc<HitIndex> {
        let key = (
            self.id,
            self.rev,
            self.active_model.clone(),
            self.diagram.elements.len(),
            cardinal_core::route::settled(),
        );
        let Ok(mut held) = self.hit_cache.lock() else {
            return std::sync::Arc::new(HitIndex::build(&self.diagram));
        };
        if let Some((built_for, index)) = held.as_ref() {
            if *built_for == key {
                return index.clone();
            }
        }
        let index = std::sync::Arc::new(HitIndex::build(&self.diagram));
        *held = Some((key, index.clone()));
        index
    }

    /// Marks the document changed and bumps `rev` without recording history. Groups are fitted to their members again.
    pub fn touch(&mut self) {
        if self.diagram.elements.iter().any(|e| e.owner.is_some()) {
            self.diagram.refit_groups();
        }
        self.dirty = true;
        self.rev += 1;
    }

    /// Reverts the last step of the open paper or the active diagram and returns its label, or `None` when there is
    /// nothing to undo.
    ///
    /// Selection entries and the selected field that no longer exist afterwards are dropped.
    pub fn undo(&mut self) -> Option<String> {
        if self.active_paper.is_some() {
            return self.paper_history(false);
        }
        if self.active_presentation.is_some() {
            return self.presentation_history(false);
        }
        let label = self.history.undo(&mut self.diagram);
        if label.is_some() {
            self.after_history();
        }
        label
    }

    /// Whether the open diagram has a step to undo.
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// Whether the open diagram has an undone step to reapply.
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Reapplies the last undone step and returns its label, or `None` when there is nothing to redo.
    pub fn redo(&mut self) -> Option<String> {
        if self.active_paper.is_some() {
            return self.paper_history(true);
        }
        if self.active_presentation.is_some() {
            return self.presentation_history(true);
        }
        let label = self.history.redo(&mut self.diagram);
        if label.is_some() {
            self.after_history();
        }
        label
    }

    fn after_history(&mut self) {
        self.touch();
        self.last_edit = None;
        let diagram = &self.diagram;
        self.selection.retain(|id| diagram.get(*id).is_some());
        if self.field.is_some_and(|(t, i)| {
            diagram
                .get(t)
                .and_then(|e| e.table())
                .is_none_or(|tb| i >= tb.fields.len())
        }) {
            self.field = None;
        }
    }

    /// Replaces the selection and clears the selected field and the coalescing state.
    pub fn select(&mut self, ids: Vec<ElementId>) {
        self.selection = ids;
        self.field = None;
        self.last_edit = None;
    }
}

/// How many models, papers and presentations `project` holds.
fn item_count(project: &Project) -> usize {
    project.models.len() + project.papers.len() + project.presentations.len()
}

/// The paper or presentation a project without models opens on: its first paper, else its first presentation.
/// Nothing when it has a model, which the editor shows instead.
fn fallback_item(project: &Project) -> (Option<ModelId>, Option<ModelId>) {
    if !project.models.is_empty() {
        return (None, None);
    }
    match project.papers.first() {
        Some(paper) => (Some(paper.id.clone()), None),
        None => (None, project.presentations.first().map(|p| p.id.clone())),
    }
}

/// The diagram a project without models keeps active: blank, named after the project, and not part of it.
fn placeholder(project: &Project) -> Diagram {
    Diagram::new(DiagramKind::Conceptual, project.name.clone())
}

#[cfg(test)]
mod tests;
