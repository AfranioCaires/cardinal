//! Builds the primitive list for a diagram.
//!
//! [`build`] emits primitives in paint order: wide text boxes and legends first, so they work as backgrounds;
//! then links; then every other element; then cardinality labels, which must stay on top of the lines they
//! annotate. The per-kind drawing is in the sub-modules: `element` dispatches on the element kind and uses
//! `table`, `note` and `shape` for the complex ones, while `link` draws lines, arrowheads, cardinality text
//! and crow's-foot symbols. Colors come from [`Tokens`] so the same code serves the dark canvas and the always-light exports.

use std::collections::HashSet;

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
    pub dashed: bool,
}

/// Horizontal alignment of text inside its rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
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

/// Default line width of element outlines, in diagram units.
pub const STROKE: f32 = 1.5;

mod element;
mod link;
mod note;
mod shape;
mod table;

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
    out: Vec<Prim>,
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

    fn text_color(&self, e: &Element, base: Rgba) -> Rgba {
        if self.p.highlight.contains(&e.id) || (self.p.dim_others && !self.p.highlight.is_empty()) {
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
                Some(f.family.clone()).filter(|f| {
                    !f.eq_ignore_ascii_case("Arial") && !f.eq_ignore_ascii_case("Dialog")
                }),
            ),
            None => (size, bold, false, None),
        };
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
        }));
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
        }));
    }

    fn stroke(&self, color: Rgba) -> Option<Stroke> {
        Some(Stroke {
            color,
            width: STROKE,
            dashed: false,
        })
    }
}

/// Builds the primitives of `d`, in paint order.
///
/// Routes of links are computed once and shared for the whole call through `cardinal_core::route::with_routes`.
pub fn build(d: &Diagram, p: &Paint) -> Vec<Prim> {
    cardinal_core::route::with_routes(d, || build_inner(d, p))
}

fn build_inner(d: &Diagram, p: &Paint) -> Vec<Prim> {
    let mut cx = Ctx {
        p,
        out: Vec::with_capacity(d.elements.len() * 3),
    };
    for e in d.elements.iter().filter(|e| {
        matches!(e.kind, ElementKind::Text | ElementKind::Legend { .. })
            && e.parent.is_none()
            && e.bounds.w > 200.0
    }) {
        element(&mut cx, e);
    }
    for e in d.elements.iter().filter(|e| e.line().is_some()) {
        line(&mut cx, d, e);
    }
    for e in d
        .elements
        .iter()
        .filter(|e| !e.kind.is_line() && !matches!(e.kind, ElementKind::Cardinality(_)))
    {
        if matches!(e.kind, ElementKind::Text | ElementKind::Legend { .. })
            && e.parent.is_none()
            && e.bounds.w > 200.0
        {
            continue;
        }
        element(&mut cx, e);
    }
    for e in d
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Cardinality(_)))
    {
        card(&mut cx, d, e);
    }
    cx.out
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
pub fn bounds(d: &Diagram) -> Rect {
    layout::extent(d).unwrap_or(Rect::new(0.0, 0.0, 400.0, 300.0))
}

#[derive(Clone, Copy)]
enum Look {
    Highlighted,
    Faded,
    Normal,
}

/// Font size that makes `text` fit `width`, estimating each character as 0.56 em, clamped between 7 and `size`.
fn fitting_size(text: &str, width: f32, size: f32) -> f32 {
    const CHAR_EM: f32 = 0.56;
    let chars = text.chars().count().max(1) as f32;
    (width / (chars * CHAR_EM)).clamp(7.0, size)
}
