//! Where the canvas looks: fitting the diagram in the view and zooming about a point.

use cardinal_core::layout;

use crate::doc::Document;

/// Fits the whole diagram into a `w` by `h` pixel viewport by setting the document's zoom and offset.
pub fn fit(doc: &mut Document, w: f32, h: f32) {
    let ext = layout::extent(&doc.diagram);
    fit_rect(doc, ext, w, h);
}

/// Zooms `doc` by `factor` around the canvas point (`ax`, `ay`) in pixels, which stays where it is on screen. The zoom
/// stays between 10 % and 400 %.
pub fn zoom_at(doc: &mut Document, factor: f32, ax: f32, ay: f32) {
    let zoom = (doc.zoom * factor).clamp(0.1, 4.0);
    let ratio = zoom / doc.zoom;
    doc.ox = ax - (ax - doc.ox) * ratio;
    doc.oy = ay - (ay - doc.oy) * ratio;
    doc.zoom = zoom;
}

/// Fits `ext` into a `w` by `h` pixel viewport with a 48 px margin, zoom clamped to 0.15..=1.25.
/// With no extent the view resets to zoom 1 and offset 40,40.
pub fn fit_rect(doc: &mut Document, ext: Option<cardinal_core::Rect>, w: f32, h: f32) {
    doc.needs_fit = false;
    let Some(rect) = ext else {
        doc.zoom = 1.0;
        doc.ox = 40.0;
        doc.oy = 40.0;
        return;
    };
    let pad = 48.0;
    let zoom = ((w - pad * 2.0) / rect.w.max(1.0))
        .min((h - pad * 2.0) / rect.h.max(1.0))
        .clamp(0.15, 1.25);
    doc.zoom = zoom;
    doc.ox = (w - rect.w * zoom) / 2.0 - rect.x * zoom;
    doc.oy = (h - rect.h * zoom) / 2.0 - rect.y * zoom;
}
