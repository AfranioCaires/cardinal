//! Project: the saved document that holds several related models.
//!
//! A [`Project`] contains [`Model`]s (each wrapping one [`Diagram`]), the
//! [`ModelLink`]s that record conceptual to logical derivations, plus comments,
//! snapshots, custom icons and app settings. Ids are small strings or integers allocated by the
//! `next_*` methods; removing a model also removes everything that referenced it.
//! [`crate::format`] reads and writes this type.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::convert::DecisionKey;
use crate::geom::Rect;
use crate::model::{Diagram, ElementId};
use crate::paper::{BlockId, Paper};
use crate::presentation::Presentation;

/// Identifier of a model inside a project, generated as `m1`, `m2`, ...
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ModelId(pub String);

impl std::fmt::Display for ModelId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A diagram in a project, with its saved views.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    pub id: ModelId,
    pub diagram: Diagram,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<View>,
}

/// A named subset of a model's elements, shown with its own positions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub id: String,
    pub name: String,
    /// Elements shown in this view.
    pub members: Vec<ElementId>,
    /// Per-view bounds that override the model's own; elements missing here keep theirs.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub positions: BTreeMap<ElementId, Rect>,
}

/// Derivation of a logical model from a conceptual one, kept so [`crate::sync`] can re-run it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelLink {
    /// The conceptual source model.
    pub from: ModelId,
    /// The generated logical model.
    pub to: ModelId,
    /// The user's answers to conversion decisions, as option indices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<(DecisionKey, usize)>,
    /// For each logical table in `to`, the conceptual elements it came from. Tables added by hand are absent.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub trace: BTreeMap<ElementId, Vec<ElementId>>,
    /// Logical diagram exactly as the last sync or conversion produced it, the common ancestor of the merge. `None` in projects saved before it existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline: Option<Diagram>,
    /// The trace that goes with `baseline`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub baseline_trace: BTreeMap<ElementId, Vec<ElementId>>,
}

/// A review comment pinned to a model, an element or a canvas position.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comment {
    /// Unique within the project; allocated by [`Project::next_comment_id`].
    pub id: u32,
    pub model: ModelId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<ElementId>,
    /// The block it is pinned to when `model` names a paper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<BlockId>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    pub text: String,
    /// RFC 3339 timestamp. Empty when unknown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub created: String,
    #[serde(default)]
    pub resolved: bool,
    /// Id of the comment this one answers, forming a thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<u32>,
    /// Canvas position `[x, y]` for a pin that is not attached to an element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f32; 2]>,
}

/// A labeled full copy of a model's diagram that the user can restore later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub id: u32,
    pub model: ModelId,
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub created: String,
    pub diagram: Diagram,
}

/// An icon the user brought into the project, shown by the elements whose icon is [`crate::extra::custom_icon_id`]
/// of its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomIcon {
    /// Unique within the project, ignoring case.
    pub name: String,
    /// The SVG document, at most [`MAX_ICON_BYTES`] long.
    pub svg: String,
}

/// Longest SVG text a custom icon may have, so a shared project stays small.
pub const MAX_ICON_BYTES: usize = 256 * 1024;

/// Why a text cannot become a custom icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconProblem {
    /// It is longer than [`MAX_ICON_BYTES`].
    TooLarge,
    /// It holds no `<svg` element.
    NotSvg,
}

/// Checks that `svg` may become a custom icon: an SVG document no longer than [`MAX_ICON_BYTES`]. Whether it draws is
/// up to the renderer.
pub fn check_icon(svg: &str) -> Result<(), IconProblem> {
    if svg.len() > MAX_ICON_BYTES {
        return Err(IconProblem::TooLarge);
    }
    if !svg.contains("<svg") {
        return Err(IconProblem::NotSvg);
    }
    Ok(())
}

/// The whole saved document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    pub models: Vec<Model>,
    /// Documents, sharing the model id space.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub papers: Vec<Paper>,
    /// Slide decks, sharing the model id space.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presentations: Vec<Presentation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<ModelLink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub snapshots: Vec<Snapshot>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub icons: Vec<CustomIcon>,
    /// Free-form per-project settings owned by the app; unknown keys must be preserved.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, serde_json::Value>,
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            author: String::new(),
            notes: String::new(),
            models: Vec::new(),
            papers: Vec::new(),
            presentations: Vec::new(),
            links: Vec::new(),
            comments: Vec::new(),
            snapshots: Vec::new(),
            icons: Vec::new(),
            settings: BTreeMap::new(),
        }
    }

    /// Creates a project named after `diagram` that contains it as its only model.
    pub fn single(diagram: Diagram) -> Self {
        let mut project = Self::new(diagram.name.clone());
        project.author = diagram.author.clone();
        project.add_model(diagram);
        project
    }

    /// Next free `m<N>` id, one above the highest in use by a model, a paper or a presentation.
    pub fn next_model_id(&self) -> ModelId {
        let highest = self
            .models
            .iter()
            .map(|m| &m.id)
            .chain(self.papers.iter().map(|p| &p.id))
            .chain(self.presentations.iter().map(|p| &p.id))
            .filter_map(|id| id.0.strip_prefix('m')?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        ModelId(format!("m{}", highest + 1))
    }

    /// Appends a model and returns its new id.
    pub fn add_model(&mut self, diagram: Diagram) -> ModelId {
        let id = self.next_model_id();
        self.models.push(Model {
            id: id.clone(),
            diagram,
            views: Vec::new(),
        });
        id
    }

    /// Appends an empty paper and returns its new id.
    pub fn add_paper(&mut self, name: impl Into<String>) -> ModelId {
        let id = self.next_model_id();
        self.papers.push(Paper::new(id.clone(), name));
        id
    }

    pub fn paper(&self, id: &ModelId) -> Option<&Paper> {
        self.papers.iter().find(|p| &p.id == id)
    }
    pub fn paper_mut(&mut self, id: &ModelId) -> Option<&mut Paper> {
        self.papers.iter_mut().find(|p| &p.id == id)
    }

    /// Removes a paper together with its comments. Diagram blocks elsewhere are untouched.
    pub fn remove_paper(&mut self, id: &ModelId) {
        self.papers.retain(|p| &p.id != id);
        self.comments.retain(|c| &c.model != id);
    }

    pub fn model(&self, id: &ModelId) -> Option<&Model> {
        self.models.iter().find(|m| &m.id == id)
    }
    pub fn model_mut(&mut self, id: &ModelId) -> Option<&mut Model> {
        self.models.iter_mut().find(|m| &m.id == id)
    }

    /// Removes a model together with the links, comments and snapshots that mention it. Diagram blocks of papers
    /// keep linking to it and show a placeholder ([`crate::paper::linked`]).
    pub fn remove_model(&mut self, id: &ModelId) {
        self.models.retain(|m| &m.id != id);
        self.links.retain(|l| &l.from != id && &l.to != id);
        self.comments.retain(|c| &c.model != id);
        self.snapshots.retain(|s| &s.model != id);
    }

    pub fn link_to_mut(&mut self, logical: &ModelId) -> Option<&mut ModelLink> {
        self.links.iter_mut().find(|l| &l.to == logical)
    }

    /// Links whose source is the conceptual model `conceptual`.
    pub fn derived_from<'a>(
        &'a self,
        conceptual: &'a ModelId,
    ) -> impl Iterator<Item = &'a ModelLink> + 'a {
        self.links.iter().filter(move |l| &l.from == conceptual)
    }

    /// One above the highest comment id in use, starting at 1.
    pub fn next_comment_id(&self) -> u32 {
        self.comments.iter().map(|c| c.id).max().unwrap_or(0) + 1
    }
    /// One above the highest snapshot id in use, starting at 1.
    pub fn next_snapshot_id(&self) -> u32 {
        self.snapshots.iter().map(|c| c.id).max().unwrap_or(0) + 1
    }

    /// The custom icon named `name`, ignoring case.
    pub fn icon(&self, name: &str) -> Option<&CustomIcon> {
        self.icons
            .iter()
            .find(|i| i.name.to_lowercase() == name.to_lowercase())
    }

    /// Adds `svg` as a custom icon named `name`, or `name 2`, `name 3`... when the name is taken, and returns the name
    /// it got. A blank name becomes `icon`.
    pub fn add_icon(&mut self, name: &str, svg: String) -> String {
        let name = match name.trim() {
            "" => "icon",
            trimmed => trimmed,
        };
        let free = std::iter::once(name.to_string())
            .chain((2..).map(|n| format!("{name} {n}")))
            .find(|candidate| self.icon(candidate).is_none())
            .unwrap_or_else(|| name.to_string());
        self.icons.push(CustomIcon {
            name: free.clone(),
            svg,
        });
        free
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CIRCLE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><circle cx=\"5\" cy=\"5\" r=\"4\"/></svg>";

    #[test]
    fn a_taken_icon_name_gets_the_next_free_number_ignoring_case() {
        let mut project = Project::new("p");
        assert_eq!(project.add_icon("Logo", CIRCLE.into()), "Logo");
        assert_eq!(project.add_icon("logo", CIRCLE.into()), "logo 2");
        assert_eq!(project.add_icon("LOGO", CIRCLE.into()), "LOGO 3");
        assert_eq!(project.icons.len(), 3);
    }

    #[test]
    fn icons_are_found_by_name_ignoring_case() {
        let mut project = Project::new("p");
        project.add_icon("Billing", CIRCLE.into());
        assert_eq!(
            project.icon("billing").map(|i| i.name.as_str()),
            Some("Billing")
        );
        assert!(project.icon("payments").is_none());
    }

    #[test]
    fn a_blank_icon_name_becomes_icon() {
        let mut project = Project::new("p");
        assert_eq!(project.add_icon("  ", CIRCLE.into()), "icon");
    }

    #[test]
    fn an_icon_must_be_svg_text_no_larger_than_the_limit() {
        assert_eq!(check_icon(CIRCLE), Ok(()));
        assert_eq!(check_icon("hello"), Err(IconProblem::NotSvg));
        let huge = format!("<svg>{}</svg>", " ".repeat(MAX_ICON_BYTES));
        assert_eq!(check_icon(&huge), Err(IconProblem::TooLarge));
    }

    #[test]
    fn custom_icons_survive_saving_and_are_left_out_when_there_are_none() {
        let mut project = Project::new("p");
        let empty = crate::format::write(&project).unwrap();
        assert!(!empty.contains("\"icons\""));
        project.add_icon("Logo", CIRCLE.into());
        let text = crate::format::write(&project).unwrap();
        let back = crate::format::read(&text).unwrap();
        assert_eq!(back.icons, project.icons);
    }
}
