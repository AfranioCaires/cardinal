//! Builds the primitive list for a diagram.
//!
//! [`build`] emits primitives in paint order: wide text boxes, legends and container shapes first, so they work as backgrounds;
//! then links; then every other element; then cardinality labels, which must stay on top of the lines they
//! annotate. The per-kind drawing is in the sub-modules: `element` dispatches on the element kind and uses
//! `table`, `note` and `shape` for the complex ones, while `link` draws lines, arrowheads, cardinality text
//! and crow's-foot symbols. Colors come from [`Tokens`] so the same code serves the dark canvas and the always-light exports.

use std::collections::HashSet;

use cardinal_core::extra::{self, StrokeStyle};
use cardinal_core::layout::{self};
use cardinal_core::{Color, Diagram, Element, ElementId, ElementKind, Point, Rect};
use gpui::Rgba;

use crate::theme::Tokens;

/// Outline style of a primitive.
#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    pub color: Rgba,
    /// Line width in diagram units; the painter scales it by zoom with a floor of 0.75 pixels.
    pub width: f32,
    /// Dash and gap lengths in diagram units, or `None` for a solid line.
    pub dash: Option<[f32; 2]>,
}

/// The dash of a dashed line.
pub const DASH: [f32; 2] = [5.0, 3.0];
/// The dash of a dotted line; dashes shorter than 2 units are painted with round caps.
pub const DOT: [f32; 2] = [1.5, 4.0];

/// Horizontal alignment of text inside its rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

impl From<cardinal_core::TextAlign> for Align {
    fn from(a: cardinal_core::TextAlign) -> Self {
        match a {
            cardinal_core::TextAlign::Left => Align::Left,
            cardinal_core::TextAlign::Center => Align::Center,
            cardinal_core::TextAlign::Right => Align::Right,
        }
    }
}

/// A single line of text.
#[derive(Clone, Debug)]
pub struct TextPrim {
    /// Box the text is aligned within and centered vertically in; text is not wrapped or clipped to it.
    pub rect: Rect,
    pub text: String,
    /// Font size in diagram units.
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
    /// Font family chosen by the user for this element, or `None` for the UI (or monospace) font.
    pub family: Option<String>,
    pub color: Rgba,
    pub align: Align,
    /// Consecutive stretches of `text` with their own style; empty draws the whole text alike.
    pub runs: Vec<Run>,
}

/// A stretch of a [`TextPrim`], `len` bytes long, with its own weight, slant, lines or colors; `None` keeps the primitive's.
#[derive(Clone, Copy, Debug, Default)]
pub struct Run {
    pub len: usize,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: bool,
    pub strike: bool,
    pub color: Option<Rgba>,
    pub highlight: Option<Rgba>,
}

/// A stretch of a [`TextPrim`] drawn in one style.
#[derive(Clone, Copy, Debug)]
pub struct Piece<'a> {
    pub text: &'a str,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: Rgba,
    pub highlight: Option<Rgba>,
}

impl TextPrim {
    /// The text cut into stretches of one style.
    pub fn pieces(&self) -> Vec<Piece<'_>> {
        if self.runs.is_empty() {
            return vec![Piece {
                text: &self.text,
                bold: self.bold,
                italic: self.italic,
                underline: false,
                strike: false,
                color: self.color,
                highlight: None,
            }];
        }
        let mut at = 0;
        self.runs
            .iter()
            .map(|r| {
                let text = self.text.get(at..at + r.len).unwrap_or_default();
                at += r.len;
                Piece {
                    text,
                    bold: r.bold.unwrap_or(self.bold),
                    italic: r.italic.unwrap_or(self.italic),
                    underline: r.underline,
                    strike: r.strike,
                    color: r.color.unwrap_or(self.color),
                    highlight: r.highlight,
                }
            })
            .collect()
    }
}

/// One drawing primitive, in diagram coordinates.
#[derive(Clone, Debug)]
pub enum Prim {
    /// Rectangle with rounded corners of `radius` diagram units.
    Rect {
        r: Rect,
        fill: Option<Rgba>,
        stroke: Option<Stroke>,
        radius: f32,
    },
    Ellipse {
        r: Rect,
        fill: Option<Rgba>,
        stroke: Option<Stroke>,
    },
    /// Polyline or polygon through `pts`. `fill` applies only when `closed`.
    Path {
        pts: Vec<Point>,
        closed: bool,
        fill: Option<Rgba>,
        stroke: Option<Stroke>,
    },
    Text(TextPrim),
    /// A bundled service icon ([`crate::render::services`]) fitted into `r`, keeping its proportions.
    Image {
        r: Rect,
        icon: &'static str,
    },
    /// An image embedded in the diagram, stretched over `r` and shown inside `frame`, whose corners are rounded by
    /// `radius`; `frame` is `r` unless the image is cropped.
    Picture {
        r: Rect,
        pic: cardinal_core::Picture,
        frame: Rect,
        radius: f32,
    },
    /// With a rectangle, starts clipping what follows to it, inside any clip already started; with `None`, ends the
    /// last clip started. The contents of an Excalidraw frame are drawn between the two.
    Clip(Option<Rect>),
}

/// Index of the `Prim::Clip(None)` that ends the clip `prims` are drawn in, or the length of `prims` when none does.
pub fn clip_end(prims: &[Prim]) -> usize {
    let mut depth = 0usize;
    for (i, p) in prims.iter().enumerate() {
        match p {
            Prim::Clip(Some(_)) => depth += 1,
            Prim::Clip(None) if depth == 0 => return i,
            Prim::Clip(None) => depth -= 1,
            _ => {}
        }
    }
    prims.len()
}

/// Options for [`build`].
pub struct Paint<'a> {
    pub t: &'a Tokens,
    /// Elements to emphasize, for example the members of the active view.
    pub highlight: &'a HashSet<ElementId>,
    /// Fades everything outside `highlight`; ignored when `highlight` is empty.
    pub dim_others: bool,
    /// Keeps highlighted elements in their normal colors instead of recoloring them with the accent.
    pub keep_ink: bool,
}

/// Highlights nothing, shared by every [`Paint::plain`].
static NO_HIGHLIGHT: std::sync::LazyLock<HashSet<ElementId>> =
    std::sync::LazyLock::new(HashSet::new);

impl<'a> Paint<'a> {
    /// Draws every element in its own colors, with nothing highlighted.
    pub fn plain(t: &'a Tokens) -> Self {
        Paint {
            t,
            highlight: &NO_HIGHLIGHT,
            dim_others: false,
            keep_ink: false,
        }
    }
}

fn rgba(c: Color) -> Rgba {
    Rgba {
        r: c.0 as f32 / 255.0,
        g: c.1 as f32 / 255.0,
        b: c.2 as f32 / 255.0,
        a: c.3 as f32 / 255.0,
    }
}

fn lum(c: Rgba) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn faded(c: Rgba, sheet: Rgba) -> Rgba {
    mix(c, sheet, 0.72)
}

/// Font families that stand for "the default sans-serif" in imported files (legacy Java, draw.io), drawn in the UI font.
const DEFAULT_FAMILIES: [&str; 3] = ["Arial", "Dialog", "Helvetica"];

/// Default line width of element outlines, in diagram units.
pub const STROKE: f32 = 1.5;

mod element;
mod link;
mod note;
mod shape;
/// Hand-drawn look of diagrams marked as sketches.
mod sketch;
pub use sketch::HAND_FONT;
/// BPMN events, gateways, tasks, data, pools and lanes.
mod bpmn;
/// C4 people, systems, containers, components and boundaries.
mod c4;
/// Drawing of a document database collection, with its nested fields.
mod collection;
/// Network devices with their address, and network zones.
mod device;
/// Data flow entities, processes and stores in either notation.
mod dfd;
/// Drawing of feature tree nodes.
mod feature;
/// Covers drawn in one ink and two paper tones.
pub mod mono;
/// Drawing of org chart cards.
mod person;
/// Event Storming sticky notes.
mod sticky;
mod table;
/// Fold buttons of mind map topics.
mod topic;
/// Shapes drawn turned about their center.
mod turn;
/// Drawing of wireframe widgets and their text.
mod widget;

pub(crate) use shape::label_is_bold;

use element::element;
use link::{card, line};

struct Style<'a> {
    t: &'a Tokens,
    ink: Rgba,
    tc: Rgba,
    fill: Rgba,
    b: Rect,
}

struct Ctx<'a> {
    p: &'a Paint<'a>,
    d: &'a Diagram,
    out: Vec<Prim>,
    /// Where the last label of an element ended in its text, so the next line of it is looked up after that.
    rich_at: Option<(ElementId, usize)>,
    /// Paths of the lines drawn so far, which later lines with jumps hop over.
    drawn_lines: Vec<Vec<cardinal_core::Point>>,
}

impl Ctx<'_> {
    fn look(&self, id: ElementId) -> Look {
        if self.p.highlight.contains(&id) {
            return if self.p.keep_ink {
                Look::Normal
            } else {
                Look::Highlighted
            };
        }
        if self.p.dim_others && !self.p.highlight.is_empty() {
            return Look::Faded;
        }
        Look::Normal
    }

    fn state(&self, id: ElementId) -> (Rgba, Rgba) {
        let t = self.p.t;
        match self.look(id) {
            Look::Highlighted => (t.accent, t.accent_text),
            Look::Faded => (faded(t.ink, t.sheet), faded(t.ink, t.sheet)),
            Look::Normal => (t.ink, t.ink),
        }
    }

    fn adapt(&self, c: Rgba) -> Rgba {
        let t = self.p.t;
        let illegible = if t.dark { lum(c) < 0.35 } else { lum(c) > 0.8 };
        if illegible {
            return mix(c, t.ink, 0.6);
        }
        c
    }

    /// A highlighter color behind text: light colors are toned toward the theme fill in a dark theme, so the light
    /// text of that theme stays readable on them.
    fn wash(&self, c: Rgba) -> Rgba {
        let t = self.p.t;
        if t.dark && lum(c) > 0.45 {
            return mix(c, t.shape_fill, 0.6);
        }
        c
    }

    /// Whether `e` is drawn in its own colors rather than highlighted or faded.
    fn plain(&self, e: &Element) -> bool {
        matches!(self.look(e.id), Look::Normal) && !self.p.highlight.contains(&e.id)
    }

    /// The fill of `e`: its own color, toned down toward the theme fill when a light color meets a dark theme.
    fn fill_of(&self, e: &Element) -> Rgba {
        let t = self.p.t;
        match e.style.fill.map(rgba) {
            // A see-through fill stays see-through rather than being toned toward the theme fill.
            Some(c) if c.a == 0.0 => c,
            Some(c) if t.dark && lum(c) > 0.45 => mix(c, t.shape_fill, 0.72),
            Some(c) => c,
            None => t.shape_fill,
        }
    }

    /// The outline of `e`: its own border color when set and the element is drawn plainly, `base` otherwise.
    fn border_of(&self, e: &Element, base: Rgba) -> Rgba {
        e.style
            .border
            .filter(|_| self.plain(e))
            .map(|c| self.adapt(rgba(c)))
            .unwrap_or(base)
    }

    /// The text color of `e` over `fill`: its own color, or `base`, swapped for black or white when it would not read.
    fn text_on(&self, e: &Element, base: Rgba, fill: Rgba) -> Rgba {
        if !self.plain(e) {
            return base;
        }
        let want = e.style.text_color.map(rgba).unwrap_or(base);
        // Text over a see-through fill is read against the sheet behind it.
        let fill = Some(fill).filter(|f| f.a > 0.0).unwrap_or(self.p.t.sheet);
        if (lum(want) - lum(fill)).abs() >= 0.4 {
            return want;
        }
        let v = if lum(fill) > 0.5 { 0.1 } else { 0.95 };
        Rgba {
            r: v,
            g: v,
            b: v,
            a: 1.0,
        }
    }

    /// The text color of `e` on a line or label with no fill of its own: its own color, or `base`.
    fn text_color(&self, e: &Element, base: Rgba) -> Rgba {
        if !self.plain(e) {
            return base;
        }
        e.style
            .text_color
            .map(|c| self.adapt(rgba(c)))
            .unwrap_or(base)
    }

    fn label(
        &mut self,
        e: &Element,
        r: Rect,
        text: &str,
        color: Rgba,
        size: f32,
        bold: bool,
        align: Align,
    ) {
        if text.trim().is_empty() {
            return;
        }
        let (size, bold, italic, family) = match &e.style.font {
            Some(f) => (
                f.size.clamp(7.0, 40.0),
                f.bold,
                f.italic,
                Some(f.family.clone())
                    .filter(|f| !DEFAULT_FAMILIES.iter().any(|d| f.eq_ignore_ascii_case(d))),
            ),
            None => (size, bold, false, None),
        };
        let runs = self.rich_runs(e, text);
        self.out.push(Prim::Text(TextPrim {
            rect: r,
            text: text.to_string(),
            size,
            bold,
            italic,
            mono: false,
            family,
            color,
            align,
            runs,
        }));
    }

    /// The runs of `text`, a line of the text of `e`, from the element's rich text; empty when it has none.
    fn rich_runs(&mut self, e: &Element, text: &str) -> Vec<Run> {
        let spans = e.rich.as_ref().map_or(&[][..], |r| r.spans_for(&e.text));
        if spans.is_empty() {
            return Vec::new();
        }
        let from = match self.rich_at {
            Some((id, at)) if id == e.id => at,
            _ => 0,
        };
        let found = e
            .text
            .get(from..)
            .and_then(|rest| rest.find(text))
            .map(|i| from + i)
            .or_else(|| e.text.find(text));
        let Some(start) = found else {
            return Vec::new();
        };
        let end = start + text.len();
        self.rich_at = Some((e.id, end));
        let plain = self.plain(e);
        let mut runs = Vec::new();
        let mut at = start;
        for s in spans.iter().filter(|s| s.end > start && s.start < end) {
            let (a, b) = (s.start.max(start), s.end.min(end));
            if a > at {
                runs.push(Run {
                    len: a - at,
                    ..Run::default()
                });
            }
            runs.push(Run {
                len: b - a,
                bold: s.bold,
                italic: s.italic,
                underline: s.underline.unwrap_or(false),
                strike: s.strike.unwrap_or(false),
                color: s.color.filter(|_| plain).map(|c| self.adapt(rgba(c))),
                highlight: s.highlight.filter(|_| plain).map(|c| self.wash(rgba(c))),
            });
            at = b;
        }
        if end > at {
            runs.push(Run {
                len: end - at,
                ..Run::default()
            });
        }
        runs
    }

    fn text(
        &mut self,
        r: Rect,
        text: impl Into<String>,
        size: f32,
        color: Rgba,
        align: Align,
        mono: bool,
        bold: bool,
    ) {
        self.out.push(Prim::Text(TextPrim {
            rect: r,
            text: text.into(),
            size,
            bold,
            italic: false,
            mono,
            family: None,
            color,
            align,
            runs: Vec::new(),
        }));
    }

    fn stroke(&self, color: Rgba) -> Option<Stroke> {
        Some(Stroke {
            color,
            width: STROKE,
            dash: None,
        })
    }

    /// Writes the text of `e` wrapped to the width of `r` at `size`, one line every `line_h`, the block centered
    /// in `r`.
    fn centered_lines(&mut self, e: &Element, r: Rect, color: Rgba, size: f32, line_h: f32) {
        let lines: Vec<String> = e
            .text
            .lines()
            .flat_map(|l| wrap(l.trim(), r.w, size))
            .collect();
        let mut y = r.center().y - lines.len() as f32 * line_h / 2.0;
        for line in lines {
            self.label(
                e,
                Rect::new(r.x, y, r.w, line_h),
                &line,
                color,
                size,
                false,
                Align::Center,
            );
            y += line_h;
        }
    }

    /// Paints glyph `parts`: closed parts take `fill`, solid ones the `ink`, and with `stroked` every part is
    /// outlined in the `ink`, dashed where the part asks.
    fn parts(
        &mut self,
        parts: Vec<crate::render::glyphs::Part>,
        fill: Option<Rgba>,
        ink: Rgba,
        stroked: bool,
    ) {
        for part in parts {
            let stroke = self.stroke(ink).filter(|_| stroked).map(|st| Stroke {
                dash: part.dashed.then_some(DASH),
                ..st
            });
            self.out.push(Prim::Path {
                fill: [fill.filter(|_| part.closed), Some(ink)][part.solid as usize],
                pts: part.pts,
                closed: part.closed,
                stroke,
            });
        }
    }
}

/// Builds the primitives of `d`, in paint order: layer by layer, skipping hidden layers.
///
/// Routes of links are computed once and shared for the whole call through `cardinal_core::route::with_routes`.
pub fn build(d: &Diagram, p: &Paint) -> Vec<Prim> {
    cardinal_core::route::with_routes(d, || build_inner(d, p))
}

fn build_inner(d: &Diagram, p: &Paint) -> Vec<Prim> {
    let mut cx = Ctx {
        p,
        d,
        out: Vec::with_capacity(d.elements.len() * 3),
        rich_at: None,
        drawn_lines: Vec::new(),
    };
    let sketchy = d.sketched();
    let excalidraw = d.kind.spec().whiteboard;
    let rough = cardinal_core::extra::sketch_level(&d.extra).unwrap_or(1) as f32;
    // Each element is roughened right after it is drawn, so freehand strokes can be left as the hand drew them.
    let drawn = |cx: &mut Vec<Prim>, e: &Element, from: usize| {
        pen(&mut cx[from..], e, excalidraw);
        let frame = cardinal_core::shapes::is_frame(e);
        if sketchy && !frame && !extra::freehand(&e.extra) {
            sketch::roughen(cx, from, sketch::Look::of(e, rough));
        }
        let angle = layout::turn(e);
        if angle != 0.0 {
            turn::turn(&mut cx[from..], layout::drawn_bounds(e).center(), angle);
        }
        if let Some(f) = frame_of(d, e) {
            cx.insert(from, Prim::Clip(Some(layout::drawn_bounds(f))));
            cx.push(Prim::Clip(None));
        }
    };
    for layer in 0..d.layers.len().max(1) {
        let on: Vec<&Element> = d
            .elements
            .iter()
            .filter(|e| d.layer_index(e) == layer && d.shown(e))
            .collect();
        for e in on.iter().filter(|e| is_background(e)) {
            let from = cx.out.len();
            element(&mut cx, e);
            drawn(&mut cx.out, e, from);
        }
        for e in on.iter().filter(|e| e.line().is_some()) {
            let from = cx.out.len();
            line(&mut cx, d, e);
            drawn(&mut cx.out, e, from);
        }
        for e in on.iter().filter(|e| {
            !e.kind.is_connector() && !is_background(e)
        }) {
            let from = cx.out.len();
            element(&mut cx, e);
            drawn(&mut cx.out, e, from);
        }
        for e in on
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Cardinality(_)))
        {
            let from = cx.out.len();
            card(&mut cx, d, e);
            drawn(&mut cx.out, e, from);
        }
    }
    cx.out
}

/// The Excalidraw frame holding `e`, whose bounds clip it.
fn frame_of<'a>(d: &'a Diagram, e: &Element) -> Option<&'a Element> {
    e.owner
        .and_then(|o| d.get(o))
        .filter(|f| cardinal_core::shapes::is_frame(f))
}

/// Applies the outline width, dash and corner extras of `e` to its primitives from `from`.
///
/// On an Excalidraw board outlines default to 1 unit, Excalidraw's own 2 pixel pen. Lines take their dash from
/// [`line_dash`] instead, so their arrowheads stay solid.
fn pen(out: &mut [Prim], e: &Element, excalidraw: bool) {
    if e.kind.is_line() {
        return;
    }
    let width = extra::stroke_width(&e.extra).or(excalidraw.then_some(1.0));
    let dash = match StrokeStyle::of(&e.extra) {
        StrokeStyle::Dashed => Some(DASH),
        StrokeStyle::Dotted => Some(DOT),
        StrokeStyle::Solid => None,
    };
    let round = extra::rounded(&e.extra);
    for p in out {
        let stroke = match p {
            Prim::Rect {
                r, stroke, radius, ..
            } => {
                if round && *radius < 0.5 {
                    *radius = crate::render::glyphs::rounded_radius(*r);
                }
                stroke
            }
            Prim::Ellipse { stroke, .. } | Prim::Path { stroke, .. } => stroke,
            _ => continue,
        };
        if let Some(s) = stroke {
            s.width = width.unwrap_or(s.width);
            s.dash = dash.or(s.dash);
        }
    }
}

/// The dash of line `e`: dotted when its [`cardinal_core::extra::STROKE_STYLE`] says so, else dashed when `dashed`.
pub(super) fn line_dash(e: &Element, dashed: bool) -> Option<[f32; 2]> {
    match StrokeStyle::of(&e.extra) {
        StrokeStyle::Dotted => Some(DOT),
        _ => dashed.then_some(DASH),
    }
}

/// Whether `e` is painted before the links: wide top-level text boxes and legends, and container shapes
/// such as swimlanes, UML frames and elements marked as containers, whose fill would otherwise hide the links inside them.
fn is_background(e: &Element) -> bool {
    let wide_text = matches!(e.kind, ElementKind::Text | ElementKind::Legend { .. })
        && e.parent.is_none()
        && e.bounds.w > 200.0;
    wide_text || cardinal_core::shapes::holds_others(e)
}

/// Key badge of a table field: `PK FK`, `PK`, `FK`, `UQ` or empty.
pub fn key_tag(f: &cardinal_core::Field) -> &'static str {
    if f.primary_key && f.foreign_key {
        return "PK FK";
    }
    if f.primary_key {
        return "PK";
    }
    if f.foreign_key {
        return "FK";
    }
    if f.unique {
        "UQ"
    } else {
        ""
    }
}

/// Bounding box of everything drawn, or a 400x300 box for an empty diagram so that exports are never empty.
///
/// Besides the elements this covers what is drawn outside them, such as line labels and self-loops; text
/// width is estimated at [`CHAR_EM`] per character.
pub fn bounds(d: &Diagram) -> Rect {
    bounds_of(d, &build(d, &Paint::plain(&Tokens::light())))
}

/// Like [`bounds`], measuring `prims`, the primitives [`build`] made for `d` in any colors.
pub fn bounds_of(d: &Diagram, prims: &[Prim]) -> Rect {
    let Some(elements) = cardinal_core::route::with_routes(d, || {
        d.elements
            .iter()
            .filter_map(|e| {
                let r = layout::element_rect(d, e);
                frame_of(d, e).map_or(Some(r), |f| r.intersection(&layout::drawn_bounds(f)))
            })
            .reduce(|a, b| a.union(&b))
    }) else {
        return Rect::new(0.0, 0.0, 400.0, 300.0);
    };
    let mut clips: Vec<Rect> = Vec::new();
    let mut out = elements;
    for p in prims {
        match p {
            Prim::Clip(Some(r)) => {
                clips.push(clips.last().and_then(|c| c.intersection(r)).unwrap_or(*r))
            }
            Prim::Clip(None) => {
                clips.pop();
            }
            _ => {
                let seen = drawn_extent(p).and_then(|r| match clips.last() {
                    Some(c) => r.intersection(c),
                    None => Some(r),
                });
                if let Some(r) = seen {
                    out = out.union(&r);
                }
            }
        }
    }
    out
}

/// Area a primitive covers, or `None` for an empty path.
fn drawn_extent(p: &Prim) -> Option<Rect> {
    match p {
        Prim::Rect { r, .. }
        | Prim::Ellipse { r, .. }
        | Prim::Image { r, .. }
        | Prim::Picture { r, .. } => Some(*r),
        Prim::Clip(_) => None,
        Prim::Path { pts, .. } => Rect::around(pts),
        Prim::Text(tp) => {
            let w = tp.text.chars().count() as f32 * tp.size * CHAR_EM;
            let x = match tp.align {
                Align::Left => tp.rect.x,
                Align::Center => tp.rect.center().x - w / 2.0,
                Align::Right => tp.rect.right() - w,
            };
            Some(Rect::new(x, tp.rect.y, w, tp.rect.h))
        }
    }
}

#[derive(Clone, Copy)]
enum Look {
    Highlighted,
    Faded,
    Normal,
}

/// Estimated width of one character, in ems, for text measured without shaping it.
pub(crate) const CHAR_EM: f32 = 0.56;

/// Font size that makes `text` fit `width`, estimating each character as [`CHAR_EM`], clamped between 7 and `size`.
fn fitting_size(text: &str, width: f32, size: f32) -> f32 {
    let chars = text.chars().count().max(1) as f32;
    (width / (chars * CHAR_EM)).clamp(7.0, size)
}

/// Splits `text` into lines no wider than `width` at font `size`, breaking between words and keeping explicit
/// line breaks. A single word wider than `width` stays on its own line. Widths are estimated at [`CHAR_EM`] per character.
pub(crate) fn wrap(text: &str, width: f32, size: f32) -> Vec<String> {
    let max = ((width / (size * CHAR_EM)).floor() as usize).max(1);
    let mut out = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split(' ') {
            let fits = line.is_empty() || line.chars().count() + 1 + word.chars().count() <= max;
            if !fits {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        out.push(line);
    }
    out
}

#[cfg(test)]
mod wrap_tests {
    #[test]
    fn breaks_between_words_and_keeps_newlines() {
        let lines = super::wrap("one two three\nfour", super::CHAR_EM * 10.0 * 9.0, 10.0);
        assert_eq!(lines, vec!["one two", "three", "four"]);
    }
}

#[cfg(test)]
mod clip_tests {
    use super::*;

    #[test]
    fn a_clip_ends_at_its_own_closing_marker() {
        let r = Some(Rect::new(0.0, 0.0, 1.0, 1.0));
        let inner = [
            Prim::Clip(r),
            Prim::Clip(None),
            Prim::Clip(None),
            Prim::Clip(None),
        ];
        assert_eq!(clip_end(&inner), 2);
        assert_eq!(clip_end(&inner[..1]), 1);
    }

    #[test]
    fn a_frame_clips_what_it_holds_in_the_export_bounds() {
        let mut d = Diagram::new(cardinal_core::DiagramKind::Excalidraw, "t");
        let shape = |s: &str| ElementKind::Shape { shape: s.into() };
        let f = d.add(
            shape("sketch_frame"),
            Rect::new(0.0, 0.0, 100.0, 100.0),
            "F",
        );
        let big = d.add(
            shape("sketch_rectangle"),
            Rect::new(50.0, 50.0, 400.0, 400.0),
            "",
        );
        d.get_mut(big).unwrap().owner = Some(f);
        let b = bounds(&d);
        assert!(b.right() < 150.0 && b.bottom() < 150.0, "{b:?}");
    }
}
