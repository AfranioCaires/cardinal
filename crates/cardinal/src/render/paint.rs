//! GPUI backend for the primitive list: draws [`Prim`]s into a window under a pan and zoom transform.
//!
//! [`View`] maps between diagram units and window pixels. [`paint`] culls primitives outside the current content
//! mask, so the cost of a frame follows what is visible rather than the diagram size, and picks the cheapest GPUI
//! call for each shape (quads for rectangles and circles, paths otherwise). At very small zoom text is replaced by a gray bar,
//! since shaping thousands of unreadable glyphs is the main cost of a zoomed-out frame.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::Arc;

use cardinal_core::{Point, Rect};
use gpui::{
    font, point, px, quad, size, App, Background, Bounds, Corners, FontStyle, FontWeight, Hsla,
    PaintedPath, PathBuilder, Pixels, RenderImage, Rgba, TextAlign, TextRun, Window,
};

use crate::render::scene::{Align, Prim, Stroke};
use crate::theme::{MONO_FONT, UI_FONT};

/// The thinnest line painted, in pixels: a stroke scaled below it is painted this wide.
pub const MIN_STROKE: f32 = 0.75;

/// Pan and zoom of a canvas, in window pixels.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Window x of the diagram origin; `Document::ox` plus the canvas's own left edge.
    pub ox: f32,
    pub oy: f32,
    pub zoom: f32,
}

impl View {
    /// The view that centers diagram area `rect` in `bounds` with `margin` pixels around it, zoomed to fit within
    /// `zoom_range`.
    pub fn fit(
        rect: Rect,
        bounds: Bounds<Pixels>,
        margin: f32,
        zoom_range: RangeInclusive<f32>,
    ) -> View {
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let zoom = ((w - margin * 2.0) / rect.w.max(1.0))
            .min((h - margin * 2.0) / rect.h.max(1.0))
            .clamp(*zoom_range.start(), *zoom_range.end());
        View {
            ox: f32::from(bounds.origin.x) + (w - rect.w * zoom) / 2.0 - rect.x * zoom,
            oy: f32::from(bounds.origin.y) + (h - rect.h * zoom) / 2.0 - rect.y * zoom,
            zoom,
        }
    }

    /// The view that centers diagram area `rect` in `bounds` and fills them, cutting what does not fit on one axis; a
    /// small diagram is not drawn larger than it is.
    pub fn cover(rect: Rect, bounds: Bounds<Pixels>) -> View {
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let zoom = (w / rect.w.max(1.0)).max(h / rect.h.max(1.0)).min(1.0);
        View {
            ox: f32::from(bounds.origin.x) + (w - rect.w * zoom) / 2.0 - rect.x * zoom,
            oy: f32::from(bounds.origin.y) + (h - rect.h * zoom) / 2.0 - rect.y * zoom,
            zoom,
        }
    }

    /// Converts a diagram point to window pixels.
    pub fn to_screen(self, at: Point) -> gpui::Point<Pixels> {
        point(
            px(self.ox + at.x * self.zoom),
            px(self.oy + at.y * self.zoom),
        )
    }
    /// Converts a diagram rectangle to window pixels.
    pub fn rect(&self, rect: Rect) -> Bounds<Pixels> {
        Bounds {
            origin: self.to_screen(Point::new(rect.x, rect.y)),
            size: size(px(rect.w * self.zoom), px(rect.h * self.zoom)),
        }
    }
    /// Converts window pixels back to diagram units.
    pub fn to_diagram(self, point: gpui::Point<Pixels>) -> Point {
        Point::new(
            (f32::from(point.x) - self.ox) / self.zoom,
            (f32::from(point.y) - self.oy) / self.zoom,
        )
    }
}

fn hsla(color: Rgba) -> Hsla {
    color.into()
}

fn ellipse_pts(rect: Rect) -> Vec<Point> {
    rect.ellipse_points(if rect.w.max(rect.h) < 24.0 { 24 } else { 48 })
}

/// Paths binned once and painted again, shifted and scaled, while the primitives that made them only move or the
/// view only pans and zooms: one entry per primitive, by its address in a scene that outlives the cache.
#[derive(Default)]
pub struct PathCache {
    scale: Cell<f32>,
    paths: RefCell<HashMap<usize, Binned>>,
}

/// The paths of one primitive, with the view they were binned at.
struct Binned {
    origin: gpui::Point<Pixels>,
    zoom: f32,
    paths: Vec<Option<PaintedPath>>,
}

/// How far, as a factor either way, a binned path is scaled to a later zoom before it is binned again: a hairline
/// binned far out would otherwise be painted several pixels wide after a long zoom in.
const RESCALE_WITHIN: f32 = 2.0;

/// The scale and then the offset that take what was painted at `origin` and `zoom` to where `view` paints it:
/// `view`'s origin plus `zoom` times a diagram point equals the scale times the old screen point plus the offset.
fn refit(origin: gpui::Point<Pixels>, zoom: f32, view: &View) -> (f32, gpui::Point<Pixels>) {
    let scale = view.zoom / zoom;
    (
        scale,
        point(
            px(view.ox) - origin.x * scale,
            px(view.oy) - origin.y * scale,
        ),
    )
}

/// What paints the paths of one primitive: straight into the window, or through a [`PathCache`].
struct Pen<'a> {
    cache: Option<&'a PathCache>,
    key: usize,
    next: usize,
}

impl Pen<'_> {
    fn origin(view: &View) -> gpui::Point<Pixels> {
        point(px(view.ox), px(view.oy))
    }

    /// Paints the next path from the cache, if it holds it for a zoom near enough to `view`'s, and says whether it
    /// did. A primitive binned too far from `view`'s zoom is forgotten, to be binned again.
    fn reused(&mut self, view: &View, window: &mut Window) -> bool {
        let Some(cache) = self.cache else {
            return false;
        };
        let mut paths = cache.paths.borrow_mut();
        let Some(binned) = paths.get(&self.key) else {
            return false;
        };
        let (scale, offset) = refit(binned.origin, binned.zoom, view);
        if self.next == 0 && !(1.0 / RESCALE_WITHIN..=RESCALE_WITHIN).contains(&scale) {
            paths.remove(&self.key);
            return false;
        }
        let Some(path) = binned.paths.get(self.next) else {
            return false;
        };
        self.next += 1;
        if let Some(path) = path {
            window.paint_prepared_path(path, scale, offset);
        }
        true
    }

    fn paint<E>(
        &mut self,
        path: Result<gpui::Path, E>,
        color: Hsla,
        view: &View,
        window: &mut Window,
    ) {
        let Some(cache) = self.cache else {
            if let Ok(path) = path {
                window.paint_path(path, color);
            }
            return;
        };
        let prepared = path.ok().map(|path| window.prepare_path(path, color));
        if let Some(prepared) = &prepared {
            window.paint_prepared_path(prepared, 1.0, point(px(0.0), px(0.0)));
        }
        self.next += 1;
        cache
            .paths
            .borrow_mut()
            .entry(self.key)
            .or_insert_with(|| Binned {
                origin: Self::origin(view),
                zoom: view.zoom,
                paths: Vec::new(),
            })
            .paths
            .push(prepared);
    }
}

fn fill_poly(view: &View, pts: &[Point], color: Rgba, pen: &mut Pen, window: &mut Window) {
    if pts.len() < 3 || pen.reused(view, window) {
        return;
    }
    let mut path_builder = PathBuilder::fill();
    path_builder.move_to(view.to_screen(pts[0]));
    for point in &pts[1..] {
        path_builder.line_to(view.to_screen(*point));
    }
    path_builder.close();
    pen.paint(path_builder.build(), hsla(color), view, window);
}

fn stroke_poly(
    view: &View,
    pts: &[Point],
    closed: bool,
    stroke: &Stroke,
    pen: &mut Pen,
    window: &mut Window,
) {
    if pts.len() < 2 || pen.reused(view, window) {
        return;
    }
    let w = (stroke.width * view.zoom).max(MIN_STROKE);
    let mut path_builder = PathBuilder::stroke(px(w));
    if let Some([on, off]) = stroke.dash {
        path_builder = path_builder.dash_array(&[px(on * view.zoom), px(off * view.zoom)]);
    }
    path_builder.move_to(view.to_screen(pts[0]));
    for point in &pts[1..] {
        path_builder.line_to(view.to_screen(*point));
    }
    if closed {
        path_builder.close();
    }
    pen.paint(path_builder.build(), hsla(stroke.color), view, window);
}

/// The outline of `rect` with its corners rounded by `radius`, as a polygon for a dashed stroke, which quads lack.
fn rounded_outline(rect: Rect, radius: f32) -> Vec<Point> {
    const STEPS: usize = 6;
    let radius = radius.min(rect.w / 2.0).min(rect.h / 2.0);
    let corners = [
        (rect.x, rect.y, 1.0, 1.0),
        (rect.right(), rect.y, -1.0, 1.0),
        (rect.right(), rect.bottom(), -1.0, -1.0),
        (rect.x, rect.bottom(), 1.0, -1.0),
    ];
    if radius <= 0.0 {
        return corners.iter().map(|c| Point::new(c.0, c.1)).collect();
    }
    let quarter = std::f32::consts::FRAC_PI_2;
    corners
        .iter()
        .enumerate()
        .flat_map(|(i, &(x, y, right, down))| {
            let center = Point::new(x + right * radius, y + down * radius);
            (0..=STEPS).map(move |step| {
                let angle = quarter * (i as f32 + 2.0 + step as f32 / STEPS as f32);
                Point::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                )
            })
        })
        .collect()
}

fn extent(prim: &Prim) -> Rect {
    let pad = |s: &Option<Stroke>| s.as_ref().map_or(0.0, |s| s.width);
    match prim {
        Prim::Rect { r, stroke, .. } | Prim::Ellipse { r, stroke, .. } => r.inflate(pad(stroke)),
        Prim::Path { pts, stroke, .. } => {
            Rect::around(pts).map_or(Rect::default(), |r| r.inflate(pad(stroke) + 1.0))
        }
        Prim::Text(text) => text.rect.inflate(text.size * 2.0),
        Prim::Image { r, .. } | Prim::Picture { r, .. } => *r,
        Prim::Clip(_) => Rect::default(),
    }
}

const GREEK_BELOW_PX: f32 = 5.5;

/// The color to paint picture `pic` in instead of the picture, when zoomed out so far that `frame` is a few pixels
/// big ([`cardinal_core::lod::PICTURE_TINY_PX`]) and the picture's color is known.
fn picture_color(pic: &cardinal_core::Picture, frame: &Rect, view: &View) -> Option<Rgba> {
    let tiny =
        view.zoom < 1.0 && frame.w.max(frame.h) * view.zoom < cardinal_core::lod::PICTURE_TINY_PX;
    tiny.then(|| crate::render::picture::color(pic)).flatten()
}

/// A picture's `frame`, its corners rounded by `radius`, filled with `color`: what stands in for the picture where
/// it is not painted, covering exactly what it would.
fn picture_fill(frame: Rect, radius: f32, color: Rgba, view: &View) -> gpui::PaintQuad {
    gpui::fill(view.rect(frame), hsla(color)).corner_radii(Corners::all(px(radius * view.zoom)))
}

/// Paints `prims` in order. Primitives whose padded extent does not intersect the visible area are skipped.
///
/// Strokes are at least 0.75 pixels wide so hairlines stay visible when zoomed out. Text under 5.5 pixels on
/// screen is drawn as a faint placeholder bar instead of shaped text.
pub fn paint(prims: &[Prim], view: &View, window: &mut Window, cx: &mut App) {
    paint_with(prims, view, None, window, cx);
}

/// [`paint`], taking the paths of `prims` from `paths` when it holds them, shifted and scaled to `view`.
pub fn paint_with(
    prims: &[Prim],
    view: &View,
    paths: Option<&PathCache>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(cache) = paths {
        if cache.scale.get() != window.scale_factor() {
            cache.scale.set(window.scale_factor());
            cache.paths.borrow_mut().clear();
        }
    }
    let mut rest = prims;
    loop {
        let at = rest
            .iter()
            .position(|p| matches!(p, Prim::Clip(Some(_))))
            .unwrap_or(rest.len());
        paint_unclipped(&rest[..at], view, paths, window, cx);
        let Some(Prim::Clip(Some(rect))) = rest.get(at) else {
            return;
        };
        let inner = &rest[at + 1..];
        let end = crate::render::scene::clip_end(inner);
        let bounds = view.rect(*rect);
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
            paint_with(&inner[..end], view, paths, window, cx)
        });
        rest = inner.get(end + 1..).unwrap_or_default();
    }
}

/// Paints `prims`, which hold no clip, in [`layers`].
fn paint_unclipped(
    prims: &[Prim],
    view: &View,
    paths: Option<&PathCache>,
    window: &mut Window,
    cx: &mut App,
) {
    let mask = window.content_mask().bounds;
    let tl = view.to_diagram(mask.origin);
    let br = view.to_diagram(mask.bottom_right());
    let visible = Rect::new(tl.x, tl.y, br.x - tl.x, br.y - tl.y);
    let shown: Vec<&Prim> = prims
        .iter()
        .filter(|p| extent(p).intersects(&visible))
        .collect();
    for run in layers(&shown, view, mask) {
        let Some(run) = shown.get(run) else {
            continue;
        };
        window.paint_layer(|window| {
            for prim in run {
                paint_prim(prim, view, paths, window, cx);
            }
        });
    }
}

/// The kinds of GPUI primitive a [`Prim`] paints, in the order GPUI draws the kinds of one layer.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Quad = 1,
    Path,
    Sprite,
}

/// The lowest and the highest [`Kind`] `prim` paints at `view`'s zoom.
fn kinds(prim: &Prim, view: &View) -> (Kind, Kind) {
    let dashed = |stroke: &Option<Stroke>| stroke.as_ref().is_some_and(|s| s.dash.is_some());
    match prim {
        Prim::Rect { stroke, .. } if dashed(stroke) => (Kind::Quad, Kind::Path),
        Prim::Rect { .. } => (Kind::Quad, Kind::Quad),
        Prim::Ellipse { r, stroke, .. } if (r.w - r.h).abs() < 0.5 && !dashed(stroke) => {
            (Kind::Quad, Kind::Quad)
        }
        Prim::Ellipse { .. } | Prim::Path { .. } => (Kind::Path, Kind::Path),
        Prim::Text(text) if text.size * view.zoom < GREEK_BELOW_PX => (Kind::Quad, Kind::Quad),
        Prim::Text(_) => (Kind::Quad, Kind::Sprite),
        Prim::Picture { pic, frame, .. }
            if picture_color(pic, frame, view).is_some() || !crate::render::picture::shown(pic) =>
        {
            (Kind::Quad, Kind::Quad)
        }
        Prim::Image { .. } | Prim::Picture { .. } | Prim::Clip(_) => (Kind::Sprite, Kind::Sprite),
    }
}

/// Side of the cells [`layers`] tracks overlaps in, in window pixels.
const LAYER_CELL_PX: f32 = 64.0;

/// Splits `prims` into runs that each paint as one GPUI layer and look the same as painting them one by one.
///
/// GPUI orders every primitive painted outside a layer against all the earlier ones it overlaps, through a bounds
/// tree; with flowchart-800 fitted, replaying the cached scene's 9 000 primitives and background dots took 14 ms of
/// every frame, and 2.5 ms in layers. A layer is placed once, but draws its primitives by kind
/// (quads, then paths, then sprites) rather than in paint order, so a run ends before a primitive that would be
/// drawn under an earlier one of a later kind it may overlap. Overlap is judged per cell of `mask`, conservatively.
fn layers(prims: &[&Prim], view: &View, mask: Bounds<Pixels>) -> Vec<std::ops::Range<usize>> {
    let columns = (f32::from(mask.size.width) / LAYER_CELL_PX).ceil().max(1.0) as usize;
    let rows = (f32::from(mask.size.height) / LAYER_CELL_PX)
        .ceil()
        .max(1.0) as usize;
    let mut highest = vec![0u8; columns * rows];
    let cells = |prim: &Prim| {
        let screen = view.rect(extent(prim));
        let cell = |at: Pixels, origin: Pixels, count: usize| {
            (f32::from(at - origin) / LAYER_CELL_PX)
                .floor()
                .clamp(0.0, count as f32 - 1.0) as usize
        };
        let left = cell(screen.origin.x - px(2.0), mask.origin.x, columns);
        let right = cell(screen.right() + px(2.0), mask.origin.x, columns);
        let top = cell(screen.origin.y - px(2.0), mask.origin.y, rows);
        let bottom = cell(screen.bottom() + px(2.0), mask.origin.y, rows);
        (top..=bottom).flat_map(move |row| (left..=right).map(move |column| row * columns + column))
    };
    let mut runs = Vec::new();
    let mut start = 0;
    for (i, prim) in prims.iter().enumerate() {
        let (low, high) = kinds(prim, view);
        let hidden = cells(prim).any(|cell| highest.get(cell).is_some_and(|k| *k > low as u8));
        if hidden {
            runs.push(start..i);
            start = i;
            highest.fill(0);
        }
        for cell in cells(prim) {
            if let Some(k) = highest.get_mut(cell) {
                *k = (*k).max(high as u8);
            }
        }
    }
    runs.push(start..prims.len());
    runs
}

/// Paints one primitive that holds no clip.
fn paint_prim(
    prim: &Prim,
    view: &View,
    paths: Option<&PathCache>,
    window: &mut Window,
    cx: &mut App,
) {
    let pen = &mut Pen {
        cache: paths,
        key: std::ptr::from_ref(prim).addr(),
        next: 0,
    };
    // A paint call that fails leaves its piece blank for one frame; the next frame tries again.
    match prim {
        Prim::Rect {
            r,
            fill,
            stroke,
            radius,
        } => {
            let screen = view.rect(*r);
            let (bw, bc) = match stroke {
                Some(stroke) => (
                    px((stroke.width * view.zoom).max(MIN_STROKE)),
                    hsla(stroke.color),
                ),
                None => (px(0.0), gpui::transparent_black()),
            };
            if let Some(dashed) = stroke.as_ref().filter(|s| s.dash.is_some()) {
                if let Some(fill) = fill {
                    window.paint_quad(quad(
                        screen,
                        px(radius * view.zoom),
                        Background::from(hsla(*fill)),
                        px(0.0),
                        gpui::transparent_black(),
                        Default::default(),
                    ));
                }
                let pts = rounded_outline(*r, *radius);
                stroke_poly(view, &pts, true, dashed, pen, window);
            } else {
                let bg = fill.map(hsla).unwrap_or(gpui::transparent_black());
                window.paint_quad(quad(
                    screen,
                    px(radius * view.zoom),
                    Background::from(bg),
                    bw,
                    bc,
                    Default::default(),
                ));
            }
        }
        Prim::Ellipse { r, fill, stroke } => {
            if (r.w - r.h).abs() < 0.5 && !stroke.is_some_and(|s| s.dash.is_some()) {
                let screen = view.rect(*r);
                let (bw, bc) = match stroke {
                    Some(stroke) => (
                        px((stroke.width * view.zoom).max(MIN_STROKE)),
                        hsla(stroke.color),
                    ),
                    None => (px(0.0), gpui::transparent_black()),
                };
                let bg = fill.map(hsla).unwrap_or(gpui::transparent_black());
                window.paint_quad(quad(
                    screen,
                    px(r.w * view.zoom / 2.0),
                    Background::from(bg),
                    bw,
                    bc,
                    Default::default(),
                ));
            } else {
                let pts = ellipse_pts(*r);
                if let Some(fill) = fill {
                    fill_poly(view, &pts, *fill, pen, window);
                }
                if let Some(stroke) = stroke {
                    stroke_poly(view, &pts, true, stroke, pen, window);
                }
            }
        }
        Prim::Path {
            pts,
            closed,
            fill,
            stroke,
        } => {
            if let Some(fill) = fill {
                fill_poly(view, pts, *fill, pen, window);
            }
            if let Some(stroke) = stroke {
                stroke_poly(view, pts, *closed, stroke, pen, window);
            }
        }
        Prim::Image { r, icon } => paint_icon(view, *r, icon, window),
        Prim::Clip(_) => {}
        Prim::Picture {
            r,
            pic,
            frame,
            radius,
            placeholder,
        } => {
            if let Some(color) = picture_color(pic, frame, view) {
                window.paint_quad(picture_fill(*frame, *radius, color, view));
                return;
            }
            let image = match crate::render::picture::decoded(pic, view.zoom < 1.0, cx) {
                crate::render::picture::Decoded::Ready(image) => image,
                crate::render::picture::Decoded::Pending => {
                    window.paint_quad(picture_fill(*frame, *radius, *placeholder, view));
                    return;
                }
                crate::render::picture::Decoded::Unreadable => return,
            };
            let image = if view.zoom < 1.0 {
                let side = r.w.max(r.h) * view.zoom * window.scale_factor();
                crate::render::picture::image_for(pic, image, side, cx)
            } else {
                image
            };
            let corners = Corners::all(px(radius * view.zoom));
            // A frame that fails to paint a picture is redrawn on the next one; there is nothing to report.
            window
                .paint_image(view.rect(*frame), view.rect(*r), corners, image, 0, false)
                .ok();
        }
        Prim::Text(text) => {
            let size_px = text.size * view.zoom;
            if size_px < GREEK_BELOW_PX {
                greek(text, view, window);
                return;
            }
            let family = |mono: bool| {
                text.family.clone().unwrap_or_else(|| {
                    if mono {
                        MONO_FONT.to_string()
                    } else {
                        UI_FONT.to_string()
                    }
                })
            };
            let runs: Vec<TextRun> = text
                .pieces()
                .into_iter()
                .map(|piece| {
                    let mut run_font = font(family(piece.mono));
                    run_font.weight = if piece.bold {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    };
                    run_font.style = if piece.italic {
                        FontStyle::Italic
                    } else {
                        FontStyle::Normal
                    };
                    let thickness = px((size_px / 14.0).max(1.0));
                    TextRun {
                        len: piece.text.len(),
                        font: run_font,
                        color: hsla(piece.color),
                        background_color: piece.highlight.map(hsla),
                        underline: piece.underline.then_some(gpui::UnderlineStyle {
                            thickness,
                            color: None,
                            wavy: false,
                        }),
                        strikethrough: piece.strike.then_some(gpui::StrikethroughStyle {
                            thickness,
                            color: None,
                        }),
                    }
                })
                .collect();
            let line_h = px(size_px * 1.3);
            let shaped =
                window
                    .text_system()
                    .shape_line(text.text.clone().into(), px(size_px), &runs, None);
            let bounds = view.rect(text.rect);
            let w = shaped.width;
            let x = match text.align {
                Align::Left => bounds.origin.x,
                Align::Center => bounds.origin.x + (bounds.size.width - w) / 2.0,
                Align::Right => bounds.origin.x + bounds.size.width - w,
            };
            let y = bounds.origin.y + (bounds.size.height - line_h) / 2.0;
            // A text run that fails to paint is redrawn on the next frame; there is nothing to report.
            shaped
                .paint_background(point(x, y), line_h, TextAlign::Left, None, window, cx)
                .ok();
            shaped
                .paint(point(x, y), line_h, TextAlign::Left, None, window, cx)
                .ok();
        }
    }
}

fn greek(text_prim: &crate::render::scene::TextPrim, view: &View, window: &mut Window) {
    let chars = text_prim.text.chars().count() as f32;
    if chars == 0.0 {
        return;
    }
    let w = (chars * text_prim.size * crate::render::scene::CHAR_EM)
        .min(text_prim.rect.w.max(text_prim.size));
    let h = text_prim.size * 0.42;
    let x = match text_prim.align {
        Align::Left => text_prim.rect.x,
        Align::Center => text_prim.rect.x + (text_prim.rect.w - w) / 2.0,
        Align::Right => text_prim.rect.right() - w,
    };
    let y = text_prim.rect.y + (text_prim.rect.h - h) / 2.0;
    let mut color = hsla(text_prim.color);
    color.a *= 0.28;
    window.paint_quad(quad(
        view.rect(Rect::new(x, y, w, h)),
        px(h * view.zoom / 2.0),
        Background::from(color),
        px(0.0),
        gpui::transparent_black(),
        Default::default(),
    ));
}

thread_local! {
    /// Icon pictures already handed to GPUI, by icon and side in pixels.
    static ICON_IMAGES: RefCell<HashMap<(crate::render::services::IconKey, u32), IconPicture>> = RefCell::default();
    /// Counts the sheets painted, to tell the icons on screen from those of a zoom gone by.
    static ICON_SHEET: Cell<u64> = const { Cell::new(0) };
    /// The bytes of icon pictures at which [`free_old_icons`] acts next.
    static ICON_LIMIT: Cell<u64> = const { Cell::new(ICON_BYTES) };
}

/// Icon pictures kept before those off screen are freed.
const ICON_BYTES: u64 = 64 * 1024 * 1024;

struct IconPicture {
    /// `None` for an icon that failed to draw.
    image: Option<Arc<RenderImage>>,
    /// The sheet that asked for it last.
    sheet: u64,
}

/// Frees the icon pictures the sheet just painted did not use once all of them pass the limit: a zoom leaves one of
/// every icon at every size on its way. The limit follows what is on screen, so a sheet larger than it is not drawn
/// again and again.
pub(crate) fn free_old_icons(cx: &mut App) {
    let sheet = ICON_SHEET.replace(ICON_SHEET.get() + 1);
    if icon_bytes() <= ICON_LIMIT.get() {
        return;
    }
    let freed = ICON_IMAGES.with_borrow_mut(|cache| {
        cache
            .extract_if(|_, icon| icon.sheet != sheet)
            .filter_map(|(_, icon)| icon.image)
            .collect()
    });
    ICON_LIMIT.set(ICON_BYTES.max(2 * icon_bytes()));
    crate::render::picture::drop_images(freed, cx);
}

/// Paints service icon `icon` in the largest square centered in `rect`, from a picture drawn at its on-screen size
/// rounded up to 16 pixels so zooming reuses pictures.
fn paint_icon(view: &View, rect: Rect, icon: &crate::render::services::Icon, window: &mut Window) {
    // A failed paint leaves the icon blank for one frame.
    let edge = rect.w.min(rect.h);
    let square = Rect::new(
        rect.x + (rect.w - edge) / 2.0,
        rect.y + (rect.h - edge) / 2.0,
        edge,
        edge,
    );
    let side =
        ((edge * view.zoom * window.scale_factor() / 16.0).ceil() as u32 * 16).clamp(16, 1024);
    if let Some(image) = icon_picture(icon, side) {
        let bounds = view.rect(square);
        // A frame that fails to paint is redrawn on the next one; there is nothing to report.
        window
            .paint_image(bounds, bounds, Corners::default(), image, 0, false)
            .ok();
    }
}

/// Service icon `icon` drawn `side` pixels square, kept for the next frame; `None` when it fails to draw.
pub(crate) fn icon_picture(
    icon: &crate::render::services::Icon,
    side: u32,
) -> Option<Arc<RenderImage>> {
    ICON_IMAGES.with(|cache| {
        let mut cache = cache.borrow_mut();
        let picture = cache
            .entry((icon.key(), side))
            .or_insert_with(|| IconPicture {
                image: icon_image(icon, side),
                sheet: 0,
            });
        picture.sheet = ICON_SHEET.get();
        picture.image.clone()
    })
}

/// Bytes of the icon pictures [`icon_picture`] keeps.
pub(crate) fn icon_bytes() -> u64 {
    ICON_IMAGES.with(|cache| {
        cache
            .borrow()
            .values()
            .filter_map(|icon| icon.image.as_ref())
            .map(|image| crate::render::picture::bytes_of(image))
            .sum()
    })
}

/// `icon` drawn `side` pixels square, with straight alpha.
fn icon_image(icon: &crate::render::services::Icon, side: u32) -> Option<Arc<RenderImage>> {
    let pix = icon.raster(side, side)?;
    let mut data = Vec::with_capacity(pix.data().len());
    for px in pix.pixels() {
        let color_u8 = px.demultiply();
        data.extend([
            color_u8.red(),
            color_u8.green(),
            color_u8.blue(),
            color_u8.alpha(),
        ]);
    }
    let buffer = image::RgbaImage::from_raw(side, side, data)?;
    Some(crate::render::picture::gpui_image(buffer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_placeholder_covers_exactly_the_picture() {
        let view = View {
            ox: 12.5,
            oy: -40.0,
            zoom: 0.35,
        };
        let frame = Rect::new(100.0, 60.0, 256.0, 192.0);
        let placeholder = picture_fill(frame, 8.0, gpui::rgb(0xeeeeee), &view);
        assert_eq!(placeholder.bounds, view.rect(frame));
        assert_eq!(placeholder.corner_radii, Corners::all(px(8.0 * view.zoom)));
    }

    #[test]
    fn a_path_refit_to_another_view_lands_where_that_view_paints_its_points() {
        let from = View {
            ox: 40.0,
            oy: -12.0,
            zoom: 0.3,
        };
        let to = View {
            ox: -75.5,
            oy: 210.25,
            zoom: 0.45,
        };
        let (scale, offset) = refit(Pen::origin(&from), from.zoom, &to);
        assert!((scale - 1.5).abs() < 1e-6);
        for at in [
            Point::new(0.0, 0.0),
            Point::new(812.5, -96.0),
            Point::new(-40.0, 3000.0),
        ] {
            let before = from.to_screen(at);
            let after = to.to_screen(at);
            let moved = point(before.x * scale + offset.x, before.y * scale + offset.y);
            assert!((f32::from(moved.x - after.x)).abs() < 1e-2, "{at:?}");
            assert!((f32::from(moved.y - after.y)).abs() < 1e-2, "{at:?}");
        }
    }

    #[test]
    fn a_path_refit_to_its_own_zoom_is_only_shifted() {
        let from = View {
            ox: 40.0,
            oy: -12.0,
            zoom: 0.3,
        };
        let to = View {
            ox: 55.0,
            oy: 8.0,
            ..from
        };
        let (scale, offset) = refit(Pen::origin(&from), from.zoom, &to);
        assert_eq!(scale, 1.0);
        assert_eq!(offset, point(px(15.0), px(20.0)));
        let (scale, offset) = refit(Pen::origin(&from), from.zoom, &from);
        assert_eq!((scale, offset), (1.0, point(px(0.0), px(0.0))));
    }
}
