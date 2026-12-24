use std::collections::HashMap;
use std::sync::OnceLock;

use cardinal_core::shapes::{self, Bpmn, Device, Dfd, Glyph, Sticky, Widget, C4};
use cardinal_core::{DiagramKind, Font, Gradient, Rect, Sides, Style};

use crate::style::{format_color, paint_color, parse_paint, Paint, StyleMap};

/// The draw.io default font family.
pub(crate) const DEFAULT_FAMILY: &str = "Helvetica";
/// The draw.io default font size.
pub(crate) const DEFAULT_SIZE: f32 = 12.0;

/// draw.io style for a shape glyph, as the closest built-in draw.io shape. Read backwards, its shape name gives
/// the catalogue shape of cells made in draw.io (see [`shape_for`]).
pub(crate) fn glyph_style(glyph: Glyph) -> StyleMap {
    let base = match glyph {
        Glyph::Rect => "rounded=0;whiteSpace=wrap;html=1;",
        Glyph::Rounded => "rounded=1;whiteSpace=wrap;html=1;",
        Glyph::Tile(_) => "rounded=1;whiteSpace=wrap;html=1;verticalAlign=bottom;spacingBottom=8;",
        Glyph::Stadium => "rounded=1;arcSize=50;whiteSpace=wrap;html=1;",
        Glyph::Ellipse => "ellipse;whiteSpace=wrap;html=1;",
        Glyph::Diamond => "rhombus;whiteSpace=wrap;html=1;",
        Glyph::Triangle => "triangle;direction=north;whiteSpace=wrap;html=1;",
        Glyph::Document => "shape=document;whiteSpace=wrap;html=1;boundedLbl=1;",
        Glyph::Documents => "shape=mxgraph.flowchart.multi-document;whiteSpace=wrap;html=1;",
        Glyph::Cylinder => "shape=cylinder3;whiteSpace=wrap;html=1;boundedLbl=1;size=15;",
        Glyph::Hexagon => "shape=hexagon;perimeter=hexagonPerimeter2;whiteSpace=wrap;html=1;size=0.2;",
        Glyph::Cloud => "ellipse;shape=cloud;whiteSpace=wrap;html=1;",
        Glyph::Parallelogram => {
            "shape=parallelogram;perimeter=parallelogramPerimeter;whiteSpace=wrap;html=1;fixedSize=1;size=20;"
        }
        Glyph::Trapezoid => {
            "shape=trapezoid;perimeter=trapezoidPerimeter;whiteSpace=wrap;html=1;fixedSize=1;size=20;"
        }
        Glyph::Star => "verticalLabelPosition=middle;shape=mxgraph.basic.star;whiteSpace=wrap;html=1;",
        Glyph::Component => "shape=component;align=left;spacingLeft=36;rounded=0;dashed=0;html=1;",
        Glyph::Cube => "shape=cube;whiteSpace=wrap;html=1;boundedLbl=1;backgroundOutline=1;darkOpacity=0.05;darkOpacity2=0.1;",
        Glyph::Line => "line;strokeWidth=1;html=1;",
        Glyph::Note => "shape=note;whiteSpace=wrap;html=1;size=14;",
        Glyph::Dot => "ellipse;fillColor=#000000;html=1;",
        Glyph::Bullseye => "ellipse;shape=endState;fillColor=#000000;html=1;",
        Glyph::Bar => "rounded=0;fillColor=#000000;strokeColor=none;html=1;",
        Glyph::Lane => "swimlane;startSize=24;whiteSpace=wrap;html=1;container=1;",
        Glyph::Frame => "rounded=0;whiteSpace=wrap;html=1;fillColor=none;container=1;strokeColor=#bbbbbb;verticalLabelPosition=top;verticalAlign=bottom;align=left;",
        Glyph::Bare => "text;html=1;align=center;verticalAlign=middle;whiteSpace=wrap;",
        Glyph::Class => {
            "verticalAlign=top;align=left;overflow=fill;whiteSpace=wrap;html=1;spacingLeft=4;"
        }
        Glyph::Actor => "shape=umlActor;verticalLabelPosition=bottom;verticalAlign=top;html=1;",
        Glyph::Package => {
            "shape=folder;fontStyle=1;spacingTop=10;tabWidth=40;tabHeight=14;tabPosition=left;html=1;whiteSpace=wrap;verticalAlign=top;"
        }
        Glyph::Boundary => "rounded=0;whiteSpace=wrap;html=1;verticalAlign=top;fillColor=none;",
        Glyph::Lifeline => {
            "shape=umlLifeline;perimeter=lifelinePerimeter;whiteSpace=wrap;html=1;container=1;collapsible=0;recursiveResize=0;outlineConnect=0;"
        }
        Glyph::Fragment => "shape=umlFrame;whiteSpace=wrap;html=1;",
        Glyph::Service => {
            "shape=image;verticalLabelPosition=bottom;verticalAlign=top;aspect=fixed;imageAspect=0;html=1;"
        }
        Glyph::Ui(widget) => widget_style(widget),
        Glyph::C4(kind) => c4_style(kind),
        Glyph::Dfd(kind) => dfd_style(kind),
        Glyph::Sticky(kind) => return sticky_style(kind),
        Glyph::Bpmn(kind) => bpmn_style(kind),
        Glyph::Device(device) => device_style(device),
        Glyph::Zone => "rounded=1;arcSize=4;dashed=1;container=1;whiteSpace=wrap;html=1;verticalAlign=top;align=left;spacingLeft=8;fontStyle=1;",
        Glyph::Feature => "rounded=1;whiteSpace=wrap;html=1;align=left;spacingLeft=24;",
        Glyph::Person => "rounded=1;arcSize=10;whiteSpace=wrap;html=1;align=left;spacingLeft=48;",
    };
    StyleMap::parse(base)
}

/// Plain boxes and labels laid out like the widget, since the exact look travels in the shape id.
fn widget_style(widget: Widget) -> &'static str {
    match widget {
        Widget::Window | Widget::Browser | Widget::Phone | Widget::Panel | Widget::Tabs => {
            "rounded=1;arcSize=4;whiteSpace=wrap;html=1;container=1;verticalAlign=top;align=left;spacingLeft=8;"
        }
        Widget::Button => "rounded=1;whiteSpace=wrap;html=1;",
        Widget::Input | Widget::Select => "rounded=1;arcSize=10;whiteSpace=wrap;html=1;align=left;spacingLeft=8;",
        Widget::Checkbox | Widget::Radio | Widget::Toggle => {
            "text;html=1;align=left;verticalAlign=middle;spacingLeft=22;"
        }
        Widget::Table => "rounded=0;whiteSpace=wrap;html=1;align=left;verticalAlign=top;spacingLeft=6;",
        Widget::Image => "rounded=0;whiteSpace=wrap;html=1;",
        Widget::Icon => "ellipse;whiteSpace=wrap;html=1;",
    }
}

/// draw.io's network stencils, with the label below the picture as Cardinal draws it.
fn device_style(device: Device) -> &'static str {
    match device {
        Device::Router => "shape=mxgraph.cisco.routers.router;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Switch => "shape=mxgraph.cisco.switches.workgroup_switch;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Firewall => "shape=mxgraph.cisco.security.firewall;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Server => "shape=mxgraph.cisco.servers.fileserver;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Rack => "shape=mxgraph.rackGeneral.container;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::AccessPoint => "shape=mxgraph.cisco.wireless.wireless_transport;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Workstation => "shape=mxgraph.cisco.computers_and_peripherals.pc;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Printer => "shape=mxgraph.cisco.computers_and_peripherals.printer;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
    }
}

fn c4_style(c4: C4) -> &'static str {
    match c4 {
        C4::Person => "shape=mxgraph.c4.person2;whiteSpace=wrap;html=1;",
        C4::Database => "shape=cylinder3;whiteSpace=wrap;html=1;size=10;",
        C4::External => "rounded=1;arcSize=6;whiteSpace=wrap;html=1;fillColor=#E9ECEF;",
        C4::Boundary => "rounded=0;dashed=1;container=1;fillColor=none;whiteSpace=wrap;html=1;verticalAlign=bottom;align=left;spacingLeft=8;",
        C4::System | C4::Container | C4::Component => "rounded=1;arcSize=6;whiteSpace=wrap;html=1;",
    }
}

fn dfd_style(dfd: Dfd) -> &'static str {
    match dfd {
        Dfd::Entity => "rounded=0;shadow=1;whiteSpace=wrap;html=1;",
        Dfd::Process => "rounded=1;arcSize=10;whiteSpace=wrap;html=1;",
        Dfd::Bubble => "ellipse;aspect=fixed;whiteSpace=wrap;html=1;",
        Dfd::Store => "shape=partialRectangle;right=0;whiteSpace=wrap;html=1;",
    }
}

/// Paper in the method's color, without an outline.
fn sticky_style(sticky: Sticky) -> StyleMap {
    let mut style_map =
        StyleMap::parse("rounded=0;whiteSpace=wrap;html=1;shadow=1;strokeColor=none;");
    style_map.set(
        "fillColor",
        format_color(cardinal_core::storm::color(sticky)),
    );
    style_map
}

/// draw.io's BPMN stencils.
fn bpmn_style(bpmn: Bpmn) -> &'static str {
    match bpmn {
        Bpmn::Start => "shape=mxgraph.bpmn.event;outline=standard;symbol=general;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Bpmn::Intermediate => "shape=mxgraph.bpmn.event;outline=catching;symbol=general;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Bpmn::End => "shape=mxgraph.bpmn.event;outline=end;symbol=terminate2;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Bpmn::Task => "rounded=1;arcSize=10;whiteSpace=wrap;html=1;",
        Bpmn::Subprocess => "rounded=1;arcSize=10;whiteSpace=wrap;html=1;",
        Bpmn::Gateway => "rhombus;whiteSpace=wrap;html=1;verticalLabelPosition=top;verticalAlign=bottom;",
        Bpmn::DataObject => "shape=note;size=12;whiteSpace=wrap;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Bpmn::Pool | Bpmn::Lane => "swimlane;horizontal=0;startSize=30;html=1;container=1;",
    }
}

/// draw.io shape names that [`glyph_style`] never writes, or writes for another shape, with the catalogue shape
/// files made in draw.io mean by them. Checked before the names [`glyph_style`] writes.
const READ_ONLY: &[(&str, &str)] = &[
    ("doubleEllipse", "free_circle"),
    ("note2", "free_note"),
    ("table", "free_rectangle"),
    ("waypoint", "free_junction"),
    ("startState", "activity_initial"),
    ("partialRectangle", "free_rectangle"),
    ("tableRow", "free_rectangle"),
    ("process", "free_rectangle"),
    ("mxgraph.flowchart.process", "free_rectangle"),
    ("cylinder", "free_cylinder"),
    ("cylinder2", "free_cylinder"),
    ("mxgraph.flowchart.database", "free_cylinder"),
    ("mxgraph.flowchart.terminator", "flow_terminator"),
    ("mxgraph.flowchart.decision", "free_diamond"),
    ("mxgraph.flowchart.document", "free_document"),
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

/// Shapes whose `top`, `right`, `bottom` and `left` style keys turn single borders off.
pub(crate) const PARTIAL: &[&str] = &["partialRectangle", "tableRow"];

/// The draw.io shape name of a style: `shape=...`, else the first bare token, else empty (a rectangle).
pub(crate) fn shape_name(style_map: &StyleMap) -> String {
    if let Some(shape) = style_map.get("shape") {
        return shape.to_string();
    }
    style_map
        .tokens()
        .find(|t| !NOT_SHAPES.contains(t))
        .unwrap_or_default()
        .to_string()
}

/// The catalogue shape each draw.io shape name written by [`glyph_style`] reads back as: the free-form shape
/// with that look when there is one, else the first in the catalogue. Plain rectangles (no name) are left to
/// [`rect_like`].
fn written_names() -> &'static HashMap<String, &'static str> {
    static NAMES: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let free = shapes::SHAPES
            .iter()
            .filter(|d| d.kind == DiagramKind::Free);
        let rest = shapes::SHAPES
            .iter()
            .filter(|d| d.kind != DiagramKind::Free);
        let mut out = HashMap::new();
        for definition in free.chain(rest) {
            let name = shape_name(&glyph_style(definition.glyph));
            if !name.is_empty() {
                out.entry(name).or_insert(definition.id);
            }
        }
        out
    })
}

/// The image of a style's `image` value when it is embedded: draw.io writes `data:image/png,` followed by base64,
/// dropping the `;base64` a style cannot hold. Web addresses give `None`.
pub(crate) fn picture(text: &str) -> Option<cardinal_core::Picture> {
    let rest = text.strip_prefix("data:image/")?;
    let (head, body) = rest.split_once(',')?;
    let plain = head.contains(";base64") || body.starts_with('%') || body.starts_with('<');
    if plain {
        return cardinal_core::Picture::from_url(text);
    }
    cardinal_core::Picture::from_url(&format!("data:image/{head};base64,{body}"))
}

/// What a vertex style could only be approximated as.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Approx {
    /// A linked (not embedded) image, drawn as a rectangle.
    Image,
    /// A draw.io shape with no faithful counterpart, by name.
    Shape(String),
}

/// Catalogue shape for a vertex style, with a note when it is only an approximation.
pub(crate) fn shape_for(style_map: &StyleMap) -> (&'static str, Option<Approx>) {
    if let Some(id) = style_map
        .get(cardinal_core::codec::SHAPE_KEY)
        .and_then(shapes::def)
        .map(|d| d.id)
    {
        return (id, None);
    }
    let name = shape_name(style_map);
    if style_map.has("image") || name == "image" || style_map.get("image").is_some() {
        return ("free_rectangle", Some(Approx::Image));
    }
    let exact = READ_ONLY
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, id)| *id)
        .or_else(|| written_names().get(&name).copied());
    if let Some(id) = exact {
        return (id, None);
    }
    if let Some((_, id)) = APPROXIMATE.iter().find(|(n, _)| *n == name) {
        return (id, Some(Approx::Shape(name)));
    }
    if matches!(name.as_str(), "" | "rect" | "rectangle" | "label") {
        return (rect_like(style_map), None);
    }
    ("free_rectangle", Some(Approx::Shape(name)))
}

fn rect_like(style_map: &StyleMap) -> &'static str {
    let none = |k: &str| style_map.get(k).and_then(parse_paint) == Some(Paint::None);
    if style_map.flag("container") {
        return "free_container";
    }
    if none("fillColor") && none("strokeColor") {
        return "free_text";
    }
    if !style_map.flag("rounded") {
        return "free_rectangle";
    }
    if style_map.num("arcSize").is_some_and(|a| a >= 50.0) && !style_map.flag("absoluteArcSize") {
        return "flow_terminator";
    }
    "free_rounded_rectangle"
}

/// Whether catalogue shape `id` is drawn with rounded corners whose radius the style carries.
pub(crate) fn rounded_glyph(id: &str) -> bool {
    shapes::glyph(id) == Glyph::Rounded
}

const SIDE_KEYS: [&str; 4] = ["top", "right", "bottom", "left"];

/// The bordered sides of a partial rectangle style; draw.io borders a side unless its key is `0`.
pub(crate) fn read_sides(style_map: &StyleMap) -> Sides {
    let [top, right, bottom, left] = SIDE_KEYS.map(|k| style_map.get(k) != Some("0"));
    Sides {
        top,
        right,
        bottom,
        left,
    }
}

/// Turns `style_map` into a partial rectangle bordering `sides`, unless it names a stencil other than a rectangle,
/// which draw.io cannot draw with single borders.
pub(crate) fn write_sides(style_map: &mut StyleMap, sides: Sides) {
    let name = shape_name(style_map);
    if !(name.is_empty() || PARTIAL.contains(&name.as_str())) {
        return;
    }
    style_map.set("shape", "partialRectangle");
    let on = [sides.top, sides.right, sides.bottom, sides.left];
    for (text, on) in SIDE_KEYS.iter().zip(on) {
        style_map.set(text, if on { "1" } else { "0" });
    }
}

/// The sides catalogue shape `id` borders by its own draw.io style, such as the open-ended data store; `None` when
/// the style borders a whole outline.
pub(crate) fn own_sides(id: &str) -> Option<Sides> {
    let style_map = glyph_style(shapes::glyph(id));
    PARTIAL
        .contains(&shape_name(&style_map).as_str())
        .then(|| read_sides(&style_map))
}

/// draw.io `fontStyle` bits Cardinal models.
const BOLD: i32 = 1;
const ITALIC: i32 = 2;

/// The `fontStyle` value `old` with the bold and italic bits of `font`, keeping draw.io's other bits (underline,
/// strike-through).
pub(crate) fn font_style(old: i32, font: &Font) -> i32 {
    let mut bits = old & !(BOLD | ITALIC);
    if font.bold {
        bits |= BOLD;
    }
    if font.italic {
        bits |= ITALIC;
    }
    bits
}

/// Cardinal style for a cell style, for vertices and edges alike. `bounds` sizes the corner radius.
pub(crate) fn element_style(style_map: &StyleMap, bounds: Rect, rounded_glyph: bool) -> Style {
    let color = |k: &str| style_map.get(k).and_then(parse_paint).map(paint_color);
    let font_style = style_map.num("fontStyle").unwrap_or(0.0) as i32;
    let alpha = style_map
        .num("opacity")
        .or_else(|| style_map.num("fillOpacity"))
        .map(|o| (o / 100.0).clamp(0.0, 1.0));
    let fill = color("fillColor");
    let gradient = match style_map.get("gradientColor").and_then(parse_paint) {
        Some(Paint::Color(end)) => Some(Gradient {
            start: fill.unwrap_or(cardinal_core::Color::WHITE),
            end,
            direction: 0,
        }),
        _ => None,
    };
    Style {
        font: Some(Font {
            family: style_map
                .get("fontFamily")
                .unwrap_or(DEFAULT_FAMILY)
                .to_string(),
            size: style_map.num("fontSize").unwrap_or(DEFAULT_SIZE),
            bold: font_style & BOLD != 0,
            italic: font_style & ITALIC != 0,
        }),
        text_color: color("fontColor"),
        fill,
        border: color("strokeColor"),
        gradient,
        alpha,
        corner_radius: corner_radius(style_map, bounds).filter(|_| rounded_glyph),
        sides: None,
        align: match style_map.get("align") {
            Some("left") => Some(cardinal_core::TextAlign::Left),
            Some("right") => Some(cardinal_core::TextAlign::Right),
            _ => None,
        },
        wrap: None,
    }
}

/// Corner radius draw.io uses for `rounded=1`: a percentage of the short side, or absolute with `absoluteArcSize=1`.
fn corner_radius(style_map: &StyleMap, bounds: Rect) -> Option<f32> {
    if !style_map.flag("rounded") {
        return None;
    }
    if style_map.flag("absoluteArcSize") {
        return Some(style_map.num("arcSize").unwrap_or(20.0) / 2.0);
    }
    let factor = style_map.num("arcSize").unwrap_or(15.0) / 100.0;
    Some((bounds.w.min(bounds.h) * factor).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_io_shapes_read_as_the_catalogue_shape_written_for_them() {
        let read = |style: &str| shape_for(&StyleMap::parse(style));
        for (style, id) in [
            ("ellipse;whiteSpace=wrap;", "free_circle"),
            ("swimlane;", "free_container"),
            ("ellipse;shape=endState;", "activity_final"),
            ("shape=umlActor;", "uml_actor"),
            ("shape=partialRectangle;right=0;", "free_rectangle"),
            ("shape=mxgraph.flowchart.terminator;", "flow_terminator"),
            ("shape=mxgraph.cisco.routers.router;", "net_router"),
            ("rounded=1;arcSize=50;", "flow_terminator"),
        ] {
            assert_eq!(read(style), (id, None), "{style}");
        }
        assert_eq!(
            read("shape=umlControl;"),
            ("free_circle", Some(Approx::Shape("umlControl".into())))
        );
        assert_eq!(
            read("shape=mxgraph.aws4.lambda;").1,
            Some(Approx::Shape("mxgraph.aws4.lambda".into()))
        );
    }

    #[test]
    fn font_style_keeps_the_bits_cardinal_does_not_model() {
        let font = Font {
            bold: false,
            italic: true,
            ..Font::default()
        };
        assert_eq!(font_style(1 | 4, &font), 2 | 4);
    }
}
