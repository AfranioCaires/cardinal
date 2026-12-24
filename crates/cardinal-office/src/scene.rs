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
    /// The diagram element the shape draws.
    pub source: ElementId,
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
    /// The diagram element the connector draws.
    pub source: ElementId,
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

impl Scene {
    /// [`Scene::of`] cut to `area`, a rectangle in diagram coordinates that becomes the page. Shapes that do not
    /// overlap it are left out, with the connectors glued to them.
    pub fn of_area(diagram: &Diagram, area: Rect) -> Scene {
        let extent = layout::extent(diagram).unwrap_or_default();
        let window = area.translate(MARGIN - extent.x, MARGIN - extent.y);
        let full = Scene::of(diagram);
        let nodes: Vec<Node> = full
            .nodes
            .into_iter()
            .filter(|node| node.bounds.intersects(&window))
            .collect();
        let kept = |end: Option<u32>| end.is_none_or(|id| nodes.iter().any(|n| n.id == id));
        let connectors: Vec<Connector> = full
            .connectors
            .into_iter()
            .filter(|c| kept(c.from) && kept(c.to))
            .filter(|c| Rect::around(&c.points).is_some_and(|r| r.intersects(&window)))
            .collect();
        Scene {
            width: window.w,
            height: window.h,
            nodes,
            connectors,
        }
        .transformed(-window.x, -window.y, 1.0)
    }

    /// The scene scaled to fit centred in `slot`, its shapes, text and lines scaled alike.
    pub fn fitted(&self, slot: Rect) -> Scene {
        let page = Rect::new(0.0, 0.0, self.width, self.height);
        let target = cardinal_core::presentation::place::fit(page, slot);
        let scale = if self.width > 0.0 {
            target.w / self.width
        } else {
            1.0
        };
        let mut scene = self.transformed(target.x, target.y, scale);
        scene.width = slot.right();
        scene.height = slot.bottom();
        scene
    }

    /// Every id raised by `offset`, so the scene can share a slide with other shapes numbered below it.
    pub fn renumbered(&self, offset: u32) -> Scene {
        let mut scene = self.clone();
        for node in &mut scene.nodes {
            node.id += offset;
        }
        for connector in &mut scene.connectors {
            connector.id += offset;
            connector.from = connector.from.map(|id| id + offset);
            connector.to = connector.to.map(|id| id + offset);
        }
        scene
    }

    /// The highest id in use, 0 for an empty scene.
    pub fn last_id(&self) -> u32 {
        self.nodes
            .iter()
            .map(|n| n.id)
            .chain(self.connectors.iter().map(|c| c.id))
            .max()
            .unwrap_or(0)
    }

    /// Scaled by `scale` around the origin, then moved by `dx`, `dy`.
    fn transformed(&self, dx: f32, dy: f32, scale: f32) -> Scene {
        let point = |p: Point| Point::new(p.x * scale + dx, p.y * scale + dy);
        let mut scene = self.clone();
        scene.width *= scale;
        scene.height *= scale;
        for node in &mut scene.nodes {
            let bounds = node.bounds;
            node.bounds = Rect::new(
                bounds.x * scale + dx,
                bounds.y * scale + dy,
                bounds.w * scale,
                bounds.h * scale,
            );
            node.font.size *= scale;
            if let Form::Rounded(radius) = node.form {
                node.form = Form::Rounded(radius * scale);
            }
        }
        for connector in &mut scene.connectors {
            for at in &mut connector.points {
                *at = point(*at);
            }
            connector.width *= scale;
            connector.font.size *= scale;
        }
        scene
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
        stop_at_outline(&mut connector, &scene.nodes);
        scene.connectors.push(connector);
    }
    scene
}

/// The corners of the slanted shapes inside the unit square, from the bottom left with `y` up.
pub(crate) fn corners(form: Form) -> Option<&'static [(f32, f32)]> {
    match form {
        Form::Parallelogram => Some(&[(0.0, 0.0), (0.75, 0.0), (1.0, 1.0), (0.25, 1.0)]),
        Form::Trapezoid => Some(&[(0.0, 0.0), (1.0, 0.0), (0.8, 1.0), (0.2, 1.0)]),
        Form::Hexagon => Some(&[
            (0.0, 0.5),
            (0.25, 0.0),
            (0.75, 0.0),
            (1.0, 0.5),
            (0.75, 1.0),
            (0.25, 1.0),
        ]),
        _ => None,
    }
}

/// Moves each end of the route that is glued to a slanted shape from its bounding box onto the drawn outline, by
/// following the last segment inward until it meets the outline.
fn stop_at_outline(connector: &mut Connector, nodes: &[Node]) {
    let count = connector.points.len();
    let ends = [(connector.from, 0, 1), (connector.to, count - 1, count - 2)];
    for (glued, end, inner) in ends {
        let Some(node) = glued.and_then(|id| nodes.iter().find(|n| n.id == id)) else {
            continue;
        };
        let Some(corners) = corners(node.form) else {
            continue;
        };
        let (Some(from), Some(to)) = (
            connector.points.get(inner).copied(),
            connector.points.get(end).copied(),
        ) else {
            continue;
        };
        let bounds = node.bounds;
        let reach = (bounds.w + bounds.h) / to.distance(from).max(f32::EPSILON);
        let inward = Point::new(
            to.x + (to.x - from.x) * reach,
            to.y + (to.y - from.y) * reach,
        );
        let outline: Vec<Point> = corners
            .iter()
            .map(|(x, y)| Point::new(bounds.x + x * bounds.w, bounds.y + (1.0 - y) * bounds.h))
            .collect();
        let hit = outline
            .iter()
            .zip(outline.iter().cycle().skip(1))
            .filter_map(|(a, b)| crossing(to, inward, *a, *b))
            .min_by(|a, b| to.distance(*a).total_cmp(&to.distance(*b)));
        if let Some(point) = hit {
            if let Some(slot) = connector.points.get_mut(end) {
                *slot = point;
            }
        }
    }
}

/// Where the segment `from`-`to` crosses the segment `a`-`b`, if it does.
fn crossing(from: Point, to: Point, a: Point, b: Point) -> Option<Point> {
    let (rx, ry) = (to.x - from.x, to.y - from.y);
    let (sx, sy) = (b.x - a.x, b.y - a.y);
    let denominator = rx * sy - ry * sx;
    if denominator.abs() < f32::EPSILON {
        return None;
    }
    let t = ((a.x - from.x) * sy - (a.y - from.y) * sx) / denominator;
    let u = ((a.x - from.x) * ry - (a.y - from.y) * rx) / denominator;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u))
        .then(|| Point::new(from.x + t * rx, from.y + t * ry))
}

fn node_of(diagram: &Diagram, element: &Element, id: u32) -> Option<Node> {
    let font = element.style.font.clone().unwrap_or(Font {
        bold: false,
        ..Font::default()
    });
    let mut node = Node {
        id,
        source: element.id,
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
        source: element.id,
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
