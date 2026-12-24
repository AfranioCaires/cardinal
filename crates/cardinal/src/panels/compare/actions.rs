use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use cardinal_core::diff;
use cardinal_core::Diagram;
use cardinal_i18n::{tr, tr_n};
use gpui::Context;

use super::model::{model_from_path, model_of, Compare, Source};
use crate::workspace::{Tone, Workspace};

impl Workspace {
    /// Opens the comparison of the active model with its saved file, or with the first other version available.
    pub fn open_compare(&mut self, cx: &mut Context<Self>) {
        let sources = self.compare_sources();
        let Some(first) = sources.first().cloned() else {
            self.compare_file(cx);
            return;
        };
        self.compare_with(first, sources, cx);
    }

    /// Opens the comparison of the active model with the newest earlier version of its file, or says there is none
    /// and opens the usual comparison.
    pub fn open_version_history(&mut self, cx: &mut Context<Self>) {
        let sources = self.compare_sources();
        let newest = sources
            .iter()
            .find(|source| matches!(source, Source::Version { .. }))
            .cloned();
        let Some(newest) = newest else {
            self.say(
                crate::workspace::said!(tr!("compare.no_versions")),
                Tone::Info,
            );
            self.open_compare(cx);
            return;
        };
        self.compare_with(newest, sources, cx);
    }

    /// Every version the active model can be compared with: its saved file, its autosave, the newest earlier versions
    /// of its file, its snapshots and its file's git commits.
    fn compare_sources(&self) -> Vec<Source> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let mut sources = Vec::new();
        if doc.path.is_some() {
            sources.push(Source::Saved);
        }
        if crate::io::autosaved(doc.id) {
            sources.push(Source::Autosave);
        }
        #[cfg(not(target_family = "wasm"))]
        if let (Some(path), Some(root)) = (&doc.path, crate::io::versions_dir()) {
            let folder = cardinal_core::versions::folder(&root, path);
            sources.extend(
                cardinal_core::versions::list(&folder)
                    .into_iter()
                    .take(SHOWN_VERSIONS)
                    .map(|version| Source::Version {
                        path: version.path,
                        saved: version.saved,
                    }),
            );
        }
        let model = doc.active_model.clone();
        sources.extend(
            doc.project_ref()
                .snapshots
                .iter()
                .filter(|s| s.model == model)
                .map(|s| Source::Snapshot(s.id)),
        );
        #[cfg(not(target_family = "wasm"))]
        if let Some(path) = &doc.path {
            sources.extend(
                super::git::commits(path)
                    .into_iter()
                    .map(|(hash, subject)| Source::Commit { hash, subject }),
            );
        }
        sources
    }

    /// Compares the active model with the version from `source`, keeping `sources` as the choices of the menu.
    pub(super) fn compare_with(
        &mut self,
        source: Source,
        sources: Vec<Source>,
        cx: &mut Context<Self>,
    ) {
        let loaded = self.load_source(&source);
        self.compare_loaded(source, loaded, sources, cx);
    }

    /// Shows the comparison with `before`, the version already read from `source`, or says why it could not be read.
    fn compare_loaded(
        &mut self,
        source: Source,
        before: Result<Diagram, String>,
        sources: Vec<Source>,
        cx: &mut Context<Self>,
    ) {
        let before = match before {
            Ok(diagram) => diagram,
            Err(error) => {
                self.say(
                    crate::workspace::said!(tr!("compare.load_failed", error = error)),
                    Tone::Error,
                );
                cx.notify();
                return;
            }
        };
        let Some(doc) = self.doc() else { return };
        let mut compare = Compare {
            doc_id: doc.id,
            source,
            sources,
            before,
            rev: doc.rev,
            changes: Vec::new(),
            picked: HashSet::new(),
            hover: None,
            migration: false,
            dialect: match crate::panels::sql::target_of(doc) {
                crate::panels::sql::Target::Sql(d) => d,
                crate::panels::sql::Target::Prisma | crate::panels::sql::Target::Prisma8 => {
                    cardinal_sql::Dialect::PostgreSql
                }
            },
            script: None,
            lview: Rc::new(Cell::new(None)),
            rview: Rc::new(Cell::new(None)),
        };
        compare.refresh(&doc.diagram, doc.rev);
        if compare.changes.is_empty() {
            self.say(
                crate::workspace::said!(tr!("compare.identical")),
                Tone::Info,
            );
        }
        self.compare = Some(compare);
        cx.notify();
    }

    fn load_source(&self, source: &Source) -> Result<Diagram, String> {
        let doc = self.doc().ok_or_default()?;
        let model = &doc.active_model;
        match source {
            Source::Saved => {
                let path = doc.path.as_ref().ok_or_default()?;
                model_from_path(path, model)
            }
            Source::Autosave => {
                let text = crate::io::autosaved_text(doc.id).ok_or_default()?;
                let project = cardinal_core::format::read(&text).map_err(|e| e.to_string())?;
                model_of(&project, model).ok_or_default()
            }
            Source::Snapshot(id) => doc
                .project_ref()
                .snapshots
                .iter()
                .find(|s| s.id == *id)
                .map(|s| s.diagram.clone())
                .ok_or_default(),
            Source::File(path) | Source::Version { path, .. } => model_from_path(path, model),
            Source::Commit { hash, .. } => {
                let path = doc.path.as_ref().ok_or_default()?;
                commit_model(path, hash, model)
            }
        }
    }

    /// Asks for another file and compares the active model with the same model in it.
    pub(super) fn compare_file(&mut self, cx: &mut Context<Self>) {
        let sources = self
            .compare
            .as_ref()
            .map(|c| c.sources.clone())
            .unwrap_or_default();
        let dlg = rfd::AsyncFileDialog::new()
            .set_title(tr!("compare.pick_title"))
            .add_filter(
                tr!("workspace.filter_supported"),
                &crate::formats::readable_extensions(),
            );
        cx.spawn(async move |this, cx| {
            let Some(file_handle) = dlg.pick_file().await else {
                return;
            };
            #[cfg(not(target_family = "wasm"))]
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    let source = Source::File(file_handle.path().to_path_buf());
                    let mut all = sources;
                    all.push(source.clone());
                    this.compare_with(source, all, cx);
                });
            }
            #[cfg(target_family = "wasm")]
            {
                let (name, bytes) = (file_handle.file_name(), file_handle.read().await);
                if let Some(this) = this.upgrade() {
                    this.update(cx, |this, cx| {
                        let Some(model) = this.doc().map(|d| d.active_model.clone()) else {
                            return;
                        };
                        let before = super::model::model_from_bytes(bytes, &name, &model);
                        let source = Source::File(name.into());
                        let mut all = sources;
                        all.push(source.clone());
                        this.compare_loaded(source, before, all, cx);
                    });
                }
            }
        })
        .detach();
    }

    /// Undoes the chosen changes in the open document as one step, then shows what still differs.
    pub(super) fn revert_picked(&mut self, cx: &mut Context<Self>) {
        let Some(compare) = &self.compare else { return };
        let mut picks: Vec<usize> = compare.picked.iter().copied().collect();
        picks.sort_unstable();
        let picks: Vec<diff::Change> = picks
            .iter()
            .filter_map(|i| compare.changes.get(*i).cloned())
            .collect();
        if picks.is_empty() {
            return;
        }
        let before = compare.before.clone();
        let count = picks.len();
        let Some(doc) = self.doc_mut() else { return };
        doc.edit(tr!("compare.edit_label"), |diagram| {
            *diagram = diff::revert(diagram, &before, &picks)
        });
        let (now, rev) = (doc.diagram.clone(), doc.rev);
        if let Some(compare) = &mut self.compare {
            compare.picked.clear();
            compare.refresh(&now, rev);
        }
        self.inspector.invalidate();
        self.say(
            crate::workspace::said!(tr_n!("compare.reverted_n", count)),
            Tone::Ok,
        );
        cx.notify();
    }

    /// Replaces the active model with the version being compared, as one step, and closes the comparison.
    pub(super) fn restore_version(&mut self, cx: &mut Context<Self>) {
        let Some(compare) = &self.compare else { return };
        let before = compare.before.clone();
        let source = compare.source.clone();
        let Some(doc) = self.doc_mut() else { return };
        let label = source.label(doc.project_ref());
        // "Today, 14:32" reads mid-sentence as "today, 14:32" in every catalog's language.
        let mut chars = label.chars();
        let when: String = chars
            .next()
            .map(|first| first.to_lowercase().chain(chars).collect())
            .unwrap_or_default();
        doc.edit(tr!("compare.restore"), |diagram| *diagram = before);
        self.compare = None;
        self.inspector.invalidate();
        self.say(
            crate::workspace::said!(tr!("compare.restored", when = when)),
            Tone::Ok,
        );
        cx.notify();
    }
}

/// How many of a file's earlier versions the source menu offers, newest first.
#[cfg(not(target_family = "wasm"))]
const SHOWN_VERSIONS: usize = 20;

/// The model `id` in the file at `path` as of git commit `hash`.
#[cfg(not(target_family = "wasm"))]
fn commit_model(
    path: &std::path::Path,
    hash: &str,
    id: &cardinal_core::project::ModelId,
) -> Result<Diagram, String> {
    let bytes = super::git::show(path, hash)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    super::model::model_from_bytes(bytes, &name, id)
}

#[cfg(target_family = "wasm")]
fn commit_model(
    _: &std::path::Path,
    _: &str,
    _: &cardinal_core::project::ModelId,
) -> Result<Diagram, String> {
    Err(tr!("compare.no_files").to_string())
}

/// `None` read as an error with no message of its own; the caller's message says what failed.
trait OrDefault<T> {
    fn ok_or_default(self) -> Result<T, String>;
}

impl<T> OrDefault<T> for Option<T> {
    fn ok_or_default(self) -> Result<T, String> {
        self.ok_or_else(|| tr!("compare.unavailable").to_string())
    }
}
