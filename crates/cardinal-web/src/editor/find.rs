//! The find bar and the views of the desktop canvas (`canvas/find.rs`, `canvas/replace.rs`, `shell/views.rs`): the
//! matches, or the members of the view shown, are drawn at full strength while the rest fades.

use std::collections::HashSet;

use cardinal_core::layout;
use cardinal_core::project::ModelId;
use cardinal_core::ElementId;
use cardinal_editor::find::{count_in, hits, rewrite};
use cardinal_editor::selection::expand;
use cardinal_i18n::{tr, tr_n};
use serde::Serialize;

use super::desk::Tone;
use super::Board;

/// The open find bar.
pub(super) struct Find {
    query: String,
    hits: Vec<(ModelId, ElementId)>,
    /// Index into `hits` of the match on screen.
    at: usize,
    /// Searches every model of the project instead of only the active one.
    all: bool,
}

/// What the find bar shows past its fields.
#[derive(Serialize, Debug, PartialEq)]
pub struct FindBar {
    /// "3 of 7", or that nothing matches; empty before anything is typed.
    count: String,
    /// Whether the project has other models to search.
    many: bool,
    all: bool,
}

/// A view of the shown diagram, as the project's list offers it.
#[derive(Serialize, Debug, PartialEq)]
pub struct ViewEntry {
    id: String,
    name: String,
    on: bool,
}

impl Board {
    /// Searches the shown model, or the whole project with `all`, for every word of `query` and shows the first match.
    pub fn find(&mut self, query: &str, all: bool) -> FindBar {
        self.find_keeping(query.to_string(), all, 0)
    }

    fn find_keeping(&mut self, query: String, all: bool, at: usize) -> FindBar {
        let found = hits(&self.doc, &query, all);
        self.find = Some(Find {
            at: at.min(found.len().saturating_sub(1)),
            hits: found,
            query,
            all,
        });
        self.show_hit();
        self.find_bar()
    }

    /// Shows the match `delta` places on, wrapping around at both ends.
    pub fn find_step(&mut self, delta: i32) -> FindBar {
        if let Some(find) = &mut self.find {
            if let Ok(count) = i32::try_from(find.hits.len()) {
                if count > 0 {
                    let at = i32::try_from(find.at).unwrap_or(0);
                    find.at = usize::try_from((at + delta).rem_euclid(count)).unwrap_or(0);
                }
            }
        }
        self.show_hit();
        self.find_bar()
    }

    pub fn close_find(&mut self) {
        if self.find.take().is_some() {
            self.prims = None;
        }
    }

    pub fn find_bar(&self) -> FindBar {
        let (count, all) = match &self.find {
            Some(find) if !find.query.trim().is_empty() => (
                match find.hits.len() {
                    0 => tr!("canvas.find_none").to_string(),
                    n => tr!("canvas.find_count", at = find.at + 1, n = n),
                },
                find.all,
            ),
            Some(find) => (String::new(), find.all),
            None => (String::new(), false),
        };
        FindBar {
            count,
            many: self.doc.models().len() > 1,
            all,
        }
    }

    /// Centres the match on screen, switching models when it is in another one.
    fn show_hit(&mut self) {
        self.prims = None;
        let Some((model, id)) = self.find.as_ref().and_then(|f| f.hits.get(f.at).cloned()) else {
            return;
        };
        if self.doc.active_model != model {
            self.doc.switch_model(&model);
        }
        self.reveal(id);
    }

    /// Selects element `id`, unless it is locked, and centres it at a zoom of at least 90 %.
    fn reveal(&mut self, id: ElementId) {
        let Some((rect, locked)) = self.doc.diagram.get(id).map(|element| {
            (
                layout::element_rect(&self.doc.diagram, element),
                element.locked,
            )
        }) else {
            return;
        };
        self.doc.select(if locked { Vec::new() } else { vec![id] });
        self.doc.zoom = self.doc.zoom.max(0.9);
        let (top, bottom) = self.covered;
        let height = self.size.1 - top - bottom;
        self.doc.ox = self.size.0 / 2.0 - (rect.x + rect.w / 2.0) * self.doc.zoom;
        self.doc.oy = top + height / 2.0 - (rect.y + rect.h / 2.0) * self.doc.zoom;
    }

    /// Replaces the search text in the match on screen, as one undo step, then shows the next match.
    pub fn replace_one(&mut self, with: &str) -> FindBar {
        let Some(find) = &self.find else {
            return self.find_bar();
        };
        let term = find.query.trim().to_string();
        let Some((model, id)) = find.hits.get(find.at).cloned() else {
            return self.find_bar();
        };
        if term.is_empty() {
            return self.find_bar();
        }
        let holds = self
            .doc
            .diagram
            .get(id)
            .is_some_and(|e| rewrite(&mut e.clone(), &term, with));
        if self.doc.active_model != model || !holds {
            return self.find_step(1);
        }
        self.doc.edit(tr!("canvas.edit.replace"), |diagram| {
            if let Some(element) = diagram.get_mut(id) {
                rewrite(element, &term, with);
            }
        });
        self.after_replace()
    }

    /// Replaces the search text everywhere the bar searches, one undo step per model, and says how many elements
    /// changed.
    pub fn replace_all(&mut self, with: &str) -> FindBar {
        let Some(find) = &self.find else {
            return self.find_bar();
        };
        let term = find.query.trim().to_string();
        if term.is_empty() {
            return self.find_bar();
        }
        let models: Vec<ModelId> = if find.all {
            self.doc.models().into_iter().map(|(id, _, _)| id).collect()
        } else {
            vec![self.doc.active_model.clone()]
        };
        let mut total = 0;
        for model in models {
            let Some(diagram) = self.doc.model_diagram(&model) else {
                continue;
            };
            let count = count_in(diagram, &term);
            if count == 0 {
                continue;
            }
            let mut next = diagram.clone();
            for element in &mut next.elements {
                rewrite(element, &term, with);
            }
            self.doc
                .replace_model(&model, tr!("canvas.edit.replace"), next);
            total += count;
        }
        match total {
            0 => self.say(tr!("canvas.replace_none"), Tone::Info),
            n => self.say(tr_n!("canvas.replaced_n", n), Tone::Ok),
        }
        self.after_replace()
    }

    fn after_replace(&mut self) -> FindBar {
        let Some(find) = &self.find else {
            return self.find_bar();
        };
        let (query, all, at) = (find.query.clone(), find.all, find.at);
        self.find_keeping(query, all, at)
    }

    /// The matches in the shown model, or the elements of the view shown, which the canvas draws at full strength.
    pub(super) fn highlight(&self) -> Option<HashSet<ElementId>> {
        let found: HashSet<ElementId> = self
            .find
            .iter()
            .flat_map(|find| &find.hits)
            .filter(|(model, _)| *model == self.doc.active_model)
            .map(|(_, id)| *id)
            .collect();
        if !found.is_empty() {
            return Some(found);
        }
        self.view_set()
    }

    /// The elements of the view shown, or `None` when the whole diagram is.
    pub(super) fn view_set(&self) -> Option<HashSet<ElementId>> {
        let id = self.doc.view.as_ref()?;
        let model = self.doc.project_ref().model(&self.doc.active_model)?;
        let view = model.views.iter().find(|view| &view.id == id)?;
        Some(expand(&self.doc.diagram, &view.members))
    }

    /// The views of the shown diagram.
    pub fn views(&self) -> Vec<ViewEntry> {
        let Some(model) = self.doc.project_ref().model(&self.doc.active_model) else {
            return Vec::new();
        };
        model
            .views
            .iter()
            .map(|view| ViewEntry {
                id: view.id.clone(),
                name: view.name.clone(),
                on: self.doc.view.as_deref() == Some(view.id.as_str()),
            })
            .collect()
    }

    /// Shows view `id`, or the whole diagram for an empty one, fitted to the canvas.
    pub fn set_view(&mut self, id: &str) {
        self.doc.view = (!id.is_empty()).then(|| id.to_string());
        self.prims = None;
        self.fit();
    }

    /// Deletes the view shown and goes back to the whole diagram.
    pub fn remove_view(&mut self) -> bool {
        let Some(id) = self.doc.view.take() else {
            return false;
        };
        let model = self.doc.active_model.clone();
        self.doc.edit_project(|project| {
            if let Some(target) = project.model_mut(&model) {
                target.views.retain(|view| view.id != id);
            }
        });
        self.prims = None;
        self.say(tr!("shell.view_removed"), Tone::Info);
        true
    }
}

#[cfg(test)]
mod tests;
