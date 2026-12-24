//! An element's [`Element::link`] may lead into the project: to a diagram (spelled as draw.io spells a page link), to
//! one of its elements, to a document or to a heading of one. [`Refs`] reads those links and answers the reverse
//! question, where a diagram or an element is used.

use crate::extra::{linked_page, page_link, PAGE_ID};
use crate::paper::html::markdown_links;
use crate::paper::{BlockId, BlockKind, Paper};
use crate::presentation::{DiagramCrop, SlideId};
use crate::project::{ModelId, Project};
use crate::{Diagram, Element, ElementId};

const ELEMENT_LINK: &str = "cardinal:element/";
const PAPER_LINK: &str = "cardinal:doc/";
const HEADING_LINK: &str = "cardinal:heading/";

/// What a link of an element leads to inside the project.
#[derive(Clone, Debug, PartialEq)]
pub enum LinkTarget {
    Model(ModelId),
    Element(ModelId, ElementId),
    Paper(ModelId),
    Heading(ModelId, BlockId),
}

/// A place of the project that refers to a diagram or an element.
#[derive(Clone, Debug, PartialEq)]
pub enum Use {
    /// An element of a diagram that links to it.
    Element { model: ModelId, element: ElementId },
    /// A block of a document that draws from it, or links to its figure.
    Block { paper: ModelId, block: BlockId },
    /// A slide that draws it.
    Slide {
        presentation: ModelId,
        slide: SlideId,
    },
}

/// Whether `link` leads into the project rather than to an address, even if its target is gone.
pub fn is_project_link(link: &str) -> bool {
    linked_page(link).is_some()
        || [ELEMENT_LINK, PAPER_LINK, HEADING_LINK]
            .iter()
            .any(|prefix| link.starts_with(prefix))
}

/// A project as its links see it. `live` is the diagram being edited, which stands in for the copy the project holds.
#[derive(Clone, Copy)]
pub struct Refs<'a> {
    pub project: &'a Project,
    pub live: Option<(&'a ModelId, &'a Diagram)>,
}

impl<'a> Refs<'a> {
    fn diagram(&self, id: &ModelId) -> Option<&'a Diagram> {
        match self.live {
            Some((live, diagram)) if live == id => Some(diagram),
            _ => self.project.model(id).map(|model| &model.diagram),
        }
    }

    fn models(&self) -> impl Iterator<Item = (&'a ModelId, &'a Diagram)> + '_ {
        self.project
            .models
            .iter()
            .filter_map(|model| Some((&model.id, self.diagram(&model.id)?)))
    }

    /// The page id that links to diagram `id` use: the one it was read with, else its model id.
    pub fn page_of(&self, id: &ModelId) -> String {
        self.diagram(id)
            .and_then(|diagram| diagram.extra.get(PAGE_ID).cloned())
            .unwrap_or_else(|| id.0.clone())
    }

    fn model_of(&self, page: &str) -> Option<&'a ModelId> {
        self.models()
            .map(|(id, _)| id)
            .find(|id| self.page_of(id) == page)
    }

    /// The link to write on an element so that it leads to `target`.
    pub fn link_to(&self, target: &LinkTarget) -> String {
        match target {
            LinkTarget::Model(model) => page_link(&self.page_of(model)),
            LinkTarget::Element(model, element) => {
                format!("{ELEMENT_LINK}{}/{}", self.page_of(model), element.0)
            }
            LinkTarget::Paper(paper) => format!("{PAPER_LINK}{}", paper.0),
            LinkTarget::Heading(paper, block) => {
                format!("{HEADING_LINK}{}/{}", paper.0, block.0)
            }
        }
    }

    /// Where `link` leads, or `None` for an address and for a target that no longer exists. An element that was
    /// removed still resolves, so that following the link opens its diagram.
    pub fn resolve(&self, link: &str) -> Option<LinkTarget> {
        let link = link.trim();
        if let Some(page) = linked_page(link) {
            return self.model_of(page).cloned().map(LinkTarget::Model);
        }
        if let Some(rest) = link.strip_prefix(ELEMENT_LINK) {
            let (page, element) = rest.rsplit_once('/')?;
            let model = self.model_of(page)?.clone();
            return Some(LinkTarget::Element(model, ElementId(element.parse().ok()?)));
        }
        if let Some(rest) = link.strip_prefix(PAPER_LINK) {
            let id = ModelId(rest.to_string());
            return self.project.paper(&id).map(|_| LinkTarget::Paper(id));
        }
        let (paper, block) = link.strip_prefix(HEADING_LINK)?.rsplit_once('/')?;
        let id = ModelId(paper.to_string());
        let block = BlockId(block.parse().ok()?);
        self.project.paper(&id)?.block(block)?;
        Some(LinkTarget::Heading(id, block))
    }

    /// Every place outside diagram `id` that refers to it or to one of its elements.
    pub fn uses_of_model(&self, id: &ModelId) -> Vec<Use> {
        let mut uses = self.linking_elements(|model, target| {
            model != id
                && matches!(target, LinkTarget::Model(to) | LinkTarget::Element(to, _) if to == id)
        });
        let name = self.diagram(id).map(|diagram| diagram.name.as_str());
        for paper in &self.project.papers {
            let blocks = paper.blocks.iter().filter(|block| {
                block.kind.linked_model() == Some(id)
                    || name.is_some_and(|name| links_figure(paper, &block.kind, id, name))
            });
            uses.extend(blocks.map(|block| Use::Block {
                paper: paper.id.clone(),
                block: block.id,
            }));
        }
        for presentation in &self.project.presentations {
            let slides = presentation
                .slides
                .iter()
                .filter(|slide| slide.linked_models().any(|model| model == id));
            uses.extend(slides.map(|slide| Use::Slide {
                presentation: presentation.id.clone(),
                slide: slide.id,
            }));
        }
        uses
    }

    /// Every place that refers to element `element` of diagram `id`: links to it, the documents and slides whose
    /// drawing includes it, and the live tables that list it.
    pub fn uses_of_element(&self, id: &ModelId, element: ElementId) -> Vec<Use> {
        let mut uses =
            self.linking_elements(|_, target| *target == LinkTarget::Element(id.clone(), element));
        let Some(diagram) = self.diagram(id) else {
            return uses;
        };
        let Some(found) = diagram.get(element) else {
            return uses;
        };
        let bounds = crate::layout::element_rect(diagram, found);
        let shows = |crop: &DiagramCrop| match crop {
            DiagramCrop::Whole => true,
            DiagramCrop::Area(area) => area.intersects(&bounds),
        };
        let listed = found.table().is_some() || matches!(found.kind, crate::ElementKind::Entity);
        let draws = |kind: &BlockKind| match kind {
            BlockKind::Diagram { model, crop, .. } => model == id && shows(crop),
            BlockKind::Dictionary { model }
            | BlockKind::Ddl { model, .. }
            | BlockKind::Entities { model } => model == id && listed,
            _ => false,
        };
        for paper in &self.project.papers {
            uses.extend(
                paper
                    .blocks
                    .iter()
                    .filter(|b| draws(&b.kind))
                    .map(|block| Use::Block {
                        paper: paper.id.clone(),
                        block: block.id,
                    }),
            );
        }
        for presentation in &self.project.presentations {
            let slides = presentation.slides.iter().filter(|slide| {
                slide
                    .diagram
                    .as_ref()
                    .is_some_and(|d| d.model == *id && shows(&d.crop))
                    || slide
                        .body
                        .iter()
                        .chain(&slide.aside)
                        .any(|b| draws(&b.kind))
            });
            uses.extend(slides.map(|slide| Use::Slide {
                presentation: presentation.id.clone(),
                slide: slide.id,
            }));
        }
        uses
    }

    fn linking_elements(&self, wanted: impl Fn(&ModelId, &LinkTarget) -> bool) -> Vec<Use> {
        let mut uses = Vec::new();
        for (model, diagram) in self.models() {
            let linking = diagram.elements.iter().filter(|e: &&Element| {
                !e.link.is_empty() && self.resolve(&e.link).is_some_and(|t| wanted(model, &t))
            });
            uses.extend(linking.map(|e| Use::Element {
                model: model.clone(),
                element: e.id,
            }));
        }
        uses
    }
}

/// Whether a text of `kind` links to the figure of diagram `id`, called `name`, which `paper` draws.
fn links_figure(paper: &Paper, kind: &BlockKind, id: &ModelId, name: &str) -> bool {
    let drawn = paper
        .blocks
        .iter()
        .any(|b| matches!(&b.kind, BlockKind::Diagram { model, .. } if model == id));
    let texts: Vec<&str> = match kind {
        BlockKind::Table { rows } => rows.iter().flatten().map(|c| c.text.as_str()).collect(),
        kind => kind.text().into_iter().collect(),
    };
    let wanted = name.trim().to_lowercase();
    drawn
        && texts
            .iter()
            .flat_map(|text| markdown_links(text))
            .any(|link| {
                link.target
                    .replace("%20", " ")
                    .strip_prefix("#fig:")
                    .is_some_and(|figure| figure.trim().to_lowercase() == wanted)
            })
}

#[cfg(test)]
mod tests;
