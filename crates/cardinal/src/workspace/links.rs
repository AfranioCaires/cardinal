use cardinal_core::layout::drawn_bounds;
use cardinal_core::project::ModelId;
use cardinal_core::{DiagramKind, ElementId, ElementKind, Point, Rect};
use cardinal_drawio::keys::PAGE_ID;
use cardinal_i18n::tr;
use gpui::Context;

use super::{Tone, Workspace};
use crate::doc::Document;

/// How draw.io spells a link to another page of the same file.
const PAGE_LINK: &str = "data:page/id,";

/// The link badge of an element whose drawn box is `b`: a square of 14 pixels inside its bottom-right corner.
pub fn badge_rect(b: Rect, zoom: f32) -> Rect {
    let s = 14.0 / zoom;
    let m = 3.0 / zoom;
    Rect::new(b.right() - s - m, b.bottom() - s - m, s, s)
}

/// The page id that links to model `id` use: the one it was read with, else its model id.
fn page_of(doc: &Document, id: &ModelId) -> String {
    doc.model_diagram(id)
        .and_then(|d| d.extra.get(PAGE_ID).cloned())
        .unwrap_or_else(|| id.0.clone())
}

/// The model a `data:page/id,` link leads to.
fn model_for(doc: &Document, page: &str) -> Option<ModelId> {
    doc.models()
        .into_iter()
        .map(|(id, _, _)| id)
        .find(|id| page_of(doc, id) == page)
}

impl Workspace {
    /// The element whose link badge is under `p`.
    pub(crate) fn link_badge_at(&self, p: Point) -> Option<ElementId> {
        let doc = self.doc()?;
        let d = &doc.diagram;
        d.elements
            .iter()
            .rev()
            .filter(|e| !e.link.is_empty() && !matches!(e.kind, ElementKind::Line(_)) && d.shown(e))
            .find(|e| {
                badge_rect(drawn_bounds(e), doc.zoom)
                    .inflate(2.0 / doc.zoom)
                    .contains(p)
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
        if let Some(page) = link.strip_prefix(PAGE_LINK) {
            match model_for(doc, page) {
                Some(model) => self.switch_model(&model, cx),
                None => self.say(tr!("canvas.link_missing_diagram"), Tone::Error),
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
        let page = page_of(doc, &target);
        if target == doc.active_model {
            doc.diagram
                .extra
                .entry(PAGE_ID.into())
                .or_insert(page.clone());
        } else {
            let wanted = page.clone();
            doc.edit_project(|p| {
                if let Some(m) = p.model_mut(&target) {
                    m.diagram.extra.entry(PAGE_ID.into()).or_insert(wanted);
                }
            });
        }
        doc.edit(tr!("inspector.link"), |d| {
            if let Some(e) = d.get_mut(id) {
                e.link = format!("{PAGE_LINK}{page}");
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
        let d = &doc.diagram;
        if !matches!(d.kind, DiagramKind::C4 | DiagramKind::Dfd) {
            return false;
        }
        if d.get(id).is_some_and(|e| !e.link.trim().is_empty()) {
            self.open_link(id, cx);
            return true;
        }
        let below = match d.kind {
            DiagramKind::Dfd => cardinal_core::dfd::explode(d, id).map(|b| (b, None)),
            _ => cardinal_core::c4::zoom_in(d, id).map(|(b, boundary)| (b, Some(boundary))),
        };
        let Some((mut below, back)) = below else {
            return false;
        };
        let doc = self.doc_mut().unwrap();
        let parent = doc.active_model.clone();
        let parent_page = page_of(doc, &parent);
        doc.diagram
            .extra
            .entry(PAGE_ID.into())
            .or_insert(parent_page.clone());
        if let Some(b) = back.and_then(|b| below.get_mut(b)) {
            b.link = format!("{PAGE_LINK}{parent_page}");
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
