//! The comparison of the open model with another version of it, as the desktop's (`panels/compare`): the older
//! version and the model as it is now side by side, with the list of differences between them. Chosen differences
//! are undone in one step.

use std::collections::{HashMap, HashSet};

use cardinal_core::diff::{self, Change};
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{format, layout, Diagram, ElementId, ElementKind, Point};
use cardinal_editor::geometry::HIT_PX;
use cardinal_editor::sql;
use cardinal_i18n::{tr, tr_n};
use cardinal_scene::scene::{self, Paint};
use cardinal_sql::{Dialect, Severity};
use serde::Serialize;

use super::desk::Tone;
use super::review::fit;
use super::Board;
use crate::{palette, shapes, Shape};

/// How far the ring around a changed element stands out from it, in diagram units, as the desktop draws it.
const MARK_OUT: f32 = 5.0;

/// Where the version compared with the open model comes from.
#[derive(Clone, Debug, PartialEq)]
enum Source {
    /// The document as it was opened or last saved.
    Saved,
    /// A version marked inside the project, by id.
    Snapshot(u32),
    /// Another file the user picked, by name.
    File(String),
}

impl Source {
    fn label(&self, project: &Project) -> String {
        match self {
            Source::Saved => tr!("compare.source_saved").to_string(),
            Source::Snapshot(id) => project
                .snapshots
                .iter()
                .find(|snapshot| snapshot.id == *id)
                .map_or_else(String::new, |snapshot| {
                    tr!("compare.source_snapshot", label = snapshot.label)
                }),
            Source::File(name) => name.clone(),
        }
    }
}

/// An open comparison.
pub(super) struct Compare {
    source: Source,
    /// Every source the menu offers, gathered when the comparison opened.
    sources: Vec<Source>,
    before: Diagram,
    changes: Vec<Change>,
    /// Indexes into `changes` chosen to be undone.
    picked: HashSet<usize>,
    /// The element under the pointer in either pane or in the list.
    hover: Option<ElementId>,
    /// The size of one pane in pixels, which both share.
    pane: (f32, f32),
    /// Shows the migration script in the middle column instead of the list.
    migration: bool,
    dialect: Dialect,
}

impl Compare {
    fn refresh(&mut self, now: &Diagram) {
        let fresh = diff::diff(&self.before, now);
        self.picked = diff::kept_picks(&self.changes, &self.picked, &fresh);
        self.changes = fresh;
    }

    /// One pane: `diagram` fitted, the hovered element lit, and the rings around the elements `keep` marks.
    fn pane(
        &self,
        diagram: &Diagram,
        keep: fn(&Change) -> bool,
        dark: bool,
        label: String,
    ) -> ComparePane {
        let lit: HashSet<ElementId> = self.hover.into_iter().collect();
        let prims = scene::build(
            diagram,
            &Paint {
                highlight: &lit,
                dim_others: !lit.is_empty(),
                keep_ink: true,
                ..Paint::plain(palette(dark))
            },
        );
        let view = fit(diagram, self.pane);
        let [_, _, zoom] = view;
        let marks = self
            .changes
            .iter()
            .filter(|change| keep(change))
            .filter_map(|change| {
                let element = diagram
                    .get(change.id())
                    .filter(|e| !matches!(e.kind, ElementKind::Cardinality(_)))?;
                let ring = layout::drawn_bounds(element).inflate(MARK_OUT);
                Some(Ring {
                    kind: kind_of(change),
                    rect: [ring.x, ring.y, ring.w, ring.h],
                })
            })
            .collect();
        let mut images = HashMap::new();
        ComparePane {
            label,
            view,
            shapes: shapes(
                &prims,
                scene::bounds_of(diagram, &prims).inflate(1.0),
                zoom,
                &mut images,
            ),
            marks,
        }
    }
}

fn kind_of(change: &Change) -> &'static str {
    match change {
        Change::Added(_) => "added",
        Change::Removed(_) => "removed",
        Change::Changed(..) => "changed",
    }
}

/// The ring around a changed element: `added`, `removed` or `changed`, and its rectangle in diagram units.
#[derive(Serialize, Debug)]
pub struct Ring {
    kind: &'static str,
    rect: [f32; 4],
}

#[derive(Serialize, Debug)]
pub struct ComparePane {
    label: String,
    /// `[ox, oy, zoom]`, as [`Board::view`].
    view: [f32; 3],
    shapes: Vec<Shape>,
    marks: Vec<Ring>,
}

#[derive(Serialize, Debug)]
pub struct SourceRow {
    label: String,
    chosen: bool,
}

#[derive(Serialize, Debug)]
pub struct DifferenceRow {
    /// `added`, `removed` or `changed`.
    kind: &'static str,
    mark: &'static str,
    message: String,
    picked: bool,
    lit: bool,
}

#[derive(Serialize, Debug)]
pub struct DialectRow {
    label: String,
    name: &'static str,
    chosen: bool,
}

#[derive(Serialize, Debug)]
pub struct Problem {
    /// `error`, `warning` or `info`.
    severity: &'static str,
    message: String,
}

/// The middle column in migration mode: the dialect, what the script destroys, the script and ways to take it.
#[derive(Serialize, Debug)]
pub struct MigrationSheet {
    title: String,
    hint: String,
    dialects: Vec<DialectRow>,
    problems: Vec<Problem>,
    text: String,
    /// Said in place of the script when no table, column or key changed.
    empty: Option<String>,
    copy: String,
    save: String,
}

/// Everything the comparison screen shows, with its words translated.
#[derive(Serialize, Debug)]
pub struct CompareSheet {
    title: String,
    with: String,
    source: String,
    sources: Vec<SourceRow>,
    other_file: String,
    revert: String,
    picked: usize,
    close: String,
    left: ComparePane,
    right: ComparePane,
    heading: String,
    rows: Vec<DifferenceRow>,
    /// The words of the button that shows the migration script or the list, when both versions are data models.
    migration_toggle: Option<String>,
    migration: Option<MigrationSheet>,
}

/// The model `id` of `project`, or its first model when it has no model with that id.
fn model_of(project: &Project, id: &ModelId) -> Option<Diagram> {
    project
        .models
        .iter()
        .find(|model| &model.id == id)
        .or_else(|| project.models.first())
        .map(|model| model.diagram.clone())
}

impl Board {
    /// Keeps the document as it is now as the saved version a comparison offers first.
    pub(super) fn keep_saved(&mut self) {
        self.saved = self.doc.project();
    }

    /// Opens the comparison of the open model with its first marked version, or with its saved version when it has
    /// none, as the desktop's web build does: it has no saved file to offer first.
    pub fn open_compare(&mut self) -> bool {
        let model = self.doc.active_model.clone();
        let mut sources = vec![Source::Saved];
        sources.extend(
            self.doc
                .project_ref()
                .snapshots
                .iter()
                .filter(|snapshot| snapshot.model == model)
                .map(|snapshot| Source::Snapshot(snapshot.id)),
        );
        let first = usize::from(sources.len() > 1);
        self.compare_source(first, sources)
    }

    pub fn comparing(&self) -> bool {
        self.compare.is_some()
    }

    /// Compares with source number `index` of the menu.
    pub fn compare_with(&mut self, index: usize) -> bool {
        let Some(sources) = self.compare.as_ref().map(|compare| compare.sources.clone()) else {
            return false;
        };
        self.compare_source(index, sources)
    }

    fn compare_source(&mut self, index: usize, sources: Vec<Source>) -> bool {
        let Some(source) = sources.get(index).cloned() else {
            return false;
        };
        let model = &self.doc.active_model;
        let before = match &source {
            Source::Saved => model_of(&self.saved, model),
            Source::Snapshot(id) => self
                .doc
                .project_ref()
                .snapshots
                .iter()
                .find(|snapshot| snapshot.id == *id)
                .map(|snapshot| snapshot.diagram.clone()),
            Source::File(_) => self
                .compare
                .as_ref()
                .filter(|compare| compare.source == source)
                .map(|compare| compare.before.clone()),
        };
        let Some(before) = before else {
            self.say(
                tr!("compare.load_failed", error = tr!("compare.unavailable")),
                Tone::Error,
            );
            return false;
        };
        self.show_compare(source, before, sources);
        true
    }

    /// Compares with the same model in the file `name` of `bytes`, in any format the core reads.
    pub fn compare_file(&mut self, name: &str, bytes: Vec<u8>) -> bool {
        let read = crate::shell::import_of(name, bytes).and_then(|imported| {
            let text = imported
                .into_iter()
                .next()
                .map(|imported| imported.text)
                .ok_or_else(|| tr!("compare.empty_file").to_string())?;
            let project = format::read(&text).map_err(|error| error.to_string())?;
            model_of(&project, &self.doc.active_model)
                .ok_or_else(|| tr!("compare.empty_file").to_string())
        });
        let before = match read {
            Ok(before) => before,
            Err(error) => {
                self.say(tr!("compare.load_failed", error = error), Tone::Error);
                return false;
            }
        };
        let source = Source::File(name.to_string());
        let mut sources = self
            .compare
            .as_ref()
            .map(|compare| compare.sources.clone())
            .unwrap_or_else(|| vec![Source::Saved]);
        sources.retain(|other| *other != source);
        sources.push(source.clone());
        self.show_compare(source, before, sources);
        true
    }

    fn show_compare(&mut self, source: Source, before: Diagram, sources: Vec<Source>) {
        let (pane, migration, dialect) = self.compare.as_ref().map_or(
            ((0.0, 0.0), false, sql::migration_dialect(&self.doc)),
            |compare| (compare.pane, compare.migration, compare.dialect),
        );
        let mut compare = Compare {
            source,
            sources,
            before,
            changes: Vec::new(),
            picked: HashSet::new(),
            hover: None,
            pane,
            migration,
            dialect,
        };
        compare.refresh(&self.doc.diagram);
        if compare.changes.is_empty() {
            self.say(tr!("compare.identical"), Tone::Info);
        }
        self.compare = Some(compare);
    }

    /// Tells the comparison how big each of its two panes is, in pixels.
    pub fn set_compare_pane(&mut self, w: f32, h: f32) {
        if let Some(compare) = &mut self.compare {
            compare.pane = (w, h);
        }
    }

    /// The comparison screen, or `None` when no comparison is open.
    pub fn compare_sheet(&self, dark: bool) -> Option<CompareSheet> {
        let compare = self.compare.as_ref()?;
        let project = self.doc.project_ref();
        let now = &self.doc.diagram;
        let source = compare.source.label(project);
        let left = compare.pane(
            &compare.before,
            |change| !matches!(change, Change::Added(_)),
            dark,
            tr!("compare.pane_before", source = source),
        );
        let right = compare.pane(
            now,
            |change| !matches!(change, Change::Removed(_)),
            dark,
            tr!("compare.pane_now").to_string(),
        );
        let heading = if compare.changes.is_empty() {
            tr!("compare.no_changes").to_string()
        } else {
            tr_n!("compare.changes_heading", compare.changes.len())
        };
        let migratable = sql::migratable(&compare.before, now);
        let migration_toggle = migratable.then(|| {
            if compare.migration {
                tr!("compare.migration_hide")
            } else {
                tr!("compare.migration_show")
            }
            .to_string()
        });
        let migration = (migratable && compare.migration).then(|| {
            let ddl = sql::migration(&compare.before, now, compare.dialect);
            MigrationSheet {
                title: tr!("compare.migration_title").to_string(),
                hint: tr!("compare.migration_hint").to_string(),
                dialects: Dialect::ALL
                    .into_iter()
                    .map(|dialect| DialectRow {
                        label: dialect.label().to_string(),
                        name: dialect.name(),
                        chosen: dialect == compare.dialect,
                    })
                    .collect(),
                problems: ddl
                    .problems
                    .iter()
                    .map(|problem| Problem {
                        severity: match problem.severity {
                            Severity::Error => "error",
                            Severity::Warning => "warning",
                            Severity::Info => "info",
                        },
                        message: problem.message.clone(),
                    })
                    .collect(),
                empty: ddl
                    .text
                    .trim()
                    .is_empty()
                    .then(|| tr!("compare.migration_empty").to_string()),
                text: ddl.text,
                copy: tr!("compare.migration_copy").to_string(),
                save: tr!("compare.migration_save").to_string(),
            }
        });
        Some(CompareSheet {
            migration_toggle,
            migration,
            title: tr!("compare.title").to_string(),
            with: tr!("compare.with").to_string(),
            sources: compare
                .sources
                .iter()
                .map(|option| SourceRow {
                    label: option.label(project),
                    chosen: *option == compare.source,
                })
                .collect(),
            source,
            other_file: tr!("compare.source_file").to_string(),
            revert: tr!("compare.revert_picked", count = compare.picked.len()),
            picked: compare.picked.len(),
            close: tr!("compare.close").to_string(),
            left,
            right,
            heading,
            rows: compare
                .changes
                .iter()
                .enumerate()
                .map(|(i, change)| DifferenceRow {
                    kind: kind_of(change),
                    mark: change.mark(),
                    message: change.describe(&compare.before, now),
                    picked: compare.picked.contains(&i),
                    lit: compare.hover == Some(change.id()),
                })
                .collect(),
        })
    }

    /// Chooses difference number `index` to be undone, or takes it back.
    pub fn compare_pick(&mut self, index: usize) -> bool {
        let Some(compare) = &mut self.compare else {
            return false;
        };
        if index >= compare.changes.len() {
            return false;
        }
        if !compare.picked.remove(&index) {
            compare.picked.insert(index);
        }
        true
    }

    /// Lights the element of difference number `index`, or nothing for a negative one. `true` when that changes
    /// what is lit.
    pub fn compare_hover_row(&mut self, index: i32) -> bool {
        let Some(compare) = &self.compare else {
            return false;
        };
        let hover = usize::try_from(index)
            .ok()
            .and_then(|i| compare.changes.get(i))
            .map(Change::id);
        self.set_compare_hover(hover)
    }

    /// Lights the element under pixel (`x`, `y`) of the older pane (`left`) or of the one as it is now.
    pub fn compare_hover(&mut self, left: bool, x: f32, y: f32) -> bool {
        let Some(compare) = &self.compare else {
            return false;
        };
        let diagram = if left {
            &compare.before
        } else {
            &self.doc.diagram
        };
        let [ox, oy, zoom] = fit(diagram, compare.pane);
        let point = Point::new((x - ox) / zoom, (y - oy) / zoom);
        let hover = layout::hit(diagram, point, HIT_PX / zoom).map(|hit| hit.id());
        self.set_compare_hover(hover)
    }

    fn set_compare_hover(&mut self, hover: Option<ElementId>) -> bool {
        let Some(compare) = &mut self.compare else {
            return false;
        };
        if compare.hover == hover {
            return false;
        }
        compare.hover = hover;
        true
    }

    /// Undoes the chosen differences in the document as one step, then shows what still differs.
    pub fn revert_compared(&mut self) -> bool {
        let Some(compare) = &self.compare else {
            return false;
        };
        let mut picks: Vec<usize> = compare.picked.iter().copied().collect();
        picks.sort_unstable();
        let picks: Vec<Change> = picks
            .iter()
            .filter_map(|i| compare.changes.get(*i).cloned())
            .collect();
        if picks.is_empty() || self.doc.read_only {
            return false;
        }
        let before = compare.before.clone();
        let count = picks.len();
        self.doc.edit(tr!("compare.edit_label"), |diagram| {
            *diagram = diff::revert(diagram, &before, &picks);
        });
        let now = self.doc.diagram.clone();
        if let Some(compare) = &mut self.compare {
            compare.picked.clear();
            compare.refresh(&now);
        }
        self.say(tr_n!("compare.reverted_n", count), Tone::Ok);
        true
    }

    /// Shows the migration script in the middle column, or the list again.
    pub fn compare_migration(&mut self, shown: bool) -> bool {
        let Some(compare) = &mut self.compare else {
            return false;
        };
        compare.migration = shown;
        true
    }

    /// Writes the migration script in the dialect named `name` (`postgresql`, `sqlite`…).
    pub fn compare_dialect(&mut self, name: &str) -> bool {
        let Some(compare) = &mut self.compare else {
            return false;
        };
        let Some(dialect) = Dialect::ALL.into_iter().find(|d| d.name() == name) else {
            return false;
        };
        compare.dialect = dialect;
        true
    }

    /// The migration script to copy, saying it was copied; `None` when no comparison is open or it is empty.
    pub fn compare_script(&mut self, copied: bool) -> Option<String> {
        let compare = self.compare.as_ref()?;
        let text = sql::migration(&compare.before, &self.doc.diagram, compare.dialect).text;
        if text.trim().is_empty() {
            return None;
        }
        if copied {
            self.say(tr!("compare.migration_copied"), Tone::Ok);
        }
        Some(text)
    }

    pub fn close_compare(&mut self) {
        self.compare = None;
    }
}

#[cfg(test)]
mod tests;
