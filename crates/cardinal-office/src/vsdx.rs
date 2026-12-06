//! Visio (`.vsdx`): one page with a shape per node and a one-dimensional connector glued to its two shapes.
//!
//! A line's label is a text box with the page's color behind it, laid over the connector, because Visio and
//! LibreOffice draw the text of a connector without a background.
//!
//! Lengths are inches, 96 pixels to the inch, and the page's `y` axis points up.

use cardinal_core::{Color, Diagram, Font, Point};

use crate::pptx::label_node;
use crate::scene::{corners, Align, Arrow, Connector, Form, Node, Scene};
use crate::xml::{num, Xml};
use crate::zip;

const PIXELS_PER_INCH: f32 = 96.0;
const POINTS_PER_INCH: f32 = 72.0;
/// The point of an arc a quarter circle of radius one passes through, as a fraction of the radius from the center.
const QUARTER_MIDDLE: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// The inner radius of a five-pointed star, as a fraction of the outer one.
const STAR_INNER: f32 = 0.382;

const NS_VISIO: &str = "http://schemas.microsoft.com/office/visio/2012/main";
const NS_RELATIONSHIPS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_PACKAGE_RELATIONSHIPS: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships";
const NS_CONTENT_TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const VISIO_RELATIONSHIP: &str = "http://schemas.microsoft.com/visio/2010/relationships";

/// Writes `diagram` as a Visio drawing with one page the size of the drawing.
pub fn write(diagram: &Diagram) -> Vec<u8> {
    write_page(&Scene::of(diagram))
}

/// Writes `scene` as the only page of a Visio drawing.
pub fn write_page(scene: &Scene) -> Vec<u8> {
    zip::pack(&[
        ("[Content_Types].xml", content_types()),
        ("_rels/.rels", package_relationships()),
        ("docProps/core.xml", crate::core_properties("")),
        ("docProps/app.xml", crate::app_properties("Microsoft Visio")),
        ("visio/document.xml", document()),
        (
            "visio/_rels/document.xml.rels",
            relationship("pages", "pages/pages.xml"),
        ),
        ("visio/pages/pages.xml", pages(scene)),
        (
            "visio/pages/_rels/pages.xml.rels",
            relationship("page", "page1.xml"),
        ),
        ("visio/pages/page1.xml", page(scene)),
    ])
}

fn content_types() -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("Types", &[("xmlns", NS_CONTENT_TYPES)]);
    xml.empty(
        "Default",
        &[
            ("Extension", "rels"),
            (
                "ContentType",
                "application/vnd.openxmlformats-package.relationships+xml",
            ),
        ],
    );
    xml.empty(
        "Default",
        &[("Extension", "xml"), ("ContentType", "application/xml")],
    );
    let parts = [
        (
            "/visio/document.xml",
            "application/vnd.ms-visio.drawing.main+xml",
        ),
        (
            "/visio/pages/pages.xml",
            "application/vnd.ms-visio.pages+xml",
        ),
        (
            "/visio/pages/page1.xml",
            "application/vnd.ms-visio.page+xml",
        ),
        (
            "/docProps/core.xml",
            "application/vnd.openxmlformats-package.core-properties+xml",
        ),
        (
            "/docProps/app.xml",
            "application/vnd.openxmlformats-officedocument.extended-properties+xml",
        ),
    ];
    for (part, kind) in parts {
        xml.empty("Override", &[("PartName", part), ("ContentType", kind)]);
    }
    xml.finish()
}

fn package_relationships() -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("Relationships", &[("xmlns", NS_PACKAGE_RELATIONSHIPS)]);
    let parts = [
        (
            "rId1",
            format!("{VISIO_RELATIONSHIP}/document"),
            "visio/document.xml",
        ),
        (
            "rId2",
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties"
                .to_string(),
            "docProps/core.xml",
        ),
        (
            "rId3",
            format!("{NS_RELATIONSHIPS}/extended-properties"),
            "docProps/app.xml",
        ),
    ];
    for (id, kind, target) in &parts {
        xml.empty(
            "Relationship",
            &[("Id", id), ("Type", kind), ("Target", target)],
        );
    }
    xml.finish()
}

/// A relationships part with the one relationship `rId1` of Visio type `kind`.
fn relationship(kind: &str, target: &str) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("Relationships", &[("xmlns", NS_PACKAGE_RELATIONSHIPS)]);
    xml.empty(
        "Relationship",
        &[
            ("Id", "rId1"),
            ("Type", &format!("{VISIO_RELATIONSHIP}/{kind}")),
            ("Target", target),
        ],
    );
    xml.finish()
}

fn cell(xml: &mut Xml, name: &str, value: &str) {
    xml.empty("Cell", &[("N", name), ("V", value)]);
}

fn formula(xml: &mut Xml, name: &str, value: &str, formula: &str) {
    xml.empty("Cell", &[("N", name), ("V", value), ("F", formula)]);
}

fn inches(pixels: f32) -> String {
    num(pixels / PIXELS_PER_INCH)
}

/// The document with the one style sheet that shapes and text refer to as style 0.
fn document() -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start(
        "VisioDocument",
        &[
            ("xmlns", NS_VISIO),
            ("xmlns:r", NS_RELATIONSHIPS),
            ("xml:space", "preserve"),
        ],
    );
    xml.empty("DocumentSettings", &[]);
    xml.empty("Colors", &[]);
    xml.empty("FaceNames", &[]);
    xml.start("StyleSheets", &[]);
    xml.start(
        "StyleSheet",
        &[("ID", "0"), ("NameU", "No Style"), ("Name", "No Style")],
    );
    cell(&mut xml, "LineWeight", "0.01041666666666667");
    cell(&mut xml, "LineColor", "0");
    cell(&mut xml, "LinePattern", "1");
    cell(&mut xml, "FillForegnd", "1");
    cell(&mut xml, "FillBkgnd", "0");
    cell(&mut xml, "FillPattern", "1");
    xml.finish()
}

fn pages(scene: &Scene) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start(
        "Pages",
        &[
            ("xmlns", NS_VISIO),
            ("xmlns:r", NS_RELATIONSHIPS),
            ("xml:space", "preserve"),
        ],
    );
    xml.start(
        "Page",
        &[("ID", "0"), ("NameU", "Page-1"), ("Name", "Page-1")],
    );
    xml.start("PageSheet", &[]);
    cell(&mut xml, "PageWidth", &inches(scene.width));
    cell(&mut xml, "PageHeight", &inches(scene.height));
    xml.empty("Cell", &[("N", "PageScale"), ("V", "1"), ("U", "IN")]);
    xml.empty("Cell", &[("N", "DrawingScale"), ("V", "1"), ("U", "IN")]);
    xml.end();
    xml.empty("Rel", &[("r:id", "rId1")]);
    xml.finish()
}

fn page(scene: &Scene) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start(
        "PageContents",
        &[
            ("xmlns", NS_VISIO),
            ("xmlns:r", NS_RELATIONSHIPS),
            ("xml:space", "preserve"),
        ],
    );
    xml.start("Shapes", &[]);
    for node in &scene.nodes {
        shape(&mut xml, node, scene.height);
    }
    for connector in &scene.connectors {
        connect(&mut xml, connector, scene.height);
    }
    let last = scene
        .nodes
        .iter()
        .map(|n| n.id)
        .chain(scene.connectors.iter().map(|c| c.id))
        .max()
        .unwrap_or(0);
    let labelled = scene
        .connectors
        .iter()
        .filter(|c| !c.label.trim().is_empty());
    for (connector, id) in labelled.zip(last + 1..) {
        shape(&mut xml, &label_node(connector, id), scene.height);
    }
    xml.end();
    if scene
        .connectors
        .iter()
        .any(|c| c.from.is_some() || c.to.is_some())
    {
        xml.start("Connects", &[]);
        for connector in &scene.connectors {
            let ends = [
                (connector.from, "BeginX", "9"),
                (connector.to, "EndX", "12"),
            ];
            for (target, from_cell, from_part) in ends {
                let Some(target) = target else { continue };
                xml.empty(
                    "Connect",
                    &[
                        ("FromSheet", &connector.id.to_string()),
                        ("FromCell", from_cell),
                        ("FromPart", from_part),
                        ("ToSheet", &target.to_string()),
                        ("ToCell", "PinX"),
                        ("ToPart", "3"),
                    ],
                );
            }
        }
    }
    xml.finish()
}

fn color(color: Color) -> String {
    color.to_hex()
}

fn line_cells(xml: &mut Xml, stroke: Option<Color>, width: f32, dashed: bool) {
    cell(xml, "LineColor", &stroke.map_or("#000000".into(), color));
    cell(
        xml,
        "LinePattern",
        match (stroke, dashed) {
            (None, _) => "0",
            (Some(_), true) => "2",
            (Some(_), false) => "1",
        },
    );
    cell(xml, "LineWeight", &inches(width));
}

fn shape(xml: &mut Xml, node: &Node, page_height: f32) {
    let (w, h) = (
        node.bounds.w / PIXELS_PER_INCH,
        node.bounds.h / PIXELS_PER_INCH,
    );
    let middle = node.bounds.center();
    let id = node.id.to_string();
    xml.start(
        "Shape",
        &[
            ("ID", &id),
            ("NameU", &format!("Sheet.{id}")),
            ("Type", "Shape"),
            ("LineStyle", "0"),
            ("FillStyle", "0"),
            ("TextStyle", "0"),
        ],
    );
    cell(xml, "PinX", &inches(middle.x));
    cell(xml, "PinY", &inches(page_height - middle.y));
    cell(xml, "Width", &num(w));
    cell(xml, "Height", &num(h));
    formula(xml, "LocPinX", &num(w / 2.0), "Width*0.5");
    formula(xml, "LocPinY", &num(h / 2.0), "Height*0.5");
    cell(xml, "Angle", "0");
    let fill = node.fill.unwrap_or(Color::WHITE);
    cell(xml, "FillForegnd", &color(fill));
    cell(
        xml,
        "FillPattern",
        if node.fill.is_some() { "1" } else { "0" },
    );
    if fill.3 < 255 {
        cell(
            xml,
            "FillForegndTrans",
            &num(1.0 - f32::from(fill.3) / 255.0),
        );
    }
    line_cells(xml, node.stroke, 1.0, false);
    text_sections(xml, &node.font, node.text_color, node.align);
    geometry(xml, node, w, h);
    text(xml, &node.text);
    xml.end();
}

fn text_sections(xml: &mut Xml, font: &Font, text_color: Color, align: Align) {
    xml.start("Section", &[("N", "Character")])
        .start("Row", &[("IX", "0")]);
    cell(xml, "Color", &color(text_color));
    let style = i32::from(font.bold) | i32::from(font.italic) << 1;
    cell(xml, "Style", &style.to_string());
    cell(xml, "Size", &num(font.size / POINTS_PER_INCH));
    xml.end().end();
    xml.start("Section", &[("N", "Paragraph")])
        .start("Row", &[("IX", "0")]);
    let horizontal = match align {
        Align::Left => "0",
        Align::Center => "1",
        Align::Right => "2",
    };
    cell(xml, "HorzAlign", horizontal);
    xml.end().end();
}

fn text(xml: &mut Xml, text: &str) {
    if text.is_empty() {
        return;
    }
    xml.start("Text", &[]);
    xml.empty("cp", &[("IX", "0")]).empty("pp", &[("IX", "0")]);
    xml.text(text).end();
}

/// The outline as a geometry section, in the shape's own coordinates with the origin at its bottom left.
fn geometry(xml: &mut Xml, node: &Node, w: f32, h: f32) {
    xml.start("Section", &[("N", "Geometry"), ("IX", "0")]);
    cell(xml, "NoFill", if node.fill.is_some() { "0" } else { "1" });
    cell(xml, "NoLine", if node.stroke.is_some() { "0" } else { "1" });
    cell(xml, "NoShow", "0");
    cell(xml, "NoSnap", "0");
    cell(xml, "NoQuickDrag", "0");
    match node.form {
        Form::Rect | Form::Text => {
            polygon(xml, &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], w, h)
        }
        Form::Rounded(radius) => rounded(xml, radius / PIXELS_PER_INCH, w, h),
        Form::Ellipse => ellipse(xml, w, h),
        Form::Diamond => polygon(xml, &[(0.0, 0.5), (0.5, 1.0), (1.0, 0.5), (0.5, 0.0)], w, h),
        Form::Triangle => polygon(xml, &[(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)], w, h),
        Form::Parallelogram | Form::Trapezoid | Form::Hexagon => {
            polygon(xml, corners(node.form).unwrap_or_default(), w, h)
        }
        Form::Star => polygon(xml, &star(), w, h),
    }
    xml.end();
}

/// The corners of a five-pointed star inside the unit square, from the top point, with `y` up.
fn star() -> Vec<(f32, f32)> {
    (0..10)
        .map(|i| {
            let radius = if i % 2 == 0 { 0.5 } else { 0.5 * STAR_INNER };
            let angle = std::f32::consts::FRAC_PI_2 - i as f32 * std::f32::consts::PI / 5.0;
            (0.5 + radius * angle.cos(), 0.5 + radius * angle.sin())
        })
        .collect()
}

/// A closed polygon through `corners`, fractions of the width and height measured from the bottom left.
fn polygon(xml: &mut Xml, corners: &[(f32, f32)], w: f32, h: f32) {
    let closed = corners.iter().chain(corners.first());
    for (i, (x, y)) in closed.enumerate() {
        row(
            xml,
            if i == 0 { "MoveTo" } else { "LineTo" },
            i + 1,
            &[x * w, y * h],
        );
    }
}

fn row(xml: &mut Xml, kind: &str, index: usize, values: &[f32]) {
    const NAMES: [&str; 6] = ["X", "Y", "A", "B", "C", "D"];
    xml.start("Row", &[("T", kind), ("IX", &index.to_string())]);
    for (name, value) in NAMES.iter().zip(values) {
        cell(xml, name, &num(*value));
    }
    xml.end();
}

fn rounded(xml: &mut Xml, radius: f32, w: f32, h: f32) {
    let r = radius.min(w / 2.0).min(h / 2.0);
    if r < 0.001 {
        return polygon(xml, &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], w, h);
    }
    let near = r * (1.0 - QUARTER_MIDDLE);
    let corner = |x, y, through_x, through_y| [x, y, through_x, through_y, 0.0, 1.0];
    row(xml, "MoveTo", 1, &[r, 0.0]);
    row(xml, "LineTo", 2, &[w - r, 0.0]);
    row(xml, "EllipticalArcTo", 3, &corner(w, r, w - near, near));
    row(xml, "LineTo", 4, &[w, h - r]);
    row(
        xml,
        "EllipticalArcTo",
        5,
        &corner(w - r, h, w - near, h - near),
    );
    row(xml, "LineTo", 6, &[r, h]);
    row(
        xml,
        "EllipticalArcTo",
        7,
        &corner(0.0, h - r, near, h - near),
    );
    row(xml, "LineTo", 8, &[0.0, r]);
    row(xml, "EllipticalArcTo", 9, &corner(r, 0.0, near, near));
}

fn ellipse(xml: &mut Xml, w: f32, h: f32) {
    row(
        xml,
        "Ellipse",
        1,
        &[w / 2.0, h / 2.0, w, h / 2.0, w / 2.0, h],
    );
}

/// A one-dimensional shape from the start of the route to its end. Its geometry follows the route in coordinates
/// turned so that the shape's own `x` axis runs from the start to the end.
fn connect(xml: &mut Xml, connector: &Connector, page_height: f32) {
    let page_point = |p: &Point| (p.x / PIXELS_PER_INCH, (page_height - p.y) / PIXELS_PER_INCH);
    let (Some(first), Some(last)) = (connector.points.first(), connector.points.last()) else {
        return;
    };
    let ((bx, by), (ex, ey)) = (page_point(first), page_point(last));
    let angle = (ey - by).atan2(ex - bx);
    let id = connector.id.to_string();
    xml.start(
        "Shape",
        &[
            ("ID", &id),
            ("NameU", &format!("Sheet.{id}")),
            ("Type", "Shape"),
            ("LineStyle", "0"),
            ("FillStyle", "0"),
            ("TextStyle", "0"),
        ],
    );
    cell(xml, "PinX", &num(bx));
    cell(xml, "PinY", &num(by));
    cell(xml, "Width", &num((ex - bx).hypot(ey - by)));
    cell(xml, "Height", "0");
    cell(xml, "LocPinX", "0");
    cell(xml, "LocPinY", "0");
    cell(xml, "Angle", &num(angle));
    cell(xml, "BeginX", &num(bx));
    cell(xml, "BeginY", &num(by));
    cell(xml, "EndX", &num(ex));
    cell(xml, "EndY", &num(ey));
    cell(xml, "ObjType", "2");
    cell(xml, "FillPattern", "0");
    line_cells(
        xml,
        Some(connector.color),
        connector.width,
        connector.dashed,
    );
    for (begin, arrow) in [
        ("Begin", connector.start_arrow),
        ("End", connector.end_arrow),
    ] {
        let kind = match arrow {
            Arrow::None => continue,
            Arrow::Open => "1",
            Arrow::Filled => "4",
        };
        cell(xml, &format!("{begin}Arrow"), kind);
        cell(xml, &format!("{begin}ArrowSize"), "2");
    }
    text_sections(xml, &connector.font, Color::BLACK, Align::Center);
    xml.start("Section", &[("N", "Geometry"), ("IX", "0")]);
    cell(xml, "NoFill", "1");
    cell(xml, "NoLine", "0");
    cell(xml, "NoShow", "0");
    cell(xml, "NoSnap", "0");
    cell(xml, "NoQuickDrag", "0");
    for (i, point) in connector.points.iter().enumerate() {
        let (x, y) = page_point(point);
        let (dx, dy) = (x - bx, y - by);
        let along = dx * angle.cos() + dy * angle.sin();
        let across = -dx * angle.sin() + dy * angle.cos();
        row(
            xml,
            if i == 0 { "MoveTo" } else { "LineTo" },
            i + 1,
            &[along, across],
        );
    }
    xml.end();
    xml.end();
}
