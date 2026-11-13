//! GPUI backend for the primitive list: draws [`Prim`]s into a window under a pan and zoom transform.
//!
//! [`View`] maps between diagram units and window pixels. [`paint`] culls primitives outside the current content
//! mask, so the cost of a frame follows what is visible rather than the diagram size, and picks the cheapest GPUI
//! call for each shape (quads for rectangles and circles, paths otherwise). At very small zoom text is replaced by a gray bar,
//! since shaping thousands of unreadable glyphs is the main cost of a zoomed-out frame.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use cardinal_core::{Point, Rect};
use gpui::{
    font, point, px, quad, size, App, Background, Bounds, Corners, FontStyle, FontWeight, Hsla,
    PathBuilder, Pixels, RenderImage, Rgba, TextAlign, TextRun, Window,
};

use crate::render::scene::{Align, Prim, Stroke};
use crate::theme::{MONO_FONT, UI_FONT};

/// Pan and zoom of a canvas, in window pixels.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Window x of the diagram origin; `Document::ox` plus the canvas's own left edge.
    pub ox: f32,
    pub oy: f32,
    pub zoom: f32,
}

impl View {
    /// Converts a diagram point to window pixels.
    pub fn to_screen(&self, p: Point) -> gpui::Point<Pixels> {
        point(px(self.ox + p.x * self.zoom), px(self.oy + p.y * self.zoom))
    }
    /// Converts a diagram rectangle to window pixels.
    pub fn rect(&self, r: Rect) -> Bounds<Pixels> {
        Bounds {
            origin: self.to_screen(Point::new(r.x, r.y)),
            size: size(px(r.w * self.zoom), px(r.h * self.zoom)),
        }
    }
    /// Converts window pixels back to diagram units.
    pub fn to_diagram(&self, p: gpui::Point<Pixels>) -> Point {
        Point::new(
            (f32::from(p.x) - self.ox) / self.zoom,
            (f32::from(p.y) - self.oy) / self.zoom,
        )
    }
}

fn hsla(c: Rgba) -> Hsla {
    c.into()
}

fn ellipse_pts(r: Rect) -> Vec<Point> {
    let n = if r.w.max(r.h) < 24.0 { 24 } else { 48 };
    let c = r.center();
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            Point::new(c.x + r.w / 2.0 * a.cos(), c.y + r.h / 2.0 * a.sin())
        })
        .collect()
}

fn fill_poly(v: &View, pts: &[Point], color: Rgba, window: &mut Window) {
    if pts.len() < 3 {
        return;
    }
    let mut b = PathBuilder::fill();
    b.move_to(v.to_screen(pts[0]));
    for p in &pts[1..] {
        b.line_to(v.to_screen(*p));
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, hsla(color));
    }
}

fn stroke_poly(v: &View, pts: &[Point], closed: bool, s: &Stroke, window: &mut Window) {
    if pts.len() < 2 {
        return;
    }
    let w = (s.width * v.zoom).max(0.75);
    let mut b = PathBuilder::stroke(px(w));
    if let Some([on, off]) = s.dash {
        b = b.dash_array(&[px(on * v.zoom), px(off * v.zoom)]);
    }
    b.move_to(v.to_screen(pts[0]));
    for p in &pts[1..] {
        b.line_to(v.to_screen(*p));
    }
    if closed {
        b.close();
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, hsla(s.color));
    }
}

fn extent(p: &Prim) -> Rect {
    let pad = |s: &Option<Stroke>| s.as_ref().map_or(0.0, |s| s.width);
    match p {
        Prim::Rect { r, stroke, .. } | Prim::Ellipse { r, stroke, .. } => r.inflate(pad(stroke)),
        Prim::Path { pts, stroke, .. } => {
            let (mut lo, mut hi) = (
                Point::new(f32::MAX, f32::MAX),
                Point::new(f32::MIN, f32::MIN),
            );
            for q in pts {
                lo = Point::new(lo.x.min(q.x), lo.y.min(q.y));
                hi = Point::new(hi.x.max(q.x), hi.y.max(q.y));
            }
            Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y).inflate(pad(stroke) + 1.0)
        }
        Prim::Text(t) => t.rect.inflate(t.size * 2.0),
        Prim::Image { r, .. } | Prim::Picture { r, .. } => *r,
        Prim::Clip(_) => Rect::default(),
    }
}

const GREEK_BELOW_PX: f32 = 5.5;

/// Paints `prims` in order. Primitives whose padded extent does not intersect the visible area are skipped.
///
/// Strokes are at least 0.75 pixels wide so hairlines stay visible when zoomed out. Text under 5.5 pixels on
/// screen is drawn as a faint placeholder bar instead of shaped text.
pub fn paint(prims: &[Prim], v: &View, window: &mut Window, cx: &mut App) {
    let mut rest = prims;
    loop {
        let at = rest
            .iter()
            .position(|p| matches!(p, Prim::Clip(Some(_))))
            .unwrap_or(rest.len());
        paint_unclipped(&rest[..at], v, window, cx);
        let Some(Prim::Clip(Some(r))) = rest.get(at) else {
            return;
        };
        let inner = &rest[at + 1..];
        let end = crate::render::scene::clip_end(inner);
        let bounds = v.rect(*r);
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
            paint(&inner[..end], v, window, cx)
        });
        rest = inner.get(end + 1..).unwrap_or_default();
    }
}

/// Paints `prims`, which hold no clip.
fn paint_unclipped(prims: &[Prim], v: &View, window: &mut Window, cx: &mut App) {
    let mask = window.content_mask().bounds;
    let tl = v.to_diagram(mask.origin);
    let br = v.to_diagram(mask.bottom_right());
    let visible = Rect::new(tl.x, tl.y, br.x - tl.x, br.y - tl.y);
    for p in prims.iter().filter(|p| extent(p).intersects(&visible)) {
        match p {
            Prim::Rect {
                r,
                fill,
                stroke,
                radius,
            } => {
                let b = v.rect(*r);
                let (bw, bc) = match stroke {
                    Some(s) => (px((s.width * v.zoom).max(0.75)), hsla(s.color)),
                    None => (px(0.0), gpui::transparent_black()),
                };
                if stroke.is_some_and(|s| s.dash.is_some()) {
                    if let Some(f) = fill {
                        window.paint_quad(quad(
                            b,
                            px(radius * v.zoom),
                            Background::from(hsla(*f)),
                            px(0.0),
                            gpui::transparent_black(),
                            Default::default(),
                        ));
                    }
                    let pts = [
                        Point::new(r.x, r.y),
                        Point::new(r.right(), r.y),
                        Point::new(r.right(), r.bottom()),
                        Point::new(r.x, r.bottom()),
                    ];
                    stroke_poly(v, &pts, true, stroke.as_ref().unwrap(), window);
                } else {
                    let bg = fill.map(hsla).unwrap_or(gpui::transparent_black());
                    window.paint_quad(quad(
                        b,
                        px(radius * v.zoom),
                        Background::from(bg),
                        bw,
                        bc,
                        Default::default(),
                    ));
                }
            }
            Prim::Ellipse { r, fill, stroke } => {
                if (r.w - r.h).abs() < 0.5 && !stroke.is_some_and(|s| s.dash.is_some()) {
                    let b = v.rect(*r);
                    let (bw, bc) = match stroke {
                        Some(s) => (px((s.width * v.zoom).max(0.75)), hsla(s.color)),
                        None => (px(0.0), gpui::transparent_black()),
                    };
                    let bg = fill.map(hsla).unwrap_or(gpui::transparent_black());
                    window.paint_quad(quad(
                        b,
                        px(r.w * v.zoom / 2.0),
                        Background::from(bg),
                        bw,
                        bc,
                        Default::default(),
                    ));
                } else {
                    let pts = ellipse_pts(*r);
                    if let Some(f) = fill {
                        fill_poly(v, &pts, *f, window);
                    }
                    if let Some(s) = stroke {
                        stroke_poly(v, &pts, true, s, window);
                    }
                }
            }
            Prim::Path {
                pts,
                closed,
                fill,
                stroke,
            } => {
                if let Some(f) = fill {
                    fill_poly(v, pts, *f, window);
                }
                if let Some(s) = stroke {
                    stroke_poly(v, pts, *closed, s, window);
                }
            }
            Prim::Image { r, icon } => paint_icon(v, *r, icon, window),
            Prim::Clip(_) => {}
            Prim::Picture {
                r,
                pic,
                frame,
                radius,
            } => {
                if let Some(image) = crate::render::picture::render_image(pic) {
                    let corners = Corners::all(px(radius * v.zoom));
                    let _ =
                        window.paint_image(v.rect(*frame), v.rect(*r), corners, image, 0, false);
                }
            }
            Prim::Text(t) => {
                let size_px = t.size * v.zoom;
                if size_px < GREEK_BELOW_PX {
                    greek(t, v, window);
                    continue;
                }
                let family = t.family.clone().unwrap_or_else(|| {
                    if t.mono {
                        MONO_FONT.to_string()
                    } else {
                        UI_FONT.to_string()
                    }
                });
                let runs: Vec<TextRun> = t
                    .pieces()
                    .into_iter()
                    .map(|p| {
                        let mut f = font(family.clone());
                        f.weight = if p.bold {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        };
                        f.style = if p.italic {
                            FontStyle::Italic
                        } else {
                            FontStyle::Normal
                        };
                        let thickness = px((size_px / 14.0).max(1.0));
                        TextRun {
                            len: p.text.len(),
                            font: f,
                            color: hsla(p.color),
                            background_color: p.highlight.map(hsla),
                            underline: p.underline.then_some(gpui::UnderlineStyle {
                                thickness,
                                color: None,
                                wavy: false,
                            }),
                            strikethrough: p.strike.then_some(gpui::StrikethroughStyle {
                                thickness,
                                color: None,
                            }),
                        }
                    })
                    .collect();
                let line_h = px(size_px * 1.3);
                let shaped = window.text_system().shape_line(
                    t.text.clone().into(),
                    px(size_px),
                    &runs,
                    None,
                );
                let b = v.rect(t.rect);
                let w = shaped.width;
                let x = match t.align {
                    Align::Left => b.origin.x,
                    Align::Center => b.origin.x + (b.size.width - w) / 2.0,
                    Align::Right => b.origin.x + b.size.width - w,
                };
                let y = b.origin.y + (b.size.height - line_h) / 2.0;
                let _ =
                    shaped.paint_background(point(x, y), line_h, TextAlign::Left, None, window, cx);
                let _ = shaped.paint(point(x, y), line_h, TextAlign::Left, None, window, cx);
            }
        }
    }
}

fn greek(t: &crate::render::scene::TextPrim, v: &View, window: &mut Window) {
    let chars = t.text.chars().count() as f32;
    if chars == 0.0 {
        return;
    }
    let w = (chars * t.size * 0.52).min(t.rect.w.max(t.size));
    let h = t.size * 0.42;
    let x = match t.align {
        Align::Left => t.rect.x,
        Align::Center => t.rect.x + (t.rect.w - w) / 2.0,
        Align::Right => t.rect.right() - w,
    };
    let y = t.rect.y + (t.rect.h - h) / 2.0;
    let mut c = hsla(t.color);
    c.a *= 0.28;
    window.paint_quad(quad(
        v.rect(Rect::new(x, y, w, h)),
        px(h * v.zoom / 2.0),
        Background::from(c),
        px(0.0),
        gpui::transparent_black(),
        Default::default(),
    ));
}

thread_local! {
    /// Icon pictures already handed to GPUI, by icon and side in pixels; `None` for an icon that failed to draw.
    static ICON_IMAGES: RefCell<HashMap<(&'static str, u32), Option<Arc<RenderImage>>>> =
        RefCell::default();
}

/// Paints service icon `id` in the largest square centered in `r`, from a picture drawn at its on-screen size
/// rounded up to 16 pixels so zooming reuses pictures.
fn paint_icon(v: &View, r: Rect, id: &'static str, window: &mut Window) {
    let s = r.w.min(r.h);
    let square = Rect::new(r.x + (r.w - s) / 2.0, r.y + (r.h - s) / 2.0, s, s);
    let side = ((s * v.zoom * window.scale_factor() / 16.0).ceil() as u32 * 16).clamp(16, 1024);
    if let Some(image) = icon_picture(id, side) {
        let b = v.rect(square);
        let _ = window.paint_image(b, b, Corners::default(), image, 0, false);
    }
}

/// Service icon `id` drawn `side` pixels square, kept for the next frame; `None` when it is not bundled or fails to draw.
pub(crate) fn icon_picture(id: &'static str, side: u32) -> Option<Arc<RenderImage>> {
    ICON_IMAGES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 768 {
            cache.clear();
        }
        cache
            .entry((id, side))
            .or_insert_with(|| icon_image(id, side))
            .clone()
    })
}

/// Icon `id` drawn `side` pixels square in the straight-alpha BGRA layout GPUI uploads.
fn icon_image(id: &str, side: u32) -> Option<Arc<RenderImage>> {
    let pix = crate::render::services::find(id)?.raster(side, side)?;
    let mut data = Vec::with_capacity(pix.data().len());
    for px in pix.pixels() {
        let c = px.demultiply();
        data.extend([c.blue(), c.green(), c.red(), c.alpha()]);
    }
    let buffer = image::RgbaImage::from_raw(side, side, data)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}
