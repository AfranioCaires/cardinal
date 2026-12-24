//! Copying the look of one element onto others.

use std::mem::discriminant;

use crate::extra::{self, StrokeStyle};
use crate::model::{Bends, Diagram, Element, ElementId, ElementKind, LinePath, Style};

/// How an element looks, without its content or place, as [`style_of`] takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementStyle {
    kind: ElementKind,
    style: Style,
    stroke_width: Option<f32>,
    stroke_style: StrokeStyle,
    roughness: Option<String>,
    fill_style: Option<String>,
    edges: Option<String>,
    text_kind: Option<String>,
    line: Option<LineLook>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LineLook {
    start_arrow: bool,
    end_arrow: bool,
    open_arrow: bool,
    path: LinePath,
    bends: Bends,
    jumps: bool,
}

/// The look of `element`.
pub fn style_of(element: &Element) -> ElementStyle {
    let line = element.line();
    let dash = match StrokeStyle::of(&element.extra) {
        StrokeStyle::Solid if line.is_some_and(|l| l.dashed) => StrokeStyle::Dashed,
        dash => dash,
    };
    let stored = |key: &str| element.extra.get(key).cloned();
    ElementStyle {
        kind: element.kind.clone(),
        style: element.style.clone(),
        stroke_width: match line {
            // A line's own default width is a shape's "no width of its own".
            Some(line) => Some(line.width).filter(|w| *w != 1.0),
            None => extra::stroke_width(&element.extra),
        },
        stroke_style: dash,
        roughness: stored(extra::ROUGHNESS),
        fill_style: stored(extra::FILL_STYLE),
        edges: stored(extra::EDGES),
        text_kind: stored(extra::TEXT_KIND),
        line: line.map(|line| LineLook {
            start_arrow: line.a.arrow,
            end_arrow: line.line_end.arrow,
            open_arrow: line.open_arrow,
            path: line.path,
            bends: line.bends,
            jumps: line.jumps,
        }),
    }
}

/// Gives `element` the look `look`. Text, outline color, width, dash and roughness go to any element; fill, corners and
/// alignment only from a shape to a shape, and arrows and routing only from a line to a line. Partial borders and
/// groups are left alone.
pub fn apply_style(element: &mut Element, look: &ElementStyle) {
    if matches!(element.kind, ElementKind::Group) {
        return;
    }
    let style = &look.style;
    element.style.font = style.font.clone();
    element.style.text_color = style.text_color;
    element.style.border = style.border;
    set(&mut element.extra, extra::ROUGHNESS, &look.roughness);
    look.stroke_style.store(&mut element.extra);
    let dashed = look.stroke_style != StrokeStyle::Solid;
    if let Some(line) = element.line_mut() {
        line.width = look.stroke_width.unwrap_or(1.0);
        line.dashed = dashed;
        if let Some(from) = look.line {
            line.a.arrow = from.start_arrow;
            line.line_end.arrow = from.end_arrow;
            line.open_arrow = from.open_arrow;
            line.path = from.path;
            line.bends = from.bends;
            line.jumps = from.jumps;
        }
        return;
    }
    let width = look.stroke_width.map(|w| w.to_string());
    set(&mut element.extra, extra::STROKE_WIDTH, &width);
    if look.line.is_some() {
        return;
    }
    element.style = Style {
        sides: element.style.sides,
        ..style.clone()
    };
    set(&mut element.extra, extra::FILL_STYLE, &look.fill_style);
    set(&mut element.extra, extra::EDGES, &look.edges);
    if matches!(element.kind, ElementKind::Text) && matches!(look.kind, ElementKind::Text) {
        set(&mut element.extra, extra::TEXT_KIND, &look.text_kind);
    }
}

fn set(extra: &mut std::collections::BTreeMap<String, String>, key: &str, value: &Option<String>) {
    match value {
        Some(value) => extra.insert(key.into(), value.clone()),
        None => extra.remove(key),
    };
}

/// The unlocked elements of the same kind as the one `look` was taken from; shapes must also be the same shape.
pub fn same_kind(diagram: &Diagram, look: &ElementStyle) -> Vec<ElementId> {
    diagram
        .elements
        .iter()
        .filter(|element| !element.locked)
        .filter(|element| match (&element.kind, &look.kind) {
            (ElementKind::Shape { shape }, ElementKind::Shape { shape: source }) => shape == source,
            (kind, source) => discriminant(kind) == discriminant(source),
        })
        .map(|element| element.id)
        .collect()
}
