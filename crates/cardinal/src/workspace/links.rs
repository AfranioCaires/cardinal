use cardinal_core::extra::{linked_page, page_link, PAGE_ID};
use cardinal_core::layout::drawn_bounds;
use cardinal_core::project::ModelId;
use cardinal_core::{DiagramKind, ElementId, ElementKind, Point, Rect};
use cardinal_i18n::tr;
use gpui::Context;

use super::{Tone, Workspace};
use crate::doc::Document;

/// The link badge of an element whose drawn box is `bounds`: a square of 14 pixels inside its bottom-right corner.
pub fn badge_rect(bounds: Rect, zoom: f32) -> Rect {
    let side = 14.0 / zoom;
    let margin = 3.0 / zoom;
    Rect::new(
        bounds.right() - side - margin,
        bounds.bottom() - side - margin,
        side,
        side,
    )
}

/// The page id that links to model `id` use: the one it was read with, else its model id.
fn page_of(doc: &Document, id: &ModelId) -> String {
    doc.model_diagram(id)
        .and_then(|d| d.extra.get(PAGE_ID).cloned())
        .unwrap_or_else(|| id.0.clone())
}

/// The model a page link leads to.
fn model_for(doc: &Document, page: &str) -> Option<ModelId> {
    doc.models()
        .into_iter()
        .map(|(id, _, _)| id)
        .find(|id| page_of(doc, id) == page)
}

/// The page id of model `id`, given to it now if it has none, so links to it survive a draw.io round trip.
fn ensure_page(doc: &mut Document, id: &ModelId) -> String {
    let page = page_of(doc, id);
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

impl Workspace {
    /// The element whose link badge is under `point`.
    pub(crate) fn link_badge_at(&self, point: Point) -> Option<ElementId> {
        let doc = self.doc()?;
        let diagram = &doc.diagram;
        doc.hit_index()
            // The badge is 14 pixels plus a 3 pixel margin inside the corner, so on a small element it reaches past the left and top edges.
            .near(point, 20.0 / doc.zoom)
            .into_iter()
            .rev()
            .filter_map(|at| diagram.elements.get(at))
            .filter(|e| {
                !e.link.is_empty() && !matches!(e.kind, ElementKind::Line(_)) && diagram.shown(e)
            })
            .find(|e| {
                badge_rect(drawn_bounds(e), doc.zoom)
                    .inflate(2.0 / doc.zoom)
                    .contains(point)
            })
            .map(|e| e.id)
    }

    /// Follows the link of element `id`: switches to the linked diagram, or opens the address in the browser.
    pub fn open_link(&mut self, id: ElementId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let Some(link) = doc.diagram.get(id).map(|e| e.link.trim().to_string()) else {
            return;
        };
        if link.is_empty() {
            return;
        }
        if let Some(page) = linked_page(&link) {
            match model_for(doc, page) {
                Some(model) => self.switch_model(&model, cx),
                None => self.say(
                    crate::workspace::said!(tr!("canvas.link_missing_diagram")),
                    Tone::Error,
                ),
            }
            return;
        }
        let schemed = link.contains("://") || link.starts_with("mailto:");
        let url = if schemed {
            link
        } else {
            format!("https://{link}")
        };
        cx.open_url(&url);
    }

    /// Links the selected element to model `target`, as one undo step. A model without a page id gets its model id as one, so the link survives a draw.io round trip.
    pub fn link_to_model(&mut self, target: ModelId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let [id] = doc.selection[..] else { return };
        let page = ensure_page(doc, &target);
        doc.edit(tr!("inspector.link"), |diagram| {
            if let Some(element) = diagram.get_mut(id) {
                element.link = page_link(&page);
            }
        });
        self.inspector.invalidate();
        cx.notify();
    }

    /// Opens the diagram one level below element `id`: the one the element already links to, or a new one made by
    /// [`cardinal_core::c4::zoom_in`] (whose boundary links back up) for C4 systems and containers, or by
    /// [`cardinal_core::dfd::explode`] for data flow processes. Returns whether the element has a level below to open.
    pub fn drill_down(&mut self, id: ElementId, cx: &mut Context<Self>) -> bool {
        let Some(doc) = self.doc() else { return false };
        let diagram = &doc.diagram;
        if !matches!(diagram.kind, DiagramKind::C4 | DiagramKind::Dfd) {
            return false;
        }
        if diagram.get(id).is_some_and(|e| !e.link.trim().is_empty()) {
            self.open_link(id, cx);
            return true;
        }
        let below = match diagram.kind {
            DiagramKind::Dfd => cardinal_core::dfd::explode(diagram, id).map(|b| (b, None)),
            _ => cardinal_core::c4::zoom_in(diagram, id).map(|(b, boundary)| (b, Some(boundary))),
        };
        let Some((mut below, back)) = below else {
            return false;
        };
        let Some(doc) = self.doc_mut() else {
            return false;
        };
        let parent = doc.active_model.clone();
        let parent_page = ensure_page(doc, &parent);
        if let Some(element) = back.and_then(|b| below.get_mut(b)) {
            element.link = page_link(&parent_page);
        }
        let mut target = None;
        doc.edit_project(|p| target = Some(p.add_model(below)));
        let Some(target) = target else { return false };
        doc.select(vec![id]);
        self.link_to_model(target.clone(), cx);
        self.switch_model(&target, cx);
        true
    }
}
