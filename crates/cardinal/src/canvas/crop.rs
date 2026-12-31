use cardinal_core::{Crop, Element, ElementId, Point, Rect};
use cardinal_i18n::tr;
use gpui::Context;

use super::geometry::dragged_edges;
use crate::render::scene::{Prim, Stroke, DASH};
use crate::render::ToScene as _;
use crate::theme::Tokens;
use crate::workspace::{Tone, Workspace};

/// The crop of `element`, or the whole of its image when it has none; `None` when its image doesn't decode.
fn crop_of(element: &Element) -> Option<Crop> {
    if let Some(crop) = element.crop {
        return Some(crop);
    }
    let bytes = element.picture.as_ref()?.bytes()?;
    let (w, h) = crate::render::picture::size_of(&bytes).filter(|(w, h)| *w > 0 && *h > 0)?;
    Some(Crop::whole_image(w as f32, h as f32))
}

impl Workspace {
    /// The image being cropped: the one crop mode was started on, while it is the only element selected.
    pub(crate) fn crop_target(&self) -> Option<ElementId> {
        let id = self.cropping?;
        let doc = self.doc()?;
        (doc.selection == [id] && doc.diagram.get(id).is_some_and(|e| e.picture.is_some()))
            .then_some(id)
    }

    /// Starts cropping image `id`: its handles then move the edges of the part shown. Returns whether it started.
    pub(crate) fn start_crop(&mut self, id: ElementId, cx: &mut Context<Self>) -> bool {
        let Some(doc) = self.doc_mut() else {
            return false;
        };
        let ok = doc
            .diagram
            .get(id)
            .is_some_and(|e| e.picture.is_some() && !e.locked && crop_of(e).is_some());
        if !ok {
            return false;
        }
        doc.select(vec![id]);
        self.cropping = Some(id);
        self.say(crate::workspace::said!(tr!("canvas.crop_hint")), Tone::Info);
        self.inspector.invalidate();
        cx.notify();
        true
    }

    /// Crops the selected image, from the inspector.
    pub(crate) fn crop_selected(&mut self, cx: &mut Context<Self>) {
        let id = self.doc().and_then(|d| d.selection.first().copied());
        if let Some(id) = id {
            self.start_crop(id, cx);
        }
    }

    /// Leaves crop mode. Returns whether it was on.
    pub(crate) fn stop_crop(&mut self) -> bool {
        self.cropping.take().is_some()
    }

    /// Shows the whole of the selected images again, each over the area its whole image covered.
    pub(crate) fn uncrop_selected(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let ids = doc.selection.clone();
        doc.edit(tr!("canvas.edit.crop"), |diagram| {
            for element in diagram.elements.iter_mut().filter(|e| ids.contains(&e.id)) {
                if let Some(crop) = element.crop.take() {
                    element.bounds = crop.whole(element.bounds);
                }
            }
        });
        self.stop_crop();
        self.inspector.invalidate();
        cx.notify();
    }

    /// Moves the edge or corner `handle` of the part of image `id` shown, from `orig` by the pointer's travel from
    /// `start` to `point`, keeping it inside the whole image.
    pub(crate) fn drag_crop(
        &mut self,
        id: ElementId,
        handle: usize,
        orig: Rect,
        start: Point,
        point: Point,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        let Some(cropped) = doc.diagram.get(id) else {
            return;
        };
        let Some(crop) = crop_of(cropped) else { return };
        let whole = crop.whole(cropped.bounds);
        let (left, top, right, bottom) =
            dragged_edges(orig, handle, point.x - start.x, point.y - start.y);
        let (left, top) = (left.max(whole.x), top.max(whole.y));
        let (right, bottom) = (right.min(whole.right()), bottom.min(whole.bottom()));
        let shown = Rect::new(left, top, (right - left).max(4.0), (bottom - top).max(4.0));
        let next = crop.showing(shown, whole);
        if let Some(element) = doc.diagram.get_mut(id) {
            element.bounds = shown;
            element.crop = (!next.is_whole()).then_some(next);
        }
        doc.touch();
    }

    /// While cropping: the whole image under a veil outside the part shown, and its outline.
    pub(super) fn crop_prims(&self, over: &mut Vec<Prim>, tokens: &Tokens, zoom: f32) {
        let Some(id) = self.crop_target() else { return };
        let Some(element) = self.doc().and_then(|d| d.diagram.get(id)) else {
            return;
        };
        let (Some(pic), Some(crop)) = (&element.picture, crop_of(element)) else {
            return;
        };
        let (w, rect) = (crop.whole(element.bounds), element.bounds);
        over.push(Prim::Picture {
            r: w,
            pic: pic.clone(),
            frame: w,
            radius: 0.0,
            placeholder: tokens.recessed.to_scene(),
        });
        let mut veil = tokens.sheet;
        veil.a = 0.65;
        for band in [
            Rect::new(w.x, w.y, w.w, rect.y - w.y),
            Rect::new(w.x, rect.bottom(), w.w, w.bottom() - rect.bottom()),
            Rect::new(w.x, rect.y, rect.x - w.x, rect.h),
            Rect::new(rect.right(), rect.y, w.right() - rect.right(), rect.h),
        ] {
            if band.w > 0.0 && band.h > 0.0 {
                over.push(Prim::Rect {
                    r: band,
                    fill: Some(veil.to_scene()),
                    stroke: None,
                    radius: 0.0,
                });
            }
        }
        over.push(Prim::Rect {
            r: w,
            fill: None,
            stroke: Some(Stroke {
                color: tokens.selection.to_scene(),
                width: 1.0 / zoom,
                dash: Some(DASH.map(|d| d / zoom)),
            }),
            radius: 0.0,
        });
    }
}
