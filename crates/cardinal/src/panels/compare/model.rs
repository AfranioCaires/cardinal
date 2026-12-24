use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use cardinal_core::diff::{self, Change};
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{Diagram, ElementId};
use cardinal_i18n::tr;

use crate::render::paint::View;

/// Where the version compared with the open diagram comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// The document's file as last saved.
    Saved,
    /// The copy kept in the autosave area.
    Autosave,
    /// An earlier version of the document's file kept on disk, with when it was replaced in seconds since the Unix
    /// epoch.
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    Version { path: PathBuf, saved: u64 },
    /// A version marked inside the project, by id.
    Snapshot(u32),
    /// Another file picked by the user.
    File(PathBuf),
    /// The document's file as committed to git, by abbreviated hash.
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    Commit { hash: String, subject: String },
}

impl Source {
    /// Short name of the source for the header and the source menu.
    pub fn label(&self, project: &Project) -> String {
        match self {
            Source::Saved => tr!("compare.source_saved").to_string(),
            Source::Autosave => tr!("compare.source_autosave").to_string(),
            Source::Version { saved, .. } => when(*saved),
            Source::Snapshot(id) => project
                .snapshots
                .iter()
                .find(|s| s.id == *id)
                .map_or_else(String::new, |s| {
                    tr!("compare.source_snapshot", label = s.label)
                }),
            Source::File(path) => path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().to_string()),
            Source::Commit { hash, subject } => format!("{hash} · {subject}"),
        }
    }
}

/// When a version was saved, in local time: today's and yesterday's by the hour, older ones by the day.
fn when(saved: u64) -> String {
    let Some(saved) = i64::try_from(saved)
        .ok()
        .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
    else {
        return String::new();
    };
    let saved = saved.with_timezone(&chrono::Local);
    let time = saved.format("%H:%M").to_string();
    let today = chrono::Local::now().date_naive();
    let day = saved.date_naive();
    if day == today {
        return tr!("compare.version_today", time = time);
    }
    if today.pred_opt() == Some(day) {
        return tr!("compare.version_yesterday", time = time);
    }
    tr!(
        "compare.version_on",
        day = saved.format("%d"),
        month = saved.format("%m"),
        time = time
    )
}

/// An open comparison between a version of the active model and the model as it is now.
pub struct Compare {
    /// Id of the document compared, which stays valid if tabs are reordered.
    pub doc_id: u64,
    pub source: Source,
    /// Every source that can be picked for this document, gathered when the comparison opened.
    pub sources: Vec<Source>,
    pub before: Diagram,
    /// Revision of the document the changes were computed against.
    pub rev: u64,
    pub changes: Vec<Change>,
    /// Indexes into `changes` chosen to be undone.
    pub picked: HashSet<usize>,
    /// Element under the pointer in either pane or in the list.
    pub hover: Option<ElementId>,
    /// Shows the migration script in the middle column instead of the change list.
    pub migration: bool,
    /// The dialect the migration script is written in.
    pub dialect: cardinal_sql::Dialect,
    /// The last migration script, with the revision and dialect it was made for.
    pub(super) script: Option<(u64, cardinal_sql::Dialect, cardinal_sql::Ddl)>,
    pub(super) lview: Rc<Cell<Option<View>>>,
    pub(super) rview: Rc<Cell<Option<View>>>,
}

impl Compare {
    /// Recomputes the changes from `before` to `now` and forgets choices that no longer point at the same change.
    pub(super) fn refresh(&mut self, now: &Diagram, rev: u64) {
        let old: Vec<Change> = self
            .picked
            .iter()
            .filter_map(|i| self.changes.get(*i).cloned())
            .collect();
        self.changes = diff::diff(&self.before, now);
        self.picked = self
            .changes
            .iter()
            .enumerate()
            .filter(|(_, c)| old.contains(c))
            .map(|(i, _)| i)
            .collect();
        self.rev = rev;
    }
}

/// The model `id` in `project`, or its first model when the project has no model with that id.
pub(super) fn model_of(project: &Project, id: &ModelId) -> Option<Diagram> {
    project
        .models
        .iter()
        .find(|m| &m.id == id)
        .or_else(|| project.models.first())
        .map(|m| m.diagram.clone())
}

/// The model `id` from the file contents `bytes`, read as any format Cardinal opens.
pub(super) fn model_from_bytes(
    bytes: Vec<u8>,
    name: &str,
    id: &ModelId,
) -> Result<Diagram, String> {
    let mut next = 0;
    let docs = crate::io::open_bytes(bytes, name, None, &mut next).map_err(|e| format!("{e:#}"))?;
    let doc = docs
        .first()
        .ok_or_else(|| tr!("compare.empty_file").to_string())?;
    Ok(model_of(doc.project_ref(), id).unwrap_or_else(|| doc.diagram.clone()))
}

/// The model `id` from the file at `path`.
#[cfg(not(target_family = "wasm"))]
pub(super) fn model_from_path(path: &Path, id: &ModelId) -> Result<Diagram, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    model_from_bytes(bytes, &name, id)
}

/// The model `id` from the file at `path`; the web build has no file system.
#[cfg(target_family = "wasm")]
pub(super) fn model_from_path(_path: &Path, _id: &ModelId) -> Result<Diagram, String> {
    Err(tr!("compare.no_files").to_string())
}
