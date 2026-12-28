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
    fn from(text_align: cardinal_core::TextAlign) -> Self {
        match text_align {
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
    /// Whether the stretch is set in the monospace face; `None` keeps the primitive's.
    pub mono: Option<bool>,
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
    pub mono: bool,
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
                mono: self.mono,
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
                    mono: r.mono.unwrap_or(self.mono),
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
    /// A service icon ([`crate::render::services`]) fitted into `r`, keeping its proportions.
    Image {
        r: Rect,
        icon: crate::render::services::Icon,
    },
    /// An image embedded in the diagram, stretched over `r` and shown inside `frame`, whose corners are rounded by
    /// `radius`; `frame` is `r` unless the image is cropped. While the image is being decoded the canvas fills
    /// `frame` with `placeholder`.
    Picture {
        r: Rect,
        pic: cardinal_core::Picture,
        frame: Rect,
        radius: f32,
        placeholder: Rgba,
    },
    /// With a rectangle, starts clipping what follows to it, inside any clip already started; with `None`, ends the
    /// last clip started. The contents of an Excalidraw frame are drawn between the two.
    Clip(Option<Rect>),
}

/// Index of the `Prim::Clip(None)` that ends the clip `prims` are drawn in, or the length of `prims` when none does.
pub fn clip_end(prims: &[Prim]) -> usize {
    let mut depth = 0usize;
    for (i, prim) in prims.iter().enumerate() {
        match prim {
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
    pub tokens: &'a Tokens,
    /// Elements to emphasize, for example the members of the active view.
    pub highlight: &'a HashSet<ElementId>,
    /// Fades everything outside `highlight`; ignored when `highlight` is empty.
    pub dim_others: bool,
    /// Keeps highlighted elements in their normal colors instead of recoloring them with the accent.
    pub keep_ink: bool,
    /// Multiplier of every line width. Only the live canvas sets it; exports and thumbnails keep 1.
    pub stroke_scale: f32,
    /// Remaps the colors of the drawing to a set that stays apart in this colour vision.
    pub vision: cardinal_core::palette::ColorVision,
    /// Draws links that have no color of their own in `Tokens::edge`; only the live canvas does.
    pub edge_links: bool,
    /// Draws elements in the design system node style (1px border-token outline, rounded corners); only the live
    /// canvas does, so exports keep their look.
    pub screen_style: bool,
}

/// Highlights nothing, shared by every [`Paint::plain`].
static NO_HIGHLIGHT: std::sync::LazyLock<HashSet<ElementId>> =
    std::sync::LazyLock::new(HashSet::new);

impl<'a> Paint<'a> {
    /// Draws every element in its own colors, with nothing highlighted.
    pub fn plain(tokens: &'a Tokens) -> Self {
        Paint {
            tokens,
            highlight: &NO_HIGHLIGHT,
            dim_others: false,
            keep_ink: false,
            stroke_scale: 1.0,
            vision: cardinal_core::palette::ColorVision::Standard,
            edge_links: false,
            screen_style: false,
        }
    }

    /// Draws for the screen: lines `scale` times as wide and colors remapped for `vision`.
    pub fn for_screen(mut self, scale: f32, vision: cardinal_core::palette::ColorVision) -> Self {
        self.stroke_scale = scale;
        self.vision = vision;
        self.edge_links = true;
        self.screen_style = true;
        self
    }
}

pub(crate) fn rgba(color: Color) -> Rgba {
    Rgba {
        r: color.0 as f32 / 255.0,
        g: color.1 as f32 / 255.0,
        b: color.2 as f32 / 255.0,
        a: color.3 as f32 / 255.0,
    }
}

fn lum(color: Rgba) -> f32 {
    0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
}

pub(crate) fn mix(from: Rgba, to: Rgba, amount: f32) -> Rgba {
    Rgba {
        r: from.r + (to.r - from.r) * amount,
        g: from.g + (to.g - from.g) * amount,
        b: from.b + (to.b - from.b) * amount,
        a: from.a + (to.a - from.a) * amount,
    }
}

fn faded(color: Rgba, sheet: Rgba) -> Rgba {
    mix(color, sheet, 0.72)
}

/// Font families that stand for "the default sans-serif" in imported files (brModelo 3, draw.io), drawn in the UI font.
const DEFAULT_FAMILIES: [&str; 3] = ["Arial", "Dialog", "Helvetica"];

/// Default line width of element outlines, in diagram units.
pub const STROKE: f32 = 1.5;

mod appearance;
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
pub(crate) use link::arrowheads;
use link::{card, line};

struct Style<'a> {
    tokens: &'a Tokens,
    ink: Rgba,
    tc: Rgba,
    fill: Rgba,
    bounds: Rect,
}

struct Ctx<'a> {
    paint: &'a Paint<'a>,
    diagram: &'a Diagram,
    out: Vec<Prim>,
    /// Where the last label of an element ended in its text, so the next line of it is looked up after that.
    rich_at: Option<(ElementId, usize)>,
    /// Paths of the lines drawn so far, which later lines with jumps hop over.
    drawn_lines: Vec<Vec<cardinal_core::Point>>,
}

impl Ctx<'_> {
    fn look(&self, id: ElementId) -> Look {
        if self.paint.highlight.contains(&id) {
            return if self.paint.keep_ink {
                Look::Normal
            } else {
                Look::Highlighted
            };
        }
        if self.paint.dim_others && !self.paint.highlight.is_empty() {
            return Look::Faded;
        }
        Look::Normal
    }

    fn state(&self, id: ElementId) -> (Rgba, Rgba) {
        let tokens = self.paint.tokens;
        match self.look(id) {
            Look::Highlighted => (tokens.accent, tokens.accent_text),
            Look::Faded => (
                faded(tokens.ink, tokens.sheet),
                faded(tokens.ink, tokens.sheet),
            ),
            Look::Normal => (tokens.ink, tokens.ink),
        }
    }

    fn adapt(&self, color: Rgba) -> Rgba {
        let tokens = self.paint.tokens;
        let illegible = if tokens.dark {
            lum(color) < 0.35
        } else {
            lum(color) > 0.8
        };
        if illegible {
            return mix(color, tokens.ink, 0.6);
        }
        color
    }

    /// A highlighter color behind text: light colors are toned toward the theme fill in a dark theme, so the light
    /// text of that theme stays readable on them.
    fn wash(&self, color: Rgba) -> Rgba {
        let tokens = self.paint.tokens;
        if tokens.dark && lum(color) > 0.45 {
            return mix(color, tokens.shape_fill, 0.6);
        }
        color
    }

    /// Whether `element` is drawn in its own colors rather than highlighted or faded.
    fn plain(&self, element: &Element) -> bool {
        matches!(self.look(element.id), Look::Normal) && !self.paint.highlight.contains(&element.id)
    }

    /// The fill of `element`: its own color, toned down toward the theme fill when a light color meets a dark theme.
    fn fill_of(&self, element: &Element) -> Rgba {
        let tokens = self.paint.tokens;
        match element.style.fill.map(rgba) {
            // A see-through fill stays see-through rather than being toned toward the theme fill.
            Some(color) if color.a == 0.0 => color,
            Some(color) if tokens.dark && lum(color) > 0.45 => mix(color, tokens.shape_fill, 0.72),
            Some(color) => color,
            None => tokens.shape_fill,
        }
    }

    /// The outline of `element`: its own border color when set and the element is drawn plainly, `base` otherwise.
    fn border_of(&self, element: &Element, base: Rgba) -> Rgba {
        element
            .style
            .border
            .filter(|_| self.plain(element))
            .map(|c| self.adapt(rgba(c)))
            .unwrap_or(base)
    }

    /// The text color of `element` over `fill`: its own color, or `base`, swapped for black or white when it would not
    /// read.
    fn text_on(&self, element: &Element, base: Rgba, fill: Rgba) -> Rgba {
        if !self.plain(element) {
            return base;
        }
        let want = element.style.text_color.map(rgba).unwrap_or(base);
        // Text over a see-through fill is read against the sheet behind it.
        let fill = Some(fill)
            .filter(|f| f.a > 0.0)
            .unwrap_or(self.paint.tokens.sheet);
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

    /// The text color of `element` on a line or label with no fill of its own: its own color, or `base`.
    fn text_color(&self, element: &Element, base: Rgba) -> Rgba {
        if !self.plain(element) {
            return base;
        }
        element
            .style
            .text_color
            .map(|c| self.adapt(rgba(c)))
            .unwrap_or(base)
    }

    fn label(
        &mut self,
        element: &Element,
        rect: Rect,
        text: &str,
        color: Rgba,
        size: f32,
        bold: bool,
        align: Align,
    ) {
        if text.trim().is_empty() {
            return;
        }
        let (size, bold, italic, family) = match &element.style.font {
            Some(font) => (
                font.size.clamp(7.0, 40.0),
                font.bold,
                font.italic,
                Some(font.family.clone())
                    .filter(|f| !DEFAULT_FAMILIES.iter().any(|d| f.eq_ignore_ascii_case(d))),
            ),
            None => (size, bold, false, None),
        };
        let runs = self.rich_runs(element, text);
        self.out.push(Prim::Text(TextPrim {
            rect,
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

    /// The runs of `text`, a line of the text of `element`, from the element's rich text; empty when it has none.
    fn rich_runs(&mut self, element: &Element, text: &str) -> Vec<Run> {
        let spans = element
            .rich
            .as_ref()
            .map_or(&[][..], |r| r.spans_for(&element.text));
        if spans.is_empty() {
            return Vec::new();
        }
        let from = match self.rich_at {
            Some((id, at)) if id == element.id => at,
            _ => 0,
        };
        let found = element
            .text
            .get(from..)
            .and_then(|rest| rest.find(text))
            .map(|i| from + i)
            .or_else(|| element.text.find(text));
        let Some(start) = found else {
            return Vec::new();
        };
        let end = start + text.len();
        self.rich_at = Some((element.id, end));
        let plain = self.plain(element);
        let mut runs = Vec::new();
        let mut at = start;
        for span in spans.iter().filter(|s| s.end > start && s.start < end) {
            let (from, to) = (span.start.max(start), span.end.min(end));
            if from > at {
                runs.push(Run {
                    len: from - at,
                    ..Run::default()
                });
            }
            runs.push(Run {
                len: to - from,
                bold: span.bold,
                italic: span.italic,
                mono: None,
                underline: span.underline.unwrap_or(false),
                strike: span.strike.unwrap_or(false),
                color: span.color.filter(|_| plain).map(|c| self.adapt(rgba(c))),
                highlight: span.highlight.filter(|_| plain).map(|c| self.wash(rgba(c))),
            });
            at = to;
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
        rect: Rect,
        text: impl Into<String>,
        size: f32,
        color: Rgba,
        align: Align,
        mono: bool,
        bold: bool,
    ) {
        self.out.push(Prim::Text(TextPrim {
            rect,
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

    /// The outline of a node: 1px on screen, 1.5px in exports; the accent of a selection keeps 1.5px.
    fn outline(&self, color: Rgba) -> Option<Stroke> {
        let width = match self.paint.screen_style {
            true if color == self.paint.tokens.accent => STROKE,
            true => 1.0,
            false => STROKE,
        };
        Some(Stroke {
            color,
            width,
            dash: None,
        })
    }

    /// The corner radius of a node box: `radius` in exports, 8 on screen.
    fn node_radius(&self, radius: f32) -> f32 {
        if self.paint.screen_style {
            8.0
        } else {
            radius
        }
    }

    fn stroke(&self, color: Rgba) -> Option<Stroke> {
        Some(Stroke {
            color,
            width: STROKE,
            dash: None,
        })
    }

    /// Writes the text of `element` wrapped to the width of `rect` at `size` (unless it turns wrapping off), one line
    /// every `line_h`, the block centered in `rect`.
    fn centered_lines(
        &mut self,
        element: &Element,
        rect: Rect,
        color: Rgba,
        size: f32,
        line_h: f32,
    ) {
        let lines: Vec<String> = element
            .text
            .lines()
            .flat_map(|l| label_lines(element, l.trim(), rect.w, size))
            .collect();
        let mut y = rect.center().y - lines.len() as f32 * line_h / 2.0;
        for line in lines {
            self.label(
                element,
                Rect::new(rect.x, y, rect.w, line_h),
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
            let stroke = self.outline(ink).filter(|_| stroked).map(|st| Stroke {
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

/// Builds the primitives of `diagram`, in paint order: layer by layer, skipping hidden layers.
///
/// Routes of links are computed once and shared for the whole call through `cardinal_core::route::with_routes`.
pub fn build(diagram: &Diagram, paint: &Paint) -> Vec<Prim> {
    build_parts(diagram, paint, None).0
}

/// The range of [`build`]'s primitives one element drew.
pub type Part = (ElementId, std::ops::Range<usize>);

/// [`build`] limited to the elements in `only` when given, with the range of primitives each element drew.
pub fn build_parts(
    diagram: &Diagram,
    paint: &Paint,
    only: Option<&HashSet<ElementId>>,
) -> (Vec<Prim>, Vec<Part>) {
    let (mut prims, parts) =
        cardinal_core::route::with_routes(diagram, || build_inner(diagram, paint, only));
    if paint.stroke_scale != 1.0 || !paint.vision.is_standard() {
        retouch(&mut prims, paint.stroke_scale, paint.vision);
    }
    (prims, parts)
}

/// Widens every stroke by `scale` and remaps every color for `vision`.
fn retouch(prims: &mut [Prim], scale: f32, vision: cardinal_core::palette::ColorVision) {
    let recolor = |color: &mut Rgba| {
        let mapped = cardinal_core::palette::remap(
            Color(
                (color.r * 255.0).round() as u8,
                (color.g * 255.0).round() as u8,
                (color.b * 255.0).round() as u8,
                255,
            ),
            vision,
        );
        *color = Rgba {
            a: color.a,
            ..rgba(mapped)
        };
    };
    let restyle = |fill: &mut Option<Rgba>, stroke: &mut Option<Stroke>| {
        if let Some(fill) = fill {
            recolor(fill);
        }
        if let Some(stroke) = stroke {
            stroke.width *= scale;
            recolor(&mut stroke.color);
        }
    };
    for prim in prims {
        match prim {
            Prim::Rect { fill, stroke, .. }
            | Prim::Ellipse { fill, stroke, .. }
            | Prim::Path { fill, stroke, .. } => restyle(fill, stroke),
            Prim::Text(text) => {
                recolor(&mut text.color);
                for run in &mut text.runs {
                    for color in [&mut run.color, &mut run.highlight].into_iter().flatten() {
                        recolor(color);
                    }
                }
            }
            Prim::Image { .. } | Prim::Picture { .. } | Prim::Clip(_) => {}
        }
    }
}

fn build_inner(
    diagram: &Diagram,
    paint: &Paint,
    only: Option<&HashSet<ElementId>>,
) -> (Vec<Prim>, Vec<Part>) {
    let mut parts = Vec::new();
    let mut cx = Ctx {
        paint,
        diagram,
        out: Vec::with_capacity(diagram.elements.len() * 3),
        rich_at: None,
        drawn_lines: Vec::new(),
    };
    let sketchy = diagram.sketched();
    let excalidraw = diagram.kind.spec().whiteboard;
    let rough = cardinal_core::extra::sketch_level(&diagram.extra).unwrap_or(1) as f32;
    let preset = extra::style_preset(&diagram.extra);
    let theme = extra::mermaid::theme_colors(&diagram.extra);
    // Each element is roughened right after it is drawn, so freehand strokes can be left as the hand drew them.
    let mut drawn = |cx: &mut Vec<Prim>, element: &Element, from: usize| {
        pen(&mut cx[from..], element, excalidraw);
        let own = element.style.fill.is_some() || element.style.border.is_some();
        if let Some(theme) = theme.filter(|_| !own) {
            appearance::mermaid_theme(&mut cx[from..], &theme, element.kind.is_line());
        }
        if !element.kind.is_line() {
            appearance::apply(cx, from, preset, own, paint.tokens);
        }
        let frame = cardinal_core::shapes::is_frame(element);
        if sketchy && !frame && !extra::freehand(&element.extra) {
            sketch::roughen(cx, from, sketch::Look::of(element, rough));
        }
        let angle = layout::turn(element);
        if angle != 0.0 {
            turn::turn(
                &mut cx[from..],
                layout::drawn_bounds(element).center(),
                angle,
            );
        }
        if let Some(container) = frame_of(diagram, element) {
            cx.insert(from, Prim::Clip(Some(layout::drawn_bounds(container))));
            cx.push(Prim::Clip(None));
        }
        parts.push((element.id, from..cx.len()));
    };
    for layer in 0..diagram.layers.len().max(1) {
        let on: Vec<&Element> = diagram
            .elements
            .iter()
            .filter(|e| diagram.layer_index(e) == layer && diagram.shown(e))
            .filter(|e| only.is_none_or(|only| only.contains(&e.id)))
            .collect();
        for item in on.iter().filter(|e| is_background(e)) {
            let from = cx.out.len();
            element(&mut cx, item);
            drawn(&mut cx.out, item, from);
        }
        for item in on.iter().filter(|e| e.line().is_some()) {
            let from = cx.out.len();
            line(&mut cx, diagram, item);
            drawn(&mut cx.out, item, from);
        }
        for item in on
            .iter()
            .filter(|e| !e.kind.is_connector() && !is_background(e))
        {
            let from = cx.out.len();
            element(&mut cx, item);
            drawn(&mut cx.out, item, from);
        }
        for item in on
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Cardinality(_)))
        {
            let from = cx.out.len();
            card(&mut cx, diagram, item);
            drawn(&mut cx.out, item, from);
        }
    }
    (cx.out, parts)
}

/// The Excalidraw frame holding `element`, whose bounds clip it.
fn frame_of<'a>(diagram: &'a Diagram, element: &Element) -> Option<&'a Element> {
    element
        .owner
        .and_then(|o| diagram.get(o))
        .filter(|f| cardinal_core::shapes::is_frame(f))
}

/// Applies the outline width, dash and corner extras of `element` to its primitives from `from`.
///
/// On an Excalidraw board outlines default to 1 unit, Excalidraw's own 2 pixel pen. Lines take their dash from
/// [`line_dash`] instead, so their arrowheads stay solid.
fn pen(out: &mut [Prim], element: &Element, excalidraw: bool) {
    if element.kind.is_line() {
        return;
    }
    let width = extra::stroke_width(&element.extra).or(excalidraw.then_some(1.0));
    let dash = match StrokeStyle::of(&element.extra) {
        StrokeStyle::Dashed => Some(DASH),
        StrokeStyle::Dotted => Some(DOT),
        StrokeStyle::Solid => None,
    };
    let round = extra::rounded(&element.extra);
    for prim in out {
        let stroke = match prim {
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
        if let Some(stroke) = stroke {
            stroke.width = width.unwrap_or(stroke.width);
            stroke.dash = dash.or(stroke.dash);
        }
    }
}

/// The dash of line `element`: dotted when its [`cardinal_core::extra::STROKE_STYLE`] says so, else dashed when `dashed`.
pub(super) fn line_dash(element: &Element, dashed: bool) -> Option<[f32; 2]> {
    match StrokeStyle::of(&element.extra) {
        StrokeStyle::Dotted => Some(DOT),
        _ => dashed.then_some(DASH),
    }
}

/// Whether `element` is painted before the links: wide top-level text boxes and legends, and container shapes
/// such as swimlanes, UML frames and elements marked as containers, whose fill would otherwise hide the links inside them.
fn is_background(element: &Element) -> bool {
    let wide_text = matches!(element.kind, ElementKind::Text | ElementKind::Legend { .. })
        && element.parent.is_none()
        && element.bounds.w > 200.0;
    wide_text || cardinal_core::shapes::holds_others(element)
}

/// Key badge of a table field: `PK FK`, `PK`, `FK`, `UQ` or empty.
pub fn key_tag(field: &cardinal_core::Field) -> &'static str {
    if field.primary_key && field.foreign_key {
        return "PK FK";
    }
    if field.primary_key {
        return "PK";
    }
    if field.foreign_key {
        return "FK";
    }
    if field.unique {
        "UQ"
    } else {
        ""
    }
}

/// Bounding box of everything drawn, or a 400x300 box for an empty diagram so that exports are never empty.
///
/// Besides the elements this covers what is drawn outside them, such as line labels and self-loops; text
/// width is estimated at [`CHAR_EM`] per character.
pub fn bounds(diagram: &Diagram) -> Rect {
    bounds_of(diagram, &build(diagram, &Paint::plain(&Tokens::light())))
}

/// Like [`bounds`], measuring `prims`, the primitives [`build`] made for `diagram` in any colors.
pub fn bounds_of(diagram: &Diagram, prims: &[Prim]) -> Rect {
    let Some(elements) = cardinal_core::route::with_routes(diagram, || {
        diagram
            .elements
            .iter()
            .filter_map(|e| {
                let rect = layout::element_rect(diagram, e);
                frame_of(diagram, e)
                    .map_or(Some(rect), |f| rect.intersection(&layout::drawn_bounds(f)))
            })
            .reduce(|a, b| a.union(&b))
    }) else {
        return Rect::new(0.0, 0.0, 400.0, 300.0);
    };
    let mut clips: Vec<Rect> = Vec::new();
    let mut out = elements;
    for prim in prims {
        match prim {
            Prim::Clip(Some(clip)) => clips.push(
                clips
                    .last()
                    .and_then(|c| c.intersection(clip))
                    .unwrap_or(*clip),
            ),
            Prim::Clip(None) => {
                clips.pop();
            }
            _ => {
                let seen = drawn_extent(prim).and_then(|r| match clips.last() {
                    Some(clip) => r.intersection(clip),
                    None => Some(r),
                });
                if let Some(rect) = seen {
                    out = out.union(&rect);
                }
            }
        }
    }
    out
}

/// Area a primitive covers, or `None` for an empty path.
fn drawn_extent(prim: &Prim) -> Option<Rect> {
    match prim {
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

/// The lines of `text`, a label of `element`: wrapped like [`wrap`], or split only at its own line breaks when the
/// element turns wrapping off.
pub(crate) fn label_lines(element: &Element, text: &str, width: f32, size: f32) -> Vec<String> {
    if element.style.wrap == Some(false) {
        return text.lines().map(str::to_string).collect();
    }
    wrap(text, width, size)
}

#[cfg(test)]
mod wrap_tests {
    use cardinal_core::{Diagram, DiagramKind, ElementKind, Rect};

    #[test]
    fn breaks_between_words_and_keeps_newlines() {
        let lines = super::wrap("one two three\nfour", super::CHAR_EM * 10.0 * 9.0, 10.0);
        assert_eq!(lines, vec!["one two", "three", "four"]);
    }

    fn label_texts(wrap: Option<bool>) -> Vec<String> {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
        let id = diagram.add(
            ElementKind::Shape {
                shape: "flow_process".into(),
            },
            Rect::new(0.0, 0.0, 80.0, 40.0),
            "a label far longer than the shape is wide",
        );
        diagram.get_mut(id).unwrap().style.wrap = wrap;
        let tokens = crate::theme::Tokens::light();
        super::build(&diagram, &super::Paint::plain(&tokens))
            .into_iter()
            .filter_map(|prim| match prim {
                super::Prim::Text(text) => Some(text.text),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_long_label_wraps_to_the_shape_by_default() {
        assert!(label_texts(None).len() > 1);
    }

    #[test]
    fn a_label_with_wrapping_off_stays_on_one_line() {
        assert_eq!(
            label_texts(Some(false)),
            vec!["a label far longer than the shape is wide"]
        );
    }
}

#[cfg(test)]
mod clip_tests {
    use super::*;

    #[test]
    fn a_clip_ends_at_its_own_closing_marker() {
        let clip = Some(Rect::new(0.0, 0.0, 1.0, 1.0));
        let inner = [
            Prim::Clip(clip),
            Prim::Clip(None),
            Prim::Clip(None),
            Prim::Clip(None),
        ];
        assert_eq!(clip_end(&inner), 2);
        assert_eq!(clip_end(&inner[..1]), 1);
    }

    #[test]
    fn a_frame_clips_what_it_holds_in_the_export_bounds() {
        let mut diagram = Diagram::new(cardinal_core::DiagramKind::Excalidraw, "t");
        let shape = |s: &str| ElementKind::Shape { shape: s.into() };
        let element_id = diagram.add(
            shape("sketch_frame"),
            Rect::new(0.0, 0.0, 100.0, 100.0),
            "F",
        );
        let big = diagram.add(
            shape("sketch_rectangle"),
            Rect::new(50.0, 50.0, 400.0, 400.0),
            "",
        );
        diagram.get_mut(big).unwrap().owner = Some(element_id);
        let extent = bounds(&diagram);
        assert!(
            extent.right() < 150.0 && extent.bottom() < 150.0,
            "{extent:?}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::palette::ColorVision;
    use cardinal_core::DiagramKind;

    fn two_entities() -> Diagram {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "test");
        diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 120.0, 50.0), "A");
        diagram.add(ElementKind::Entity, Rect::new(300.0, 0.0, 120.0, 50.0), "B");
        diagram
    }

    fn widths(prims: &[Prim]) -> Vec<f32> {
        prims
            .iter()
            .filter_map(|prim| match prim {
                Prim::Rect { stroke, .. }
                | Prim::Ellipse { stroke, .. }
                | Prim::Path { stroke, .. } => stroke.as_ref().map(|s| s.width),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn thick_lines_do_not_reach_export() {
        let tokens = Tokens::light();
        let diagram = two_entities();
        let plain = build(&diagram, &Paint::plain(&tokens));
        let thick = build(
            &diagram,
            &Paint::plain(&tokens).for_screen(2.0, ColorVision::Standard),
        );
        let (plain_widths, thick_widths) = (widths(&plain), widths(&thick));
        assert!(!plain_widths.is_empty());
        for (normal, wide) in plain_widths.iter().zip(&thick_widths) {
            assert_eq!(*normal, STROKE);
            assert_eq!(*wide, 2.0);
        }
        let svg = crate::render::export::svg_in(&diagram, &tokens, None, "", "");
        assert!(svg.contains(&format!("stroke-width=\"{STROKE}\"")));
        assert!(!svg.contains(&format!("stroke-width=\"{}\"", STROKE * 2.0)));
    }

    fn rects(prims: &[Prim]) -> Vec<(f32, Option<Stroke>)> {
        prims
            .iter()
            .filter_map(|prim| match prim {
                Prim::Rect { stroke, radius, .. } => Some((*radius, *stroke)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn screen_nodes_have_a_thin_ink_outline_and_round_corners() {
        let tokens = Tokens::light();
        let diagram = two_entities();
        let screen = rects(&build(
            &diagram,
            &Paint::plain(&tokens).for_screen(1.0, ColorVision::Standard),
        ));
        assert!(!screen.is_empty());
        for (radius, stroke) in screen {
            let stroke = stroke.unwrap();
            assert_eq!(radius, 8.0);
            assert_eq!(stroke.width, 1.0);
            assert_eq!(stroke.color, tokens.ink);
        }
    }

    #[test]
    fn screen_node_outline_follows_the_stroke_scale() {
        let tokens = Tokens::light();
        let screen = rects(&build(
            &two_entities(),
            &Paint::plain(&tokens).for_screen(2.0, ColorVision::Standard),
        ));
        assert!(screen.iter().all(|(_, s)| s.as_ref().unwrap().width == 2.0));
    }

    #[test]
    fn export_nodes_keep_the_ink_outline_and_square_corners() {
        let tokens = Tokens::light();
        let plain = rects(&build(&two_entities(), &Paint::plain(&tokens)));
        assert!(!plain.is_empty());
        for (radius, stroke) in plain {
            let stroke = stroke.unwrap();
            assert_eq!(radius, 0.0);
            assert_eq!(stroke.width, STROKE);
            assert_eq!(stroke.color, tokens.ink);
        }
    }
    #[test]
    fn colour_vision_remaps_the_screen_but_not_the_export() {
        let tokens = Tokens::light();
        let mut diagram = two_entities();
        let green = Color(30, 160, 60, 255);
        for element in &mut diagram.elements {
            element.style.fill = Some(green);
        }
        let fills = |prims: &[Prim]| -> Vec<Rgba> {
            prims
                .iter()
                .filter_map(|prim| match prim {
                    Prim::Rect { fill, .. } => *fill,
                    _ => None,
                })
                .collect()
        };
        let plain = fills(&build(&diagram, &Paint::plain(&tokens)));
        let remapped = fills(&build(
            &diagram,
            &Paint::plain(&tokens).for_screen(1.0, ColorVision::Deuteranopia),
        ));
        assert!(plain.contains(&rgba(green)));
        assert!(!remapped.contains(&rgba(green)));
        let svg = crate::render::export::svg_in(&diagram, &tokens, None, "", "");
        assert!(svg.contains(&crate::render::export::col(rgba(green))));
    }
}
