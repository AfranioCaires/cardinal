//! The project panel of the desk, as the desktop's (`shell/project_panel.rs`): the diagrams of the open file with
//! their views, then its documents and presentations, and what can be done to each. A diagram opens on the board;
//! a document or a presentation is opened by the page, in its own editor.

use cardinal_core::presentation::{self, Presentation, SlideLayout};
use cardinal_core::project::ModelId;
use cardinal_core::{Diagram, DiagramKind};
use cardinal_i18n::{tr, tr_n};
use serde::Serialize;

use super::desk::Tone;
use super::Board;
use crate::home::{kind_id, kind_named};

/// One row of the panel's tree.
#[derive(Serialize, Debug, PartialEq)]
pub struct ProjectRow {
    /// `section`, `item` or `view`.
    row: &'static str,
    /// The item's id; for a view, its model's.
    id: String,
    /// The view's id, for a view.
    view: String,
    label: String,
    /// The diagram kind as the catalogs key it, `paper` or `presentation`; empty for a section and a view.
    kind: String,
    /// Whether the item differs from the version last saved.
    changed: bool,
    /// Whether the item is the one shown, or the view the one shown.
    open: bool,
}

/// What removing an item asks before it is done.
#[derive(Serialize, Debug)]
pub struct Removal {
    title: String,
    detail: String,
}

impl Board {
    /// The rows of the panel: the diagrams, each followed by its views, then the documents and the presentations,
    /// each group under its heading.
    pub fn project_rows(&self) -> Vec<ProjectRow> {
        let doc = &self.doc;
        let shown = doc.open_item().clone();
        let section = |label: &str| ProjectRow {
            row: "section",
            id: String::new(),
            view: String::new(),
            label: label.to_string(),
            kind: String::new(),
            changed: false,
            open: false,
        };
        let item = |id: &ModelId, label: String, kind: String| ProjectRow {
            row: "item",
            id: id.0.clone(),
            view: String::new(),
            label,
            kind,
            changed: doc.item_changed(id),
            open: *id == shown,
        };
        let mut rows = vec![section(tr!("shell.items.diagrams"))];
        for (id, kind, name) in doc.models() {
            rows.push(item(&id, name, kind_id(kind)));
            let views = doc
                .project_ref()
                .model(&id)
                .map(|model| model.views.clone())
                .unwrap_or_default();
            for view in views {
                let open = id == shown && doc.view.as_deref() == Some(view.id.as_str());
                rows.push(ProjectRow {
                    row: "view",
                    id: id.0.clone(),
                    view: view.id,
                    label: view.name,
                    kind: String::new(),
                    changed: false,
                    open,
                });
            }
        }
        rows.push(section(tr!("shell.items.documents")));
        for (id, name) in doc.papers() {
            rows.push(item(&id, name, "paper".into()));
        }
        rows.push(section(tr!("shell.items.presentations")));
        for (id, name) in doc.presentations() {
            rows.push(item(&id, name, "presentation".into()));
        }
        rows
    }

    /// Shows diagram `id`, or view `view` of it when that is not empty. Returns `false` when `id` is no diagram of
    /// the project, which the page opens itself.
    pub fn open_model(&mut self, id: &str, view: &str) -> bool {
        let id = ModelId(id.to_string());
        if self.doc.project_ref().model(&id).is_none() {
            return false;
        }
        if self.doc.active_model != id {
            self.leave_model();
            self.doc.switch_model(&id);
        }
        self.set_view(view);
        true
    }

    /// Gives item `id` the name `name`, unless it is blank; the diagram shown changes as an undo step.
    pub fn rename_item(&mut self, id: &str, name: &str) -> bool {
        let name = name.trim().to_string();
        let id = ModelId(id.to_string());
        if name.is_empty() {
            return false;
        }
        if id == self.doc.active_model {
            self.doc
                .edit(tr!("shell.project.rename"), |diagram| diagram.name = name);
            self.prims = None;
            return true;
        }
        let mut found = false;
        self.doc.edit_project(|project| {
            if let Some(model) = project.model_mut(&id) {
                model.diagram.name = name;
                found = true;
            } else if let Some(paper) = project.paper_mut(&id) {
                paper.name = name;
                found = true;
            } else if let Some(presentation) = project.presentation_mut(&id) {
                presentation.name = name;
                found = true;
            }
        });
        found
    }

    /// Adds a copy of item `id` after the others and answers its id. A diagram's copy is shown; a document's or a
    /// presentation's is left for the page to open.
    pub fn duplicate_item(&mut self, id: &str) -> Option<String> {
        let id = ModelId(id.to_string());
        let name = self.item_name(&id)?;
        let shown = self.doc.active_model.clone();
        if !self
            .doc
            .duplicate_item(&id, tr!("shell.project.copy_name", name = name))
        {
            return None;
        }
        Some(self.after_added(&shown))
    }

    /// Adds a new item of `kind` (a diagram kind as the catalogs key it, `paper` or `presentation`) and answers its
    /// id, as the desktop's add menu does.
    pub fn add_item(&mut self, kind: &str) -> Option<String> {
        let shown = self.doc.active_model.clone();
        match kind {
            "paper" => {
                let template =
                    cardinal_paper::labels::find_template(cardinal_paper::labels::BLANK_TEMPLATE)?;
                self.doc
                    .add_paper(template.paper(ModelId::default(), tr!("paper.untitled")));
                self.say(tr!("paper.added"), Tone::Info);
            }
            "presentation" => {
                let mut presentation =
                    Presentation::new(ModelId::default(), tr!("slides.untitled"));
                presentation::edit::add_slide(&mut presentation, 0, SlideLayout::Title);
                self.doc.add_presentation(presentation);
                self.say(tr!("slides.added"), Tone::Info);
            }
            _ => {
                let kind: DiagramKind = kind_named(kind).ok()?;
                let number = self
                    .doc
                    .models()
                    .iter()
                    .filter(|(_, other, _)| *other == kind)
                    .count()
                    + 1;
                self.doc
                    .add_model(Diagram::new(kind, format!("{}_{number}", kind.label())));
                self.say(
                    tr!("shell.model_added", kind = kind.label().to_lowercase()),
                    Tone::Info,
                );
            }
        }
        Some(self.after_added(&shown))
    }

    /// What removing item `id` asks first, or `None` when it cannot be removed, said on the status line.
    pub fn removal(&mut self, id: &str) -> Option<Removal> {
        let id = ModelId(id.to_string());
        let name = self.item_name(&id)?;
        let project = self.doc.project_ref();
        let detail = if project.model(&id).is_some() {
            if project.models.len() < 2 {
                self.say(tr!("shell.model_last"), Tone::Info);
                return None;
            }
            let mut detail = if project.derived_from(&id).count() > 0 {
                tr!("shell.model_remove_derived").to_string()
            } else {
                tr!("shell.model_remove_plain").to_string()
            };
            let uses = self.doc.refs().uses_of_model(&id).len();
            if uses > 0 {
                detail = format!("{detail} {}", tr_n!("shell.model_remove_uses", uses));
            }
            detail
        } else {
            let count = project.models.len() + project.papers.len() + project.presentations.len();
            if count < 2 {
                self.say(tr!("paper.last"), Tone::Info);
                return None;
            }
            if project.paper(&id).is_some() {
                tr!("paper.remove_detail").to_string()
            } else {
                tr!("slides.remove_detail").to_string()
            }
        };
        Some(Removal {
            title: tr!("shell.model_remove_title", name = name),
            detail,
        })
    }

    /// Removes item `id`, asked first with [`Board::removal`]. Removing the diagram shown shows another.
    pub fn remove_item(&mut self, id: &str) -> bool {
        let id = ModelId(id.to_string());
        let Some(name) = self.item_name(&id) else {
            return false;
        };
        let shown = self.doc.active_model.clone();
        let removed = if self.doc.project_ref().model(&id).is_some() {
            self.doc.remove_model(&id)
        } else if self.doc.project_ref().paper(&id).is_some() {
            self.doc.remove_paper(&id)
        } else {
            self.doc.remove_presentation(&id)
        };
        if !removed {
            return false;
        }
        if self.doc.active_model != shown {
            self.leave_model();
            self.fit();
        }
        self.say(tr!("shell.model_removed", name = name), Tone::Ok);
        true
    }

    /// The name of item `id`, or `None` when the project has no such item.
    fn item_name(&self, id: &ModelId) -> Option<String> {
        self.doc
            .models()
            .into_iter()
            .map(|(model, _, name)| (model, name))
            .chain(self.doc.papers())
            .chain(self.doc.presentations())
            .find(|(item, _)| item == id)
            .map(|(_, name)| name)
    }

    /// Forgets what belongs to the diagram shown, before another is shown: the text being typed, the comparison,
    /// the review, the find bar and the gesture, and the tool goes back to selecting.
    fn leave_model(&mut self) {
        self.writing = None;
        self.review = None;
        self.compare = None;
        self.find = None;
        self.icon_target = None;
        let snap_off = self.desk.snap_off;
        self.desk = super::desk::Desk::default();
        self.desk.snap_off = snap_off;
        self.prims = None;
    }

    /// The item just added, which the document opened: a diagram is shown, a document or a presentation is closed
    /// again so the board keeps showing its diagram, and the page opens it.
    fn after_added(&mut self, shown: &ModelId) -> String {
        let added = self.doc.open_item().clone();
        let model = self.doc.active_model.clone();
        self.doc.switch_model(&model);
        if model != *shown {
            self.leave_model();
        }
        self.prims = None;
        if self.doc.needs_fit {
            self.fit();
        }
        added.0
    }
}

#[cfg(test)]
mod tests;
