//! Links from an element to another diagram, one of its elements, a document or a heading of the project.

use cardinal_core::extra::PAGE_ID;
use cardinal_core::paper::BlockKind;
use cardinal_core::project::ModelId;
use cardinal_core::refs::LinkTarget;
use cardinal_core::{Element, ElementId};

use crate::doc::Document;

/// The page id of model `id`, given to it now if it has none, so links to it survive a draw.io round trip.
pub fn ensure_page(doc: &mut Document, id: &ModelId) -> String {
    let page = doc.refs().page_of(id);
    if *id == doc.active_model {
        doc.diagram
            .extra
            .entry(PAGE_ID.into())
            .or_insert(page.clone());
    } else if doc
        .model_diagram(id)
        .is_some_and(|d| !d.extra.contains_key(PAGE_ID))
    {
        let wanted = page.clone();
        doc.edit_project(|project| {
            if let Some(model) = project.model_mut(id) {
                model.diagram.extra.insert(PAGE_ID.into(), wanted);
            }
        });
    }
    page
}

/// The first line of the element's text, else the name of its kind.
pub fn element_name(element: &Element) -> String {
    let line = element.text.lines().next().unwrap_or_default().trim();
    if line.is_empty() {
        element.kind.label().to_string()
    } else {
        line.to_string()
    }
}

/// The documents and headings of the project an element can link to, in order, headings indented under their
/// document.
pub fn paper_targets(doc: &Document) -> Vec<(String, LinkTarget)> {
    let mut targets = Vec::new();
    for paper in &doc.project_ref().papers {
        targets.push((paper.name.clone(), LinkTarget::Paper(paper.id.clone())));
        for block in &paper.blocks {
            let BlockKind::Heading { level, text } = &block.kind else {
                continue;
            };
            let title = text.without_notes();
            if title.trim().is_empty() {
                continue;
            }
            let indent = "  ".repeat(usize::from((*level).clamp(1, 6)));
            targets.push((
                format!("{indent}{}", title.trim()),
                LinkTarget::Heading(paper.id.clone(), block.id),
            ));
        }
    }
    targets
}

/// Links element `id` to `target`, or removes its link, as one undo step labelled `label`. A diagram without a page
/// id gets its model id as one, so the link survives a draw.io round trip.
pub fn set_link(doc: &mut Document, id: ElementId, target: Option<LinkTarget>, label: &str) {
    if let Some(LinkTarget::Model(model) | LinkTarget::Element(model, _)) = &target {
        ensure_page(doc, model);
    }
    let link = target.map_or_else(String::new, |t| doc.refs().link_to(&t));
    doc.edit(label, |diagram| {
        if let Some(element) = diagram.get_mut(id) {
            element.link = link;
        }
    });
}
