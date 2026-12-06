//! The diagram reduced to what Office files can draw: positioned basic shapes and connectors glued to them.
//!
//! Both writers read a [`Scene`], so they agree on what a diagram looks like. Lengths are Cardinal pixels, 96 to
//! the inch, with the origin at the top left of the page and `y` growing downward.

use std::collections::HashMap;

use cardinal_core::layout::{self, Outline};
use cardinal_core::shapes::Glyph;
use cardinal_core::uml::SEPARATOR;
use cardinal_core::{
    Color, Diagram, Element, ElementId, ElementKind, Font, Marker, Point, Rect, TextAlign,
};

/// Empty space kept around the drawing, in pixels.
const MARGIN: f32 = 24.0;
const DEFAULT_STROKE: Color = Color(0x33, 0x33, 0x33, 255);
const DEFAULT_ROUNDING: f32 = 10.0;

/// The outline of a shape, among those both Visio and PowerPoint draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Rect,
    /// A rectangle whose corners have this radius in pixels, at most half the shorter side.
    Rounded(f32),
    Ellipse,
    Diamond,
    Triangle,
    Parallelogram,
    Trapezoid,
    Hexagon,
    Star,
    /// Text alone, with no outline.
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    None,
    Open,
    Filled,
}

/// A shape to draw. `id` is unique among the nodes and connectors of the scene, starting at 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: u32,
    pub form: Form,
    pub bounds: Rect,
    pub text: String,
    /// `None` leaves the shape unfilled.
    pub fill: Option<Color>,
    /// `None` draws no outline.
    pub stroke: Option<Color>,
    pub text_color: Color,
    pub font: Font,
    pub align: Align,
}

/// A line between two points, glued to the nodes it starts and ends on.
#[derive(Clone, Debug, PartialEq)]
pub struct Connector {
    pub id: u32,
    pub from: Option<u32>,
    pub to: Option<u32>,
    /// The route, at least two points, the first at the start.
    pub points: Vec<Point>,
    pub dashed: bool,
    /// Stroke width in pixels.
    pub width: f32,
    pub color: Color,
    pub start_arrow: Arrow,
    pub end_arrow: Arrow,
    pub label: String,
    pub font: Font,
}

/// One page: shapes from back to front, then the connectors on top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub width: f32,
    pub height: f32,
    pub nodes: Vec<Node>,
    pub connectors: Vec<Connector>,
}

impl Scene {
    /// Lays `diagram` out on a page that fits it, shifted so the drawing starts one margin from the corner.
    ///
    /// Elements that Office has no counterpart for become the closest basic shape with the same text: see
    /// [`form_of`].
    pub fn of(diagram: &Diagram) -> Scene {
        cardinal_core::route::with_routes(diagram, || build(diagram))
    }
}

fn build(diagram: &Diagram) -> Scene {
    let extent = layout::extent(diagram).unwrap_or_default();
    let (dx, dy) = (MARGIN - extent.x, MARGIN - extent.y);
    let mut scene = Scene {
        width: extent.w + 2.0 * MARGIN,
        height: extent.h + 2.0 * MARGIN,
        ..Scene::default()
    };
    let mut ids: HashMap<ElementId, u32> = HashMap::new();
    let mut next = 1;
    let mut take = || {
        next += 1;
        next - 1
    };
    let mut elements: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| !e.kind.is_line())
        .collect();
    elements.sort_by_key(|e| !(e.container || matches!(e.kind, ElementKind::Group)));
    for element in elements {
        let Some(mut node) = node_of(diagram, element, take()) else {
            continue;
        };
        node.bounds = node.bounds.translate(dx, dy);
        ids.insert(element.id, node.id);
        scene.nodes.push(node);
    }
    for element in diagram.elements.iter().filter(|e| e.kind.is_line()) {
        let Some(mut connector) = connector_of(diagram, element, &ids, take()) else {
            continue;
        };
        for point in &mut connector.points {
            *point = point.offset(dx, dy);
        }
        scene.connectors.push(connector);
    }
    scene
}

fn node_of(diagram: &Diagram, element: &Element, id: u32) -> Option<Node> {
    let font = element.style.font.clone().unwrap_or(Font {
        bold: false,
        ..Font::default()
    });
    let mut node = Node {
        id,
        form: form_of(element),
        bounds: layout::drawn_bounds(element),
        text: text_of(element),
        fill: Some(element.style.fill.unwrap_or(Color::WHITE)),
        stroke: Some(element.style.border.unwrap_or(DEFAULT_STROKE)),
        text_color: element.style.text_color.unwrap_or(Color::BLACK),
        font,
        align: align_of(element),
    };
    match &element.kind {
        ElementKind::Group => {
            node.fill = None;
            node.stroke = None;
        }
        ElementKind::Cardinality(label) => {
            node.bounds = layout::card_rect(diagram, element);
            node.text = layout::card_text(label);
        }
        _ => {}
    }
    if node.form == Form::Text {
        node.fill = element.style.fill;
        node.stroke = element.style.border;
    }
    (node.form != Form::Text || !node.text.trim().is_empty() || node.fill.is_some()).then_some(node)
}

/// The basic shape closest to `element`. Kinds drawn with a special glyph (entity-relationship, UML, BPMN, DFD,
/// network devices...) keep their silhouette when it is a rectangle, ellipse, diamond or triangle, and are otherwise
/// a rectangle; what is drawn inside the glyph is lost, the text stays.
fn form_of(element: &Element) -> Form {
    let rounding = element.style.corner_radius.unwrap_or(DEFAULT_ROUNDING);
    let ElementKind::Shape { shape } = &element.kind else {
        return match element.kind {
            ElementKind::Text | ElementKind::Cardinality(_) | ElementKind::Legend { .. } => {
                Form::Text
            }
            _ => silhouette(element),
        };
    };
    match cardinal_core::shapes::glyph(shape) {
        Glyph::Bare => Form::Text,
        Glyph::Rounded | Glyph::Tile(_) | Glyph::Feature => Form::Rounded(rounding),
        Glyph::Stadium => Form::Rounded(f32::MAX),
        Glyph::Hexagon => Form::Hexagon,
        Glyph::Parallelogram => Form::Parallelogram,
        Glyph::Trapezoid => Form::Trapezoid,
        Glyph::Star => Form::Star,
        _ => silhouette(element),
    }
}

fn silhouette(element: &Element) -> Form {
    match layout::outline(element) {
        Outline::Ellipse(_) => Form::Ellipse,
        Outline::Diamond(_) => Form::Diamond,
        Outline::Triangle(_) => Form::Triangle,
        Outline::Rect(_) => Form::Rect,
    }
}

/// The text of an element: tables and legends list their rows, and UML class compartments lose their `--` rules.
fn text_of(element: &Element) -> String {
    let text = cardinal_core::codec::flat_text(element, None);
    text.lines()
        .map(|line| if line.trim() == SEPARATOR { "" } else { line })
        .collect::<Vec<_>>()
        .join("\n")
}

fn align_of(element: &Element) -> Align {
    let by_kind = match &element.kind {
        ElementKind::Table(_) | ElementKind::Legend { .. } => Align::Left,
        ElementKind::Shape { shape } if cardinal_core::shapes::glyph(shape) == Glyph::Class => {
            Align::Left
        }
        _ => Align::Center,
    };
    match element.style.align {
        Some(TextAlign::Left) => Align::Left,
        Some(TextAlign::Center) => Align::Center,
        Some(TextAlign::Right) => Align::Right,
        None => by_kind,
    }
}

fn connector_of(
    diagram: &Diagram,
    element: &Element,
    ids: &HashMap<ElementId, u32>,
    id: u32,
) -> Option<Connector> {
    let line = element.line()?;
    let points = layout::route(diagram, element);
    if points.len() < 2 {
        return None;
    }
    let glued = |end: &cardinal_core::LineEnd| end.element.and_then(|e| ids.get(&e)).copied();
    let arrow = |end: &cardinal_core::LineEnd| match end.marker {
        Marker::Triangle | Marker::Diamond | Marker::FilledDiamond => Arrow::Filled,
        Marker::None if !end.arrow => Arrow::None,
        Marker::None if line.open_arrow => Arrow::Open,
        Marker::None => Arrow::Filled,
        _ => Arrow::None,
    };
    Some(Connector {
        id,
        from: glued(&line.a),
        to: glued(&line.line_end),
        points,
        dashed: line.dashed,
        width: line.width,
        color: element.style.border.unwrap_or(DEFAULT_STROKE),
        start_arrow: arrow(&line.a),
        end_arrow: arrow(&line.line_end),
        label: element.text.clone(),
        font: element.style.font.clone().unwrap_or(Font {
            bold: false,
            ..Font::default()
        }),
    })
}
