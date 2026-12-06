//! PowerPoint (`.pptx`): one slide per scene, with preset shapes and connectors glued to them, or a [`Deck`] of
//! laid-out slides with text, pictures, notes and transitions.

mod deck;

pub use deck::{write_deck, Anchor, Bullet, Deck, DeckSlide, Item, Paragraph, TextBox, Transition};

use cardinal_core::{Color, Diagram, Point, Rect};

use crate::scene::{Align, Arrow, Connector, Form, Node, Scene};
use crate::xml::{num, Xml};
use crate::zip;

const EMU_PER_PIXEL: f32 = 9525.0;
/// PowerPoint refuses slides larger than 56 inches, 5376 pixels; larger scenes are scaled down to fit.
const MAX_SLIDE_PIXELS: f32 = 5000.0;
/// Space between a shape's edge and its text, in pixels.
const INSET: f32 = 4.0;
const LABEL_HEIGHT: f32 = 20.0;
const LABEL_CHARACTER: f32 = 7.0;

const NS_DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_RELATIONSHIPS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_PRESENTATION: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const RELATIONSHIP: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_PACKAGE_RELATIONSHIPS: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships";
const NS_CONTENT_TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const PRESENTATION_ML: &str = "application/vnd.openxmlformats-officedocument.presentationml";

/// Writes `diagram` as a presentation with one slide the size of the drawing.
pub fn write(diagram: &Diagram) -> Vec<u8> {
    write_slides(&[Scene::of(diagram)])
}

/// Writes one slide per scene. Every slide has the size of the largest scene, and each scene sits at its top left.
pub fn write_slides(scenes: &[Scene]) -> Vec<u8> {
    let width = scenes.iter().fold(0.0_f32, |w, s| w.max(s.width));
    let height = scenes.iter().fold(0.0_f32, |h, s| h.max(s.height));
    let scale = (MAX_SLIDE_PIXELS / width.max(height).max(1.0)).min(1.0);
    let emu = Emu(scale);
    let mut entries: Vec<(&str, Vec<u8>)> = vec![
        ("[Content_Types].xml", content_types(scenes.len())),
        ("_rels/.rels", package_relationships()),
        ("docProps/core.xml", crate::core_properties("")),
        (
            "docProps/app.xml",
            crate::app_properties("Microsoft Office PowerPoint"),
        ),
        (
            "ppt/presentation.xml",
            presentation(scenes.len(), emu.of(width), emu.of(height)),
        ),
        (
            "ppt/_rels/presentation.xml.rels",
            presentation_relationships(scenes.len()),
        ),
        (
            "ppt/slideMasters/slideMaster1.xml",
            MASTER.as_bytes().to_vec(),
        ),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            relationships(&[
                ("slideLayout", "../slideLayouts/slideLayout1.xml"),
                ("theme", "../theme/theme1.xml"),
            ]),
        ),
        (
            "ppt/slideLayouts/slideLayout1.xml",
            LAYOUT.as_bytes().to_vec(),
        ),
        (
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
            relationships(&[("slideMaster", "../slideMasters/slideMaster1.xml")]),
        ),
        ("ppt/theme/theme1.xml", THEME.as_bytes().to_vec()),
    ];
    let names: Vec<(String, String)> = (1..=scenes.len())
        .map(|n| {
            (
                format!("ppt/slides/slide{n}.xml"),
                format!("ppt/slides/_rels/slide{n}.xml.rels"),
            )
        })
        .collect();
    for ((slide, rels), scene) in names.iter().zip(scenes) {
        entries.push((slide, slide_part(scene, emu)));
        entries.push((
            rels,
            relationships(&[("slideLayout", "../slideLayouts/slideLayout1.xml")]),
        ));
    }
    zip::pack(&entries)
}

/// Converts pixels to English Metric Units at one scale.
#[derive(Clone, Copy)]
struct Emu(f32);

impl Emu {
    fn of(self, pixels: f32) -> i64 {
        (pixels * self.0 * EMU_PER_PIXEL).round() as i64
    }
    fn text(self, pixels: f32) -> String {
        self.of(pixels).to_string()
    }
}

fn content_types(slides: usize) -> Vec<u8> {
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
    let main = format!("{PRESENTATION_ML}.presentation.main+xml");
    let layout = format!("{PRESENTATION_ML}.slideLayout+xml");
    let master = format!("{PRESENTATION_ML}.slideMaster+xml");
    let fixed = [
        ("/ppt/presentation.xml", main.as_str()),
        ("/ppt/slideMasters/slideMaster1.xml", master.as_str()),
        ("/ppt/slideLayouts/slideLayout1.xml", layout.as_str()),
        (
            "/ppt/theme/theme1.xml",
            "application/vnd.openxmlformats-officedocument.theme+xml",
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
    for (part, kind) in fixed {
        xml.empty("Override", &[("PartName", part), ("ContentType", kind)]);
    }
    let slide = format!("{PRESENTATION_ML}.slide+xml");
    for n in 1..=slides {
        xml.empty(
            "Override",
            &[
                ("PartName", &format!("/ppt/slides/slide{n}.xml")),
                ("ContentType", &slide),
            ],
        );
    }
    xml.finish()
}

fn package_relationships() -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("Relationships", &[("xmlns", NS_PACKAGE_RELATIONSHIPS)]);
    let parts = [
        (
            "rId1",
            format!("{RELATIONSHIP}/officeDocument"),
            "ppt/presentation.xml",
        ),
        (
            "rId2",
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties"
                .into(),
            "docProps/core.xml",
        ),
        (
            "rId3",
            format!("{RELATIONSHIP}/extended-properties"),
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

/// A relationships part holding `(type name, target)` pairs, numbered `rId1`, `rId2`...
fn relationships(targets: &[(&str, &str)]) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("Relationships", &[("xmlns", NS_PACKAGE_RELATIONSHIPS)]);
    for (i, (kind, target)) in targets.iter().enumerate() {
        xml.empty(
            "Relationship",
            &[
                ("Id", &format!("rId{}", i + 1)),
                ("Type", &format!("{RELATIONSHIP}/{kind}")),
                ("Target", target),
            ],
        );
    }
    xml.finish()
}

fn presentation_relationships(slides: usize) -> Vec<u8> {
    let slide_targets: Vec<String> = (1..=slides)
        .map(|n| format!("slides/slide{n}.xml"))
        .collect();
    let mut targets = vec![("slideMaster", "slideMasters/slideMaster1.xml")];
    targets.extend(slide_targets.iter().map(|t| ("slide", t.as_str())));
    targets.push(("theme", "theme/theme1.xml"));
    relationships(&targets)
}

fn presentation(slides: usize, width: i64, height: i64) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start(
        "p:presentation",
        &[
            ("xmlns:a", NS_DRAWING),
            ("xmlns:r", NS_RELATIONSHIPS),
            ("xmlns:p", NS_PRESENTATION),
        ],
    );
    xml.start("p:sldMasterIdLst", &[]);
    xml.empty("p:sldMasterId", &[("id", "2147483648"), ("r:id", "rId1")])
        .end();
    xml.start("p:sldIdLst", &[]);
    for n in 1..=slides {
        xml.empty(
            "p:sldId",
            &[
                ("id", &(255 + n).to_string()),
                ("r:id", &format!("rId{}", n + 1)),
            ],
        );
    }
    xml.end();
    xml.empty(
        "p:sldSz",
        &[("cx", &width.to_string()), ("cy", &height.to_string())],
    );
    xml.empty("p:notesSz", &[("cx", "6858000"), ("cy", "9144000")]);
    xml.finish()
}

fn slide_part(scene: &Scene, emu: Emu) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start(
        "p:sld",
        &[
            ("xmlns:a", NS_DRAWING),
            ("xmlns:r", NS_RELATIONSHIPS),
            ("xmlns:p", NS_PRESENTATION),
        ],
    );
    xml.start("p:cSld", &[]).start("p:spTree", &[]);
    tree_group(&mut xml);
    draw_scene(&mut xml, scene, emu);
    xml.end().end();
    xml.start("p:clrMapOvr", &[])
        .empty("a:masterClrMapping", &[]);
    xml.finish()
}

/// The properties of a slide's shape tree, which every `p:spTree` opens with.
fn tree_group(xml: &mut Xml) {
    xml.start("p:nvGrpSpPr", &[]);
    xml.empty("p:cNvPr", &[("id", "1"), ("name", "")]);
    xml.empty("p:cNvGrpSpPr", &[]).empty("p:nvPr", &[]).end();
    xml.start("p:grpSpPr", &[]).start("a:xfrm", &[]);
    xml.empty("a:off", &[("x", "0"), ("y", "0")]);
    xml.empty("a:ext", &[("cx", "0"), ("cy", "0")]);
    xml.empty("a:chOff", &[("x", "0"), ("y", "0")]);
    xml.empty("a:chExt", &[("cx", "0"), ("cy", "0")]);
    xml.end().end();
}

/// The shapes of `scene`, then its connectors with their labels, into an open `p:spTree`. Shape ids run from
/// `slide_id(1)` to `slide_id(last_id(scene) + connectors)`.
fn draw_scene(xml: &mut Xml, scene: &Scene, emu: Emu) {
    for node in &scene.nodes {
        shape(xml, node, slide_id(node.id), emu, false);
    }
    let mut label_ids = scene.last_id() + 1..;
    for connector in &scene.connectors {
        connection(xml, scene, connector, emu);
        let Some(id) = label_ids
            .next()
            .filter(|_| !connector.label.trim().is_empty())
        else {
            continue;
        };
        shape(xml, &label_node(connector, id), slide_id(id), emu, true);
    }
}

/// Scene ids start at 1 and the slide's own group takes id 1, so every shape moves up by one.
fn slide_id(id: u32) -> u32 {
    id + 1
}

fn hex(color: Color) -> String {
    color.to_hex().trim_start_matches('#').to_string()
}

fn solid_fill(xml: &mut Xml, color: Color) {
    xml.start("a:solidFill", &[]);
    if color.3 == 255 {
        xml.empty("a:srgbClr", &[("val", &hex(color))]);
    } else {
        xml.start("a:srgbClr", &[("val", &hex(color))]);
        let alpha = (f32::from(color.3) / 255.0 * 100_000.0).round();
        xml.empty("a:alpha", &[("val", &num(alpha))]).end();
    }
    xml.end();
}

/// `label` marks the text box of a connector, whose text stays on one line.
fn shape(xml: &mut Xml, node: &Node, id: u32, emu: Emu, label: bool) {
    let is_text = node.form == Form::Text;
    xml.start("p:sp", &[]).start("p:nvSpPr", &[]);
    xml.empty(
        "p:cNvPr",
        &[("id", &id.to_string()), ("name", &format!("Shape {id}"))],
    );
    let box_flag: &[(&str, &str)] = if is_text { &[("txBox", "1")] } else { &[] };
    xml.empty("p:cNvSpPr", box_flag).empty("p:nvPr", &[]).end();
    xml.start("p:spPr", &[]);
    transform(xml, node.bounds, emu, false, false);
    geometry(xml, node);
    match node.fill {
        Some(color) => solid_fill(xml, color),
        None => {
            xml.empty("a:noFill", &[]);
        }
    }
    match node.stroke {
        Some(color) => {
            xml.start("a:ln", &[("w", &emu.text(1.0))]);
            solid_fill(xml, color);
            xml.end();
        }
        None => {
            xml.start("a:ln", &[]).empty("a:noFill", &[]).end();
        }
    }
    xml.end();
    text_body(xml, node, emu, label);
    xml.end();
}

fn transform(xml: &mut Xml, bounds: Rect, emu: Emu, flip_h: bool, flip_v: bool) {
    let mut attributes = Vec::new();
    if flip_h {
        attributes.push(("flipH", "1"));
    }
    if flip_v {
        attributes.push(("flipV", "1"));
    }
    xml.start("a:xfrm", &attributes);
    xml.empty(
        "a:off",
        &[("x", &emu.text(bounds.x)), ("y", &emu.text(bounds.y))],
    );
    xml.empty(
        "a:ext",
        &[("cx", &emu.text(bounds.w)), ("cy", &emu.text(bounds.h))],
    );
    xml.end();
}

/// The preset geometry of a node. Adjust handles keep the corner radius and the slant that Cardinal draws.
fn geometry(xml: &mut Xml, node: &Node) {
    let short = node.bounds.w.min(node.bounds.h).max(1.0);
    let (preset, adjust) = match node.form {
        Form::Rect | Form::Text => ("rect", None),
        Form::Rounded(radius) => ("roundRect", Some((radius / short).clamp(0.0, 0.5))),
        Form::Ellipse => ("ellipse", None),
        Form::Diamond => ("diamond", None),
        Form::Triangle => ("triangle", None),
        Form::Parallelogram => ("parallelogram", None),
        Form::Trapezoid => ("trapezoid", None),
        Form::Hexagon => ("hexagon", None),
        Form::Star => ("star5", None),
    };
    xml.start("a:prstGeom", &[("prst", preset)]);
    match adjust {
        Some(ratio) => {
            xml.start("a:avLst", &[]);
            let formula = format!("val {}", (ratio * 100_000.0).round());
            xml.empty("a:gd", &[("name", "adj"), ("fmla", &formula)])
                .end();
        }
        None => {
            xml.empty("a:avLst", &[]);
        }
    }
    xml.end();
}

/// How far the text rectangle of a preset geometry is inside the bounding box, as fractions of the width and height.
/// Text boxes are widened by this much so that text can use the whole box.
fn text_margin(form: Form) -> (f32, f32) {
    match form {
        Form::Diamond => (0.25, 0.25),
        Form::Ellipse => (0.1464, 0.1464),
        _ => (0.0, 0.0),
    }
}

fn text_body(xml: &mut Xml, node: &Node, emu: Emu, label: bool) {
    let (across, down) = text_margin(node.form);
    let horizontal = emu.text(INSET - across * node.bounds.w);
    let vertical = emu.text(INSET - down * node.bounds.h);
    xml.start("p:txBody", &[]);
    xml.start(
        "a:bodyPr",
        &[
            ("wrap", if label { "none" } else { "square" }),
            ("lIns", &horizontal),
            ("tIns", &vertical),
            ("rIns", &horizontal),
            ("bIns", &vertical),
            ("rtlCol", "0"),
            ("anchor", "ctr"),
        ],
    );
    xml.empty("a:noAutofit", &[]).end();
    xml.empty("a:lstStyle", &[]);
    let size = (node.font.size * emu.0 * 100.0).round().max(100.0);
    let size = num(size);
    let align = match node.align {
        Align::Left => "l",
        Align::Center => "ctr",
        Align::Right => "r",
    };
    for line in node.text.split('\n') {
        xml.start("a:p", &[]).empty("a:pPr", &[("algn", align)]);
        let attributes = [
            ("lang", "en-US"),
            ("sz", size.as_str()),
            ("b", if node.font.bold { "1" } else { "0" }),
            ("i", if node.font.italic { "1" } else { "0" }),
        ];
        if line.is_empty() {
            xml.empty("a:endParaRPr", &attributes);
            xml.end();
            continue;
        }
        xml.start("a:r", &[]).start("a:rPr", &attributes);
        solid_fill(xml, node.text_color);
        xml.empty("a:latin", &[("typeface", &node.font.family)])
            .end();
        xml.start("a:t", &[]).text(line).end().end().end();
    }
    xml.end();
}

/// A text box for the label of a connector, centered on the middle of its route.
pub(crate) fn label_node(connector: &Connector, id: u32) -> Node {
    let middle = middle_of(&connector.points);
    let longest = connector
        .label
        .lines()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0) as f32;
    let width = (longest * LABEL_CHARACTER + 2.0 * INSET).max(LABEL_HEIGHT);
    let height = connector.label.lines().count().max(1) as f32 * LABEL_HEIGHT;
    Node {
        id,
        form: Form::Text,
        bounds: Rect::new(
            middle.x - width / 2.0,
            middle.y - height / 2.0,
            width,
            height,
        ),
        text: connector.label.clone(),
        fill: Some(Color::WHITE),
        stroke: None,
        text_color: Color::BLACK,
        font: connector.font.clone(),
        align: Align::Center,
    }
}

/// The point halfway along the polyline `points`.
pub(crate) fn middle_of(points: &[Point]) -> Point {
    let length: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = length / 2.0;
    for pair in points.windows(2) {
        let span = pair[0].distance(pair[1]);
        if left <= span && span > 0.0 {
            let t = left / span;
            return Point::new(
                pair[0].x + (pair[1].x - pair[0].x) * t,
                pair[0].y + (pair[1].y - pair[0].y) * t,
            );
        }
        left -= span;
    }
    points.first().copied().unwrap_or_default()
}

/// The shape id and connection site of `node` that the end of a route at `at` is nearest to.
fn site(scene: &Scene, node: Option<u32>, at: Point) -> Option<(u32, usize)> {
    let node = scene.nodes.iter().find(|n| Some(n.id) == node)?;
    let bounds = node.bounds;
    let middles = [
        Point::new(bounds.x + bounds.w / 2.0, bounds.y),
        Point::new(bounds.x, bounds.y + bounds.h / 2.0),
        Point::new(bounds.x + bounds.w / 2.0, bounds.bottom()),
        Point::new(bounds.right(), bounds.y + bounds.h / 2.0),
    ];
    let nearest = (0..4).min_by(|a, b| {
        middles[*a]
            .distance(at)
            .total_cmp(&middles[*b].distance(at))
    })?;
    // Connection sites are numbered by the preset: top, left, bottom, right. A parallelogram and a star have sites
    // on their slanted edges and points that these four do not name, and a glued end would jump to the wrong one.
    let sites: [usize; 4] = match node.form {
        Form::Ellipse => [0, 2, 4, 6],
        Form::Hexagon => [4, 3, 2, 0],
        Form::Triangle => [0, 1, 3, 5],
        Form::Parallelogram | Form::Star => return None,
        _ => [0, 1, 2, 3],
    };
    Some((slide_id(node.id), *sites.get(nearest)?))
}

fn connection(xml: &mut Xml, scene: &Scene, connector: &Connector, emu: Emu) {
    let (Some(&first), Some(&last), Some(frame)) = (
        connector.points.first(),
        connector.points.last(),
        Rect::around(&connector.points),
    ) else {
        return;
    };
    let id = slide_id(connector.id);
    xml.start("p:cxnSp", &[]).start("p:nvCxnSpPr", &[]);
    xml.empty(
        "p:cNvPr",
        &[
            ("id", &id.to_string()),
            ("name", &format!("Connector {id}")),
        ],
    );
    xml.start("p:cNvCxnSpPr", &[]);
    for (tag, node, at) in [
        ("a:stCxn", connector.from, first),
        ("a:endCxn", connector.to, last),
    ] {
        let Some((target, index)) = site(scene, node, at) else {
            continue;
        };
        xml.empty(
            tag,
            &[("id", &target.to_string()), ("idx", &index.to_string())],
        );
    }
    xml.end().empty("p:nvPr", &[]).end();
    xml.start("p:spPr", &[]);
    if connector.points.len() == 2 {
        transform(xml, frame, emu, last.x < first.x, last.y < first.y);
        xml.start("a:prstGeom", &[("prst", "line")])
            .empty("a:avLst", &[])
            .end();
    } else {
        transform(xml, frame, emu, false, false);
        polyline(xml, &connector.points, frame, emu);
    }
    xml.start("a:ln", &[("w", &emu.text(connector.width))]);
    solid_fill(xml, connector.color);
    if connector.dashed {
        xml.empty("a:prstDash", &[("val", "dash")]);
    }
    for (tag, arrow) in [
        ("a:headEnd", connector.start_arrow),
        ("a:tailEnd", connector.end_arrow),
    ] {
        let kind = match arrow {
            Arrow::None => continue,
            Arrow::Open => "arrow",
            Arrow::Filled => "triangle",
        };
        xml.empty(tag, &[("type", kind)]);
    }
    xml.end().end().end();
}

/// A custom geometry through `points`, for routes with bends, which no connector preset draws.
fn polyline(xml: &mut Xml, points: &[Point], frame: Rect, emu: Emu) {
    let (w, h) = (emu.text(frame.w), emu.text(frame.h));
    xml.start("a:custGeom", &[]);
    for empty in ["a:avLst", "a:gdLst", "a:ahLst", "a:cxnLst"] {
        xml.empty(empty, &[]);
    }
    xml.empty("a:rect", &[("l", "0"), ("t", "0"), ("r", "r"), ("b", "b")]);
    xml.start("a:pathLst", &[])
        .start("a:path", &[("w", &w), ("h", &h), ("fill", "none")]);
    for (i, point) in points.iter().enumerate() {
        let tag = if i == 0 { "a:moveTo" } else { "a:lnTo" };
        xml.start(tag, &[]);
        xml.empty(
            "a:pt",
            &[
                ("x", &emu.text(point.x - frame.x)),
                ("y", &emu.text(point.y - frame.y)),
            ],
        );
        xml.end();
    }
    xml.end().end().end();
}

const MASTER: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>"#;

const LAYOUT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank" preserve="1"><p:cSld name="Blank"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#;

const THEME: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Cardinal"><a:themeElements><a:clrScheme name="Cardinal"><a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="333333"/></a:dk2><a:lt2><a:srgbClr val="F2F2F2"/></a:lt2><a:accent1><a:srgbClr val="4472C4"/></a:accent1><a:accent2><a:srgbClr val="ED7D31"/></a:accent2><a:accent3><a:srgbClr val="A5A5A5"/></a:accent3><a:accent4><a:srgbClr val="FFC000"/></a:accent4><a:accent5><a:srgbClr val="5B9BD5"/></a:accent5><a:accent6><a:srgbClr val="70AD47"/></a:accent6><a:hlink><a:srgbClr val="0563C1"/></a:hlink><a:folHlink><a:srgbClr val="954F72"/></a:folHlink></a:clrScheme><a:fontScheme name="Cardinal"><a:majorFont><a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="Cardinal"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#;
