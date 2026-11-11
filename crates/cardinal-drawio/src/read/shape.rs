use cardinal_core::{Font, Rect, Style};

use crate::style::{paint_color, parse_paint, Paint, StyleMap};

/// Style key Cardinal adds to the shapes it writes, naming the catalogue id so it reads back exactly.
pub(crate) const CARDINAL_SHAPE: &str = "cardinalShape";

/// draw.io shape names with a faithful catalogue counterpart.
const EXACT: &[(&str, &str)] = &[
    ("text", "free_text"),
    ("ellipse", "free_circle"),
    ("doubleEllipse", "free_circle"),
    ("rhombus", "free_diamond"),
    ("triangle", "free_triangle"),
    ("document", "free_document"),
    ("note", "free_note"),
    ("note2", "free_note"),
    ("swimlane", "free_container"),
    ("table", "free_rectangle"),
    ("umlFrame", "uml_fragment"),
    ("folder", "uml_package"),
    ("umlActor", "uml_actor"),
    ("umlLifeline", "uml_lifeline"),
    ("waypoint", "free_junction"),
    ("endState", "activity_final"),
    ("startState", "activity_initial"),
    ("partialRectangle", "free_rectangle"),
    ("tableRow", "free_rectangle"),
    ("process", "free_rectangle"),
    ("mxgraph.flowchart.process", "free_rectangle"),
    ("cylinder", "free_cylinder"),
    ("cylinder2", "free_cylinder"),
    ("cylinder3", "free_cylinder"),
    ("mxgraph.flowchart.database", "free_cylinder"),
    ("cloud", "free_cloud"),
    ("hexagon", "free_hexagon"),
    ("component", "free_component"),
    ("cube", "free_cube"),
    ("line", "free_line"),
    ("mxgraph.flowchart.terminator", "flow_terminator"),
    ("mxgraph.flowchart.decision", "free_diamond"),
    ("mxgraph.flowchart.document", "free_document"),
    ("mxgraph.flowchart.multi-document", "free_documents"),
    ("mxgraph.flowchart.on-page_reference", "flow_connector"),
    ("mxgraph.flowchart.start_1", "free_circle"),
    ("mxgraph.flowchart.start_2", "free_circle"),
    ("mxgraph.flowchart.annotation_1", "free_note"),
];

/// draw.io shape names drawn with a similar catalogue shape; the style string keeps the real look.
const APPROXIMATE: &[(&str, &str)] = &[
    ("datastore", "free_cylinder"),
    ("umlBoundary", "free_circle"),
    ("umlEntity", "free_circle"),
    ("umlControl", "free_circle"),
];

/// Names that are rendering hints rather than shapes, skipped when looking for the shape name.
const NOT_SHAPES: &[&str] = &["html", "whiteSpace", "edgeLabel", "group"];

/// The draw.io shape name of a style: `shape=...`, else the first bare token, else empty (a rectangle).
pub(crate) fn shape_name(s: &StyleMap) -> String {
    if let Some(shape) = s.get("shape") {
        return shape.to_string();
    }
    s.tokens()
        .find(|t| !NOT_SHAPES.contains(t))
        .unwrap_or_default()
        .to_string()
}

/// The image of a style's `image` value when it is embedded: draw.io writes `data:image/png,` followed by base64,
/// dropping the `;base64` a style cannot hold. Web addresses give `None`.
pub(crate) fn picture(v: &str) -> Option<cardinal_core::Picture> {
    let rest = v.strip_prefix("data:image/")?;
    let (head, body) = rest.split_once(',')?;
    let plain = head.contains(";base64") || body.starts_with('%') || body.starts_with('<');
    if plain {
        return cardinal_core::Picture::from_url(v);
    }
    cardinal_core::Picture::from_url(&format!("data:image/{head};base64,{body}"))
}

/// Catalogue shape for a vertex style, with a note when it is only an approximation.
pub(crate) fn shape_for(s: &StyleMap) -> (&'static str, Option<String>) {
    if let Some(id) = s
        .get(CARDINAL_SHAPE)
        .and_then(cardinal_core::shapes::def)
        .map(|d| d.id)
    {
        return (id, None);
    }
    let name = shape_name(s);
    if s.has("image") || name == "image" || s.get("image").is_some() {
        return ("free_rectangle", Some("image".into()));
    }
    if let Some((_, id)) = EXACT.iter().find(|(n, _)| *n == name) {
        return (id, None);
    }
    if let Some((_, id)) = APPROXIMATE.iter().find(|(n, _)| *n == name) {
        return (id, Some(name));
    }
    if matches!(name.as_str(), "" | "rect" | "rectangle" | "label") {
        return (rect_like(s), None);
    }
    ("free_rectangle", Some(name))
}

fn rect_like(s: &StyleMap) -> &'static str {
    let none = |k: &str| s.get(k).and_then(parse_paint) == Some(Paint::None);
    if s.flag("container") {
        return "free_container";
    }
    if none("fillColor") && none("strokeColor") {
        return "free_text";
    }
    if !s.flag("rounded") {
        return "free_rectangle";
    }
    if s.num("arcSize").is_some_and(|a| a >= 50.0) && !s.flag("absoluteArcSize") {
        return "flow_terminator";
    }
    "free_rounded_rectangle"
}

/// The draw.io default font family.
pub(crate) const DEFAULT_FAMILY: &str = "Helvetica";
/// The draw.io default font size.
pub(crate) const DEFAULT_SIZE: f32 = 12.0;

/// Cardinal style for a cell style, for vertices and edges alike. `bounds` sizes the corner radius.
pub(crate) fn element_style(s: &StyleMap, bounds: Rect, rounded_glyph: bool) -> Style {
    let color = |k: &str| s.get(k).and_then(parse_paint).map(paint_color);
    let font_style = s.num("fontStyle").unwrap_or(0.0) as i32;
    let alpha = s
        .num("opacity")
        .or_else(|| s.num("fillOpacity"))
        .map(|o| (o / 100.0).clamp(0.0, 1.0));
    Style {
        font: Some(Font {
            family: s.get("fontFamily").unwrap_or(DEFAULT_FAMILY).to_string(),
            size: s.num("fontSize").unwrap_or(DEFAULT_SIZE),
            bold: font_style & 1 != 0,
            italic: font_style & 2 != 0,
        }),
        text_color: color("fontColor"),
        fill: color("fillColor"),
        border: color("strokeColor"),
        gradient: None,
        alpha,
        corner_radius: corner_radius(s, bounds).filter(|_| rounded_glyph),
        sides: None,
        align: match s.get("align") {
            Some("left") => Some(cardinal_core::TextAlign::Left),
            Some("right") => Some(cardinal_core::TextAlign::Right),
            _ => None,
        },
    }
}

/// Corner radius draw.io uses for `rounded=1`: a percentage of the short side, or absolute with `absoluteArcSize=1`.
fn corner_radius(s: &StyleMap, b: Rect) -> Option<f32> {
    if !s.flag("rounded") {
        return None;
    }
    if s.flag("absoluteArcSize") {
        return Some(s.num("arcSize").unwrap_or(20.0) / 2.0);
    }
    let factor = s.num("arcSize").unwrap_or(15.0) / 100.0;
    Some((b.w.min(b.h) * factor).round())
}
