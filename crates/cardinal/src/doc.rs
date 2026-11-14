//! An open file: its project, working diagram, undo history and view state.
//!
//! A [`Document`] wraps a [`Project`], which may hold several models. Only one
//! model is active at a time; its diagram lives in `Document::diagram`, where all
//! edits happen, and the others stay in the project. Switching models parks the
//! outgoing model's history, selection and viewport so each model keeps its own
//! undo stack.
//!
//! Every mutation must go through [`Document::edit`], [`Document::edit_coalesced`]
//! or [`Document::edit_project`] so that history is recorded and `rev` advances;
//! the autosave and the dirty marker depend on that counter.

use std::collections::HashMap;
use std::path::PathBuf;
use web_time::Instant;

use cardinal_core::history::History;
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{Diagram, DiagramKind, ElementId};

/// How many steps each model can undo.
const UNDO_DEPTH: usize = 200;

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
    pub imported: Option<ImportOrigin>,
    /// True when there are changes not yet saved to `path`.
    pub dirty: bool,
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
    parked: HashMap<ModelId, Parked>,
}

impl Document {
    /// Creates a single-model document that is not dirty and will be fitted to the view.
    pub fn new(id: u64, diagram: Diagram) -> Self {
        Self::from_project(id, Project::single(diagram))
    }

    /// Creates a document from a project, activating its first model.
    ///
    /// An empty project gets a blank conceptual model so there is always an active diagram.
    pub fn from_project(id: u64, mut project: Project) -> Self {
        rename_legacy_settings(&mut project.settings);
        if project.models.is_empty() {
            project.add_model(Diagram::new(DiagramKind::Conceptual, project.name.clone()));
        }
        let first = &project.models[0];
        let (active_model, diagram) = (first.id.clone(), first.diagram.clone());
        Self {
            id,
            project,
            active_model,
            diagram,
            path: None,
            source: None,
            imported: None,
            dirty: false,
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
            parked: HashMap::new(),
        }
    }

    /// Creates an empty document of `kind` named `<kind label>_<n>`, keeping the default viewport instead of fitting.
    pub fn blank(id: u64, kind: DiagramKind, n: usize) -> Self {
        let mut d = Self::new(id, Diagram::new(kind, format!("{}_{n}", kind.label())));
        d.needs_fit = false;
        d
    }

    /// Returns the project with the active model's current diagram merged in. Clones everything, so avoid it in per-frame code.
    pub fn project(&self) -> Project {
        let mut p = self.project.clone();
        if let Some(m) = p.model_mut(&self.active_model) {
            m.diagram = self.diagram.clone();
        }
        p
    }

    /// Borrows the stored project without merging the active diagram, so the active model's diagram inside it may be stale: use `self.diagram` for that one.
    pub fn project_ref(&self) -> &Project {
        &self.project
    }

    /// Applies `f` to the project itself (for example renaming or reordering models) and marks the document changed. Does not record undo history.
    pub fn edit_project(&mut self, f: impl FnOnce(&mut Project)) {
        f(&mut self.project);
        self.touch();
    }

    /// Lists every model as (id, kind, name), reading the active one from the live diagram.
    pub fn models(&self) -> Vec<(ModelId, DiagramKind, String)> {
        self.project
            .models
            .iter()
            .map(|m| {
                let d = if m.id == self.active_model {
                    &self.diagram
                } else {
                    &m.diagram
                };
                (m.id.clone(), d.kind, d.name.clone())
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
    ///
    /// Returns `false` and does nothing when `id` is already active or unknown. A model
    /// never shown before starts with an empty selection and requests a fit.
    pub fn switch_model(&mut self, id: &ModelId) -> bool {
        if *id == self.active_model || self.project.model(id).is_none() {
            return false;
        }
        let cur = self.active_model.clone();
        if let Some(m) = self.project.model_mut(&cur) {
            m.diagram =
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
        match self.parked.remove(id) {
            Some(p) => {
                self.history = p.history;
                self.selection = p.selection;
                self.ox = p.ox;
                self.oy = p.oy;
                self.zoom = p.zoom;
                self.needs_fit = p.needs_fit;
            }
            None => {
                self.selection.clear();
                self.needs_fit = true;
            }
        }
        true
    }

    /// Adds `diagram` as a new model, switches to it and returns its id.
    pub fn add_model(&mut self, diagram: Diagram) -> ModelId {
        let id = self.project.add_model(diagram);
        self.switch_model(&id);
        self.touch();
        id
    }

    /// Replaces the diagram of model `id`, recording one undo step named `label` in that model's own history.
    ///
    /// For an inactive model the history is created on demand and its selection is cleared.
    pub fn replace_model(&mut self, id: &ModelId, label: &str, diagram: Diagram) {
        if *id == self.active_model {
            self.edit(label, |d| *d = diagram);
            return;
        }
        if let Some(m) = self.project.model_mut(id) {
            let p = self.parked.entry(id.clone()).or_insert_with(|| Parked {
                history: History::new(UNDO_DEPTH),
                selection: Vec::new(),
                ox: 40.0,
                oy: 40.0,
                zoom: 1.0,
                needs_fit: true,
            });
            p.history.record(label, &m.diagram);
            p.selection.clear();
            m.diagram = diagram;
            self.touch();
        }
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
            if let Some(o) = other {
                self.switch_model(&o);
            }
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
            .unwrap_or_else(|| {
                if self.project.models.len() > 1 {
                    self.project.name.clone()
                } else {
                    self.diagram.name.clone()
                }
            })
    }

    /// Records `label` as an undo step, applies `f` to the diagram and marks the document changed.
    pub fn edit(&mut self, label: &str, f: impl FnOnce(&mut Diagram)) {
        self.history.record(label, &self.diagram);
        f(&mut self.diagram);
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
        let before = std::mem::replace(&mut self.diagram, next);
        self.history.record_owned(label, before);
        self.touch();
        self.last_edit = None;
    }

    /// Like [`Document::edit`], but consecutive calls with the same `key` within two seconds share one undo step.
    ///
    /// Used for continuous input such as typing or dragging a slider, so one gesture undoes in one go.
    pub fn edit_coalesced(&mut self, key: &str, label: &str, f: impl FnOnce(&mut Diagram)) {
        let fresh =
            !matches!(&self.last_edit, Some((k, t)) if k == key && t.elapsed().as_secs_f32() < 2.0);
        if fresh {
            self.history.record(label, &self.diagram);
        }
        f(&mut self.diagram);
        self.touch();
        self.last_edit = Some((key.to_string(), Instant::now()));
    }

    /// Marks the document changed and bumps `rev` without recording history. Groups are fitted to their members again.
    pub fn touch(&mut self) {
        if self.diagram.elements.iter().any(|e| e.owner.is_some()) {
            self.diagram.refit_groups();
        }
        self.dirty = true;
        self.rev += 1;
    }

    /// Reverts the last step and returns its label, or `None` when there is nothing to undo.
    ///
    /// Selection entries and the selected field that no longer exist afterwards are dropped.
    pub fn undo(&mut self) -> Option<String> {
        let r = self.history.undo(&mut self.diagram);
        if r.is_some() {
            self.after_history();
        }
        r
    }

    /// Reapplies the last undone step and returns its label, or `None` when there is nothing to redo.
    pub fn redo(&mut self) -> Option<String> {
        let r = self.history.redo(&mut self.diagram);
        if r.is_some() {
            self.after_history();
        }
        r
    }

    fn after_history(&mut self) {
        self.touch();
        self.last_edit = None;
        let d = &self.diagram;
        self.selection.retain(|id| d.get(*id).is_some());
        if self.field.is_some_and(|(t, i)| {
            d.get(t)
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

/// Project settings saved before the English rename, with their current names.
const RENAMED_SETTINGS: [(&str, &str); 4] = [
    ("regras_desligadas", crate::panels::check::DISABLED_KEY),
    ("dialeto_sql", crate::panels::sql::DIALECT_KEY),
    ("prisma_versao", crate::panels::sql::PRISMA_VERSION_KEY),
    ("prisma_banco", crate::panels::sql::PRISMA_PROVIDER_KEY),
];

/// Moves settings saved under their old Portuguese names to the current ones; a current value wins.
fn rename_legacy_settings(settings: &mut std::collections::BTreeMap<String, serde_json::Value>) {
    for (old, new) in RENAMED_SETTINGS {
        if let Some(v) = settings.remove(old) {
            settings.entry(new.into()).or_insert(v);
        }
    }
}
