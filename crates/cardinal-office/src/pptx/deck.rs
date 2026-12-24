//! A slide deck: slides of positioned text boxes, tables, pictures, rules and editable diagrams, with speaker notes,
//! transitions and click builds. Whoever builds a [`Deck`] decides what it says and where; this module only writes PresentationML.

use cardinal_core::paper::Align;
use cardinal_core::{Color, ElementId, Point, Rect};

use super::{
    package_relationships, relationships, solid_fill, transform, tree_group, Emu, LAYOUT, MASTER,
    NS_CONTENT_TYPES, NS_DRAWING, NS_PRESENTATION, NS_RELATIONSHIPS, PRESENTATION_ML, THEME,
};
use crate::docx::{Image, ImageFormat, Run};
use crate::scene::Scene;
use crate::xml::{num, Xml};
use crate::zip;

/// Hundredths of a point per point, the unit of DrawingML font sizes.
const CENTIPOINTS: f32 = 100.0;
/// English Metric Units per point.
const EMU_PER_POINT: f32 = 12_700.0;
/// The notes page, portrait letter-like, in EMU: what PowerPoint itself writes.
const NOTES_WIDTH: i64 = 6_858_000;
const NOTES_HEIGHT: i64 = 9_144_000;

const TABLE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";

/// The Office 2016 extension that gives a picture its SVG drawing, and its namespace.
const SVG_EXTENSION: &str = "{96DAC541-7B7A-43D3-8B79-37D633B846F1}";
const NS_SVG: &str = "http://schemas.microsoft.com/office/drawing/2016/SVG/main";

/// Space between a table cell's edge and its text, in pixels.
pub const CELL_INSET: f32 = 6.0;

/// A whole presentation. Lengths are pixels at 96 to the inch.
#[derive(Clone, Debug, PartialEq)]
pub struct Deck {
    pub title: String,
    pub width: f32,
    pub height: f32,
    pub background: Color,
    pub slides: Vec<DeckSlide>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeckSlide {
    /// Drawn back to front.
    pub items: Vec<Item>,
    /// Speaker notes; empty writes no notes page.
    pub notes: String,
    pub transition: Transition,
}

/// How a slide comes in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transition {
    #[default]
    Cut,
    Fade {
        ms: u32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Text(TextBox),
    /// A picture stretched over `bounds`; the caller keeps its proportions.
    Picture {
        bounds: Rect,
        image: Image,
        /// The drawing `image` rasterizes, which newer PowerPoint shows in its place.
        svg: Option<Vec<u8>>,
    },
    /// A straight line, `width` in pixels.
    Rule {
        from: Point,
        to: Point,
        color: Color,
        width: f32,
    },
    /// Editable shapes and connectors already placed on the slide, such as [`Scene::fitted`] makes.
    Shapes {
        scene: Scene,
        /// The elements that appear on each click, in order; those no click names show from the start.
        builds: Vec<Vec<ElementId>>,
    },
    Table(Table),
}

/// A table with columns of equal width and rows that share the height of `bounds`.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub bounds: Rect,
    /// Cells by row, the first row the header. Short rows are filled with empty cells.
    pub rows: Vec<Vec<Paragraph>>,
    pub rule: Color,
}

/// A box of paragraphs with no inset.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub bounds: Rect,
    pub paragraphs: Vec<Paragraph>,
    pub anchor: Anchor,
    /// A dashed outline in this colour, for placeholders.
    pub frame: Option<Color>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anchor {
    #[default]
    Top,
    Middle,
    Bottom,
}

/// A paragraph whose runs take its font, size and colour unless they set their own colour or weight.
#[derive(Clone, Debug, PartialEq)]
pub struct Paragraph {
    pub runs: Vec<Run>,
    pub font: String,
    /// Points.
    pub size: f32,
    pub color: Color,
    pub bold: bool,
    pub italic: bool,
    pub align: Align,
    pub bullet: Option<Bullet>,
    /// Nesting of a list item, 0 for the outermost.
    pub level: u8,
    /// Space after the paragraph, in points.
    pub space_after: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bullet {
    Dash,
    Number,
}

/// Writes `deck` as a `.pptx` package.
pub fn write_deck(deck: &Deck) -> Vec<u8> {
    let emu = Emu(1.0);
    let count = deck.slides.len();
    let with_notes: Vec<bool> = deck
        .slides
        .iter()
        .map(|s| !s.notes.trim().is_empty())
        .collect();
    let any_notes = with_notes.iter().any(|n| *n);
    let images: Vec<Vec<Media>> = deck.slides.iter().map(slide_media).collect();

    let mut entries: Vec<(String, Vec<u8>)> = vec![
        (
            "[Content_Types].xml".into(),
            content_types(count, &with_notes, any_notes),
        ),
        ("_rels/.rels".into(), package_relationships()),
        (
            "docProps/core.xml".into(),
            crate::core_properties(&deck.title),
        ),
        (
            "docProps/app.xml".into(),
            crate::app_properties("Microsoft Office PowerPoint"),
        ),
        (
            "ppt/presentation.xml".into(),
            presentation(count, any_notes, emu.of(deck.width), emu.of(deck.height)),
        ),
        (
            "ppt/_rels/presentation.xml.rels".into(),
            presentation_relationships(count, any_notes),
        ),
        (
            "ppt/slideMasters/slideMaster1.xml".into(),
            MASTER.as_bytes().to_vec(),
        ),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels".into(),
            relationships(&[
                ("slideLayout", "../slideLayouts/slideLayout1.xml"),
                ("theme", "../theme/theme1.xml"),
            ]),
        ),
        (
            "ppt/slideLayouts/slideLayout1.xml".into(),
            LAYOUT.as_bytes().to_vec(),
        ),
        (
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(),
            relationships(&[("slideMaster", "../slideMasters/slideMaster1.xml")]),
        ),
        ("ppt/theme/theme1.xml".into(), THEME.as_bytes().to_vec()),
    ];
    if any_notes {
        entries.push((
            "ppt/notesMasters/notesMaster1.xml".into(),
            NOTES_MASTER.as_bytes().to_vec(),
        ));
        entries.push((
            "ppt/notesMasters/_rels/notesMaster1.xml.rels".into(),
            relationships(&[("theme", "../theme/theme2.xml")]),
        ));
        entries.push(("ppt/theme/theme2.xml".into(), THEME.as_bytes().to_vec()));
    }
    let mut picture = 0;
    for (index, slide) in deck.slides.iter().enumerate() {
        let n = index + 1;
        let pictures = images.get(index).map_or(&[][..], Vec::as_slice);
        let mut media = Vec::new();
        for (extension, bytes) in pictures {
            picture += 1;
            let name = format!("image{picture}.{extension}");
            entries.push((format!("ppt/media/{name}"), bytes.to_vec()));
            media.push(format!("../media/{name}"));
        }
        let notes = with_notes.get(index).copied().unwrap_or(false);
        let mut targets = vec![(
            "slideLayout".to_string(),
            "../slideLayouts/slideLayout1.xml".to_string(),
        )];
        targets.extend(media.into_iter().map(|m| ("image".to_string(), m)));
        if notes {
            targets.push((
                "notesSlide".to_string(),
                format!("../notesSlides/notesSlide{n}.xml"),
            ));
        }
        let targets: Vec<(&str, &str)> = targets
            .iter()
            .map(|(kind, target)| (kind.as_str(), target.as_str()))
            .collect();
        entries.push((
            format!("ppt/slides/slide{n}.xml"),
            slide_part(deck, slide, emu),
        ));
        entries.push((
            format!("ppt/slides/_rels/slide{n}.xml.rels"),
            relationships(&targets),
        ));
        if notes {
            entries.push((
                format!("ppt/notesSlides/notesSlide{n}.xml"),
                notes_part(&slide.notes),
            ));
            entries.push((
                format!("ppt/notesSlides/_rels/notesSlide{n}.xml.rels"),
                relationships(&[
                    ("notesMaster", "../notesMasters/notesMaster1.xml"),
                    ("slide", &format!("../slides/slide{n}.xml")),
                ]),
            ));
        }
    }
    zip::pack(&entries)
}

/// The extension and bytes of a media file.
type Media<'a> = (&'static str, &'a [u8]);

/// The media of a slide in the order of its relationships: each picture, then its SVG if it has one.
fn slide_media(slide: &DeckSlide) -> Vec<Media<'_>> {
    let mut media = Vec::new();
    for item in &slide.items {
        if let Item::Picture { image, svg, .. } = item {
            media.push((image.format.extension(), image.bytes.as_slice()));
            media.extend(svg.as_ref().map(|svg| ("svg", svg.as_slice())));
        }
    }
    media
}

fn content_types(slides: usize, with_notes: &[bool], any_notes: bool) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("Types", &[("xmlns", NS_CONTENT_TYPES)]);
    let defaults = [
        (
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        ),
        ("xml", "application/xml"),
        (
            ImageFormat::Png.extension(),
            ImageFormat::Png.content_type(),
        ),
        (
            ImageFormat::Jpeg.extension(),
            ImageFormat::Jpeg.content_type(),
        ),
        ("svg", "image/svg+xml"),
    ];
    for (extension, kind) in defaults {
        xml.empty(
            "Default",
            &[("Extension", extension), ("ContentType", kind)],
        );
    }
    let theme = "application/vnd.openxmlformats-officedocument.theme+xml".to_string();
    let mut overrides = vec![
        (
            "/ppt/presentation.xml".to_string(),
            format!("{PRESENTATION_ML}.presentation.main+xml"),
        ),
        (
            "/ppt/slideMasters/slideMaster1.xml".to_string(),
            format!("{PRESENTATION_ML}.slideMaster+xml"),
        ),
        (
            "/ppt/slideLayouts/slideLayout1.xml".to_string(),
            format!("{PRESENTATION_ML}.slideLayout+xml"),
        ),
        ("/ppt/theme/theme1.xml".to_string(), theme.clone()),
        (
            "/docProps/core.xml".to_string(),
            "application/vnd.openxmlformats-package.core-properties+xml".to_string(),
        ),
        (
            "/docProps/app.xml".to_string(),
            "application/vnd.openxmlformats-officedocument.extended-properties+xml".to_string(),
        ),
    ];
    if any_notes {
        overrides.push((
            "/ppt/notesMasters/notesMaster1.xml".to_string(),
            format!("{PRESENTATION_ML}.notesMaster+xml"),
        ));
        overrides.push(("/ppt/theme/theme2.xml".to_string(), theme));
    }
    for n in 1..=slides {
        overrides.push((
            format!("/ppt/slides/slide{n}.xml"),
            format!("{PRESENTATION_ML}.slide+xml"),
        ));
        if with_notes.get(n - 1).copied().unwrap_or(false) {
            overrides.push((
                format!("/ppt/notesSlides/notesSlide{n}.xml"),
                format!("{PRESENTATION_ML}.notesSlide+xml"),
            ));
        }
    }
    for (part, kind) in &overrides {
        xml.empty("Override", &[("PartName", part), ("ContentType", kind)]);
    }
    xml.finish()
}

/// The presentation's relationships: the master as `rId1`, the slides from `rId2`, then the theme and the notes
/// master.
fn presentation_relationships(slides: usize, notes: bool) -> Vec<u8> {
    let slide_targets: Vec<String> = (1..=slides)
        .map(|n| format!("slides/slide{n}.xml"))
        .collect();
    let mut targets = vec![("slideMaster", "slideMasters/slideMaster1.xml")];
    targets.extend(slide_targets.iter().map(|t| ("slide", t.as_str())));
    targets.push(("theme", "theme/theme1.xml"));
    if notes {
        targets.push(("notesMaster", "notesMasters/notesMaster1.xml"));
    }
    relationships(&targets)
}

fn presentation(slides: usize, notes: bool, width: i64, height: i64) -> Vec<u8> {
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
    if notes {
        xml.start("p:notesMasterIdLst", &[]);
        xml.empty(
            "p:notesMasterId",
            &[("r:id", &format!("rId{}", slides + 3))],
        )
        .end();
    }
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
    xml.empty(
        "p:notesSz",
        &[
            ("cx", &NOTES_WIDTH.to_string()),
            ("cy", &NOTES_HEIGHT.to_string()),
        ],
    );
    xml.finish()
}

fn slide_part(deck: &Deck, slide: &DeckSlide, emu: Emu) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start(
        "p:sld",
        &[
            ("xmlns:a", NS_DRAWING),
            ("xmlns:r", NS_RELATIONSHIPS),
            ("xmlns:p", NS_PRESENTATION),
        ],
    );
    xml.start("p:cSld", &[]);
    xml.start("p:bg", &[]).start("p:bgPr", &[]);
    solid_fill(&mut xml, deck.background);
    xml.empty("a:effectLst", &[]).end().end();
    xml.start("p:spTree", &[]);
    tree_group(&mut xml);
    let mut next_id: u32 = 2;
    // The slide's relationships list the layout as rId1 and then its pictures in order.
    let mut picture = 1;
    let mut clicks: Vec<Vec<Target>> = Vec::new();
    for item in &slide.items {
        match item {
            Item::Text(text) => {
                text_box(&mut xml, text, next_id, emu);
                next_id += 1;
            }
            Item::Picture { bounds, svg, .. } => {
                picture += 1;
                let raster = picture;
                let vector = svg.as_ref().map(|_| {
                    picture += 1;
                    picture
                });
                picture_part(&mut xml, *bounds, next_id, (raster, vector), emu);
                next_id += 1;
            }
            Item::Rule {
                from,
                to,
                color,
                width,
            } => {
                rule(&mut xml, (*from, *to), *color, *width, next_id, emu);
                next_id += 1;
            }
            Item::Table(table) => {
                table_frame(&mut xml, table, next_id, emu);
                next_id += 1;
            }
            Item::Shapes { scene, builds } => {
                let scene = scene.renumbered(next_id - 1);
                super::draw_scene(&mut xml, &scene, emu);
                clicks.extend(
                    builds
                        .iter()
                        .map(|elements| targets(&scene, elements))
                        .filter(|targets| !targets.is_empty()),
                );
                let used = u32::try_from(scene.connectors.len()).unwrap_or(u32::MAX);
                next_id = (scene.last_id().max(next_id - 1))
                    .saturating_add(used)
                    .saturating_add(2);
            }
        }
    }
    xml.end().end();
    xml.start("p:clrMapOvr", &[])
        .empty("a:masterClrMapping", &[])
        .end();
    transition(&mut xml, slide.transition);
    if !clicks.is_empty() {
        timing(&mut xml, &clicks);
    }
    xml.finish()
}

/// A shape of a slide that a click reveals.
struct Target {
    id: u32,
    /// Whether it is a `p:sp`, which the build list names; a connector is not.
    shape: bool,
}

/// The shapes of `scene` that draw `elements`, numbered as [`super::draw_scene`] numbers them.
fn targets(scene: &Scene, elements: &[ElementId]) -> Vec<Target> {
    let shape = |id| Target {
        id: super::slide_id(id),
        shape: true,
    };
    let mut found: Vec<Target> = scene
        .nodes
        .iter()
        .filter(|node| elements.contains(&node.source))
        .map(|node| shape(node.id))
        .collect();
    for (connector, label) in scene.connectors.iter().zip(scene.last_id() + 1..) {
        if !elements.contains(&connector.source) {
            continue;
        }
        found.push(Target {
            id: super::slide_id(connector.id),
            shape: false,
        });
        if !connector.label.trim().is_empty() {
            found.push(shape(label));
        }
    }
    found
}

/// The main sequence of a slide: on each click its shapes appear together.
fn timing(xml: &mut Xml, clicks: &[Vec<Target>]) {
    let mut ids = 1_u32..;
    let mut next = move || ids.next().unwrap_or(u32::MAX).to_string();
    let begin = |xml: &mut Xml, delay: &str| {
        xml.start("p:stCondLst", &[])
            .empty("p:cond", &[("delay", delay)])
            .end();
    };
    xml.start("p:timing", &[]).start("p:tnLst", &[]);
    xml.start("p:par", &[]);
    xml.start(
        "p:cTn",
        &[
            ("id", &next()),
            ("dur", "indefinite"),
            ("restart", "never"),
            ("nodeType", "tmRoot"),
        ],
    );
    xml.start("p:childTnLst", &[]);
    xml.start("p:seq", &[("concurrent", "1"), ("nextAc", "seek")]);
    xml.start(
        "p:cTn",
        &[
            ("id", &next()),
            ("dur", "indefinite"),
            ("nodeType", "mainSeq"),
        ],
    );
    xml.start("p:childTnLst", &[]);
    for click in clicks {
        // The click waits, its group starts at once, and each effect of the group runs with the first.
        for delay in ["indefinite", "0"] {
            xml.start("p:par", &[]);
            xml.start("p:cTn", &[("id", &next()), ("fill", "hold")]);
            begin(xml, delay);
            xml.start("p:childTnLst", &[]);
        }
        for (i, target) in click.iter().enumerate() {
            let node = if i == 0 { "clickEffect" } else { "withEffect" };
            xml.start("p:par", &[]);
            xml.start(
                "p:cTn",
                &[
                    ("id", &next()),
                    ("presetID", "1"),
                    ("presetClass", "entr"),
                    ("presetSubtype", "0"),
                    ("fill", "hold"),
                    ("grpId", "0"),
                    ("nodeType", node),
                ],
            );
            begin(xml, "0");
            xml.start("p:childTnLst", &[]).start("p:set", &[]);
            xml.start("p:cBhvr", &[]);
            xml.start("p:cTn", &[("id", &next()), ("dur", "1"), ("fill", "hold")]);
            begin(xml, "0");
            xml.end();
            xml.start("p:tgtEl", &[])
                .empty("p:spTgt", &[("spid", &target.id.to_string())])
                .end();
            xml.start("p:attrNameLst", &[])
                .start("p:attrName", &[])
                .text("style.visibility")
                .end()
                .end();
            xml.end();
            xml.start("p:to", &[])
                .empty("p:strVal", &[("val", "visible")])
                .end();
            xml.end().end().end().end();
        }
        for _ in 0..2 {
            xml.end().end().end();
        }
    }
    xml.end().end();
    for (list, event) in [("p:prevCondLst", "onPrev"), ("p:nextCondLst", "onNext")] {
        xml.start(list, &[]);
        xml.start("p:cond", &[("evt", event), ("delay", "0")]);
        xml.start("p:tgtEl", &[]).empty("p:sldTgt", &[]).end();
        xml.end().end();
    }
    xml.end().end().end().end().end();
    let shapes: Vec<&Target> = clicks.iter().flatten().filter(|t| t.shape).collect();
    if !shapes.is_empty() {
        xml.start("p:bldLst", &[]);
        for target in shapes {
            xml.empty(
                "p:bldP",
                &[
                    ("spid", &target.id.to_string()),
                    ("grpId", "0"),
                    ("animBg", "1"),
                ],
            );
        }
        xml.end();
    }
    xml.end();
}

fn table_frame(xml: &mut Xml, table: &Table, id: u32, emu: Emu) {
    let columns = table.rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns == 0 {
        return;
    }
    let bounds = table.bounds;
    xml.start("p:graphicFrame", &[])
        .start("p:nvGraphicFramePr", &[]);
    xml.empty(
        "p:cNvPr",
        &[("id", &id.to_string()), ("name", &format!("Table {id}"))],
    );
    xml.start("p:cNvGraphicFramePr", &[])
        .empty("a:graphicFrameLocks", &[("noGrp", "1")])
        .end();
    xml.empty("p:nvPr", &[]).end();
    xml.start("p:xfrm", &[]);
    xml.empty(
        "a:off",
        &[("x", &emu.text(bounds.x)), ("y", &emu.text(bounds.y))],
    );
    xml.empty(
        "a:ext",
        &[("cx", &emu.text(bounds.w)), ("cy", &emu.text(bounds.h))],
    );
    xml.end();
    xml.start("a:graphic", &[])
        .start("a:graphicData", &[("uri", TABLE_URI)]);
    xml.start("a:tbl", &[]);
    xml.empty("a:tblPr", &[("firstRow", "1")]);
    let width = emu.text(bounds.w / columns as f32);
    xml.start("a:tblGrid", &[]);
    for _ in 0..columns {
        xml.empty("a:gridCol", &[("w", &width)]);
    }
    xml.end();
    let height = emu.text(bounds.h / table.rows.len() as f32);
    let side = emu.text(CELL_INSET);
    for row in &table.rows {
        xml.start("a:tr", &[("h", &height)]);
        for column in 0..columns {
            xml.start("a:tc", &[]).start("a:txBody", &[]);
            xml.empty("a:bodyPr", &[]).empty("a:lstStyle", &[]);
            match row.get(column) {
                Some(cell) => write_paragraph(xml, cell),
                None => {
                    xml.start("a:p", &[]).empty("a:endParaRPr", &[]).end();
                }
            }
            xml.end();
            xml.start(
                "a:tcPr",
                &[
                    ("marL", &side),
                    ("marR", &side),
                    ("marT", &side),
                    ("marB", &side),
                ],
            );
            for line in ["a:lnL", "a:lnR", "a:lnT", "a:lnB"] {
                xml.start(line, &[("w", &emu.text(1.0))]);
                solid_fill(xml, table.rule);
                xml.end();
            }
            xml.empty("a:noFill", &[]);
            xml.end().end();
        }
        xml.end();
    }
    xml.end().end().end().end();
}

fn transition(xml: &mut Xml, transition: Transition) {
    match transition {
        Transition::Cut => {
            xml.start("p:transition", &[]).empty("p:cut", &[]).end();
        }
        Transition::Fade { ms } => {
            let speed = match ms {
                0..=500 => "fast",
                501..=1000 => "med",
                _ => "slow",
            };
            xml.start("p:transition", &[("spd", speed)])
                .empty("p:fade", &[])
                .end();
        }
    }
}

fn text_box(xml: &mut Xml, text: &TextBox, id: u32, emu: Emu) {
    xml.start("p:sp", &[]).start("p:nvSpPr", &[]);
    xml.empty(
        "p:cNvPr",
        &[("id", &id.to_string()), ("name", &format!("Text {id}"))],
    );
    xml.empty("p:cNvSpPr", &[("txBox", "1")])
        .empty("p:nvPr", &[])
        .end();
    xml.start("p:spPr", &[]);
    transform(xml, text.bounds, emu, false, false);
    xml.start("a:prstGeom", &[("prst", "rect")])
        .empty("a:avLst", &[])
        .end();
    xml.empty("a:noFill", &[]);
    match text.frame {
        Some(color) => {
            xml.start("a:ln", &[("w", &emu.text(1.0))]);
            solid_fill(xml, color);
            xml.empty("a:prstDash", &[("val", "dash")]).end();
        }
        None => {
            xml.start("a:ln", &[]).empty("a:noFill", &[]).end();
        }
    }
    xml.end();
    let anchor = match text.anchor {
        Anchor::Top => "t",
        Anchor::Middle => "ctr",
        Anchor::Bottom => "b",
    };
    xml.start("p:txBody", &[]);
    xml.start(
        "a:bodyPr",
        &[
            ("wrap", "square"),
            ("lIns", "0"),
            ("tIns", "0"),
            ("rIns", "0"),
            ("bIns", "0"),
            ("rtlCol", "0"),
            ("anchor", anchor),
        ],
    );
    xml.empty("a:noAutofit", &[]).end();
    xml.empty("a:lstStyle", &[]);
    if text.paragraphs.is_empty() {
        xml.start("a:p", &[]).empty("a:endParaRPr", &[]).end();
    }
    for paragraph in &text.paragraphs {
        write_paragraph(xml, paragraph);
    }
    xml.end().end();
}

fn write_paragraph(xml: &mut Xml, paragraph: &Paragraph) {
    let align = match paragraph.align {
        Align::Start => "l",
        Align::Center => "ctr",
        Align::End => "r",
        Align::Justify => "just",
    };
    let level = paragraph.level.min(8);
    let step = (paragraph.size * EMU_PER_POINT * 1.2).round() as i64;
    let mut attributes = vec![("algn", align.to_string())];
    if paragraph.bullet.is_some() {
        attributes.push(("lvl", level.to_string()));
        attributes.push(("marL", (step * (i64::from(level) + 1)).to_string()));
        attributes.push(("indent", (-step).to_string()));
    }
    let attributes: Vec<(&str, &str)> = attributes.iter().map(|(k, v)| (*k, v.as_str())).collect();
    xml.start("a:p", &[]).start("a:pPr", &attributes);
    if paragraph.space_after > 0.0 {
        xml.start("a:spcAft", &[])
            .empty(
                "a:spcPts",
                &[("val", &num((paragraph.space_after * CENTIPOINTS).round()))],
            )
            .end();
    }
    match paragraph.bullet {
        Some(Bullet::Dash) => {
            xml.empty("a:buFont", &[("typeface", "Arial")]);
            xml.empty("a:buChar", &[("char", "–")]);
        }
        Some(Bullet::Number) => {
            xml.empty("a:buAutoNum", &[("type", "arabicPeriod")]);
        }
        None => {
            xml.empty("a:buNone", &[]);
        }
    }
    xml.end();
    let size = num((paragraph.size * CENTIPOINTS).round().max(100.0));
    for run in &paragraph.runs {
        for (i, line) in run.text.split('\n').enumerate() {
            if i > 0 {
                xml.empty("a:br", &[]);
            }
            if line.is_empty() {
                continue;
            }
            let flag = |on: bool| if on { "1" } else { "0" };
            let mut attributes = vec![
                ("sz", size.as_str()),
                ("b", flag(paragraph.bold || run.bold)),
                ("i", flag(paragraph.italic || run.italic)),
            ];
            if run.underline {
                attributes.push(("u", "sng"));
            }
            if run.strike {
                attributes.push(("strike", "sngStrike"));
            }
            xml.start("a:r", &[]).start("a:rPr", &attributes);
            solid_fill(xml, run.color.unwrap_or(paragraph.color));
            if let Some(highlight) = run.highlight {
                xml.start("a:highlight", &[])
                    .empty("a:srgbClr", &[("val", &super::hex(highlight))])
                    .end();
            }
            xml.empty("a:latin", &[("typeface", &paragraph.font)]);
            xml.end();
            xml.start("a:t", &[]).text(line).end().end();
        }
    }
    xml.empty("a:endParaRPr", &[("sz", &size)]).end();
}

/// `raster` and `vector` are the numbers of the slide's relationships to the picture and to its SVG.
fn picture_part(
    xml: &mut Xml,
    bounds: Rect,
    id: u32,
    (raster, vector): (usize, Option<usize>),
    emu: Emu,
) {
    xml.start("p:pic", &[]).start("p:nvPicPr", &[]);
    xml.empty(
        "p:cNvPr",
        &[("id", &id.to_string()), ("name", &format!("Picture {id}"))],
    );
    xml.start("p:cNvPicPr", &[])
        .empty("a:picLocks", &[("noChangeAspect", "1")])
        .end();
    xml.empty("p:nvPr", &[]).end();
    xml.start("p:blipFill", &[]);
    xml.start("a:blip", &[("r:embed", &format!("rId{raster}"))]);
    if let Some(vector) = vector {
        xml.start("a:extLst", &[]);
        xml.start("a:ext", &[("uri", SVG_EXTENSION)]);
        xml.empty(
            "asvg:svgBlip",
            &[("xmlns:asvg", NS_SVG), ("r:embed", &format!("rId{vector}"))],
        );
        xml.end().end();
    }
    xml.end();
    xml.start("a:stretch", &[]).empty("a:fillRect", &[]).end();
    xml.end();
    xml.start("p:spPr", &[]);
    transform(xml, bounds, emu, false, false);
    xml.start("a:prstGeom", &[("prst", "rect")])
        .empty("a:avLst", &[])
        .end();
    xml.end().end();
}

fn rule(xml: &mut Xml, (from, to): (Point, Point), color: Color, width: f32, id: u32, emu: Emu) {
    let Some(frame) = Rect::around(&[from, to]) else {
        return;
    };
    xml.start("p:cxnSp", &[]).start("p:nvCxnSpPr", &[]);
    xml.empty(
        "p:cNvPr",
        &[("id", &id.to_string()), ("name", &format!("Rule {id}"))],
    );
    xml.empty("p:cNvCxnSpPr", &[]).empty("p:nvPr", &[]).end();
    xml.start("p:spPr", &[]);
    transform(xml, frame, emu, to.x < from.x, to.y < from.y);
    xml.start("a:prstGeom", &[("prst", "line")])
        .empty("a:avLst", &[])
        .end();
    xml.start("a:ln", &[("w", &emu.text(width))]);
    solid_fill(xml, color);
    xml.end().end().end();
}

/// A notes page: the slide's picture above the notes text, one paragraph per line.
fn notes_part(notes: &str) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start(
        "p:notes",
        &[
            ("xmlns:a", NS_DRAWING),
            ("xmlns:r", NS_RELATIONSHIPS),
            ("xmlns:p", NS_PRESENTATION),
        ],
    );
    xml.start("p:cSld", &[]).start("p:spTree", &[]);
    tree_group(&mut xml);
    let margin = NOTES_WIDTH / 8;
    let width = NOTES_WIDTH - 2 * margin;
    let image_height = width * 9 / 16;
    let placeholders = [
        (2, "Slide Image", "sldImg", margin, image_height),
        (
            3,
            "Notes",
            "body",
            margin + image_height + margin / 2,
            NOTES_HEIGHT - image_height - 3 * margin,
        ),
    ];
    for (id, name, kind, top, height) in placeholders {
        xml.start("p:sp", &[]).start("p:nvSpPr", &[]);
        xml.empty("p:cNvPr", &[("id", &id.to_string()), ("name", name)]);
        xml.start("p:cNvSpPr", &[])
            .empty("a:spLocks", &[("noGrp", "1")])
            .end();
        let index = if kind == "body" { "1" } else { "0" };
        xml.start("p:nvPr", &[])
            .empty("p:ph", &[("type", kind), ("idx", index)])
            .end();
        xml.end();
        xml.start("p:spPr", &[]).start("a:xfrm", &[]);
        xml.empty(
            "a:off",
            &[("x", &margin.to_string()), ("y", &top.to_string())],
        );
        xml.empty(
            "a:ext",
            &[("cx", &width.to_string()), ("cy", &height.to_string())],
        );
        xml.end();
        xml.start("a:prstGeom", &[("prst", "rect")])
            .empty("a:avLst", &[])
            .end();
        xml.end();
        if kind == "body" {
            xml.start("p:txBody", &[]);
            xml.empty("a:bodyPr", &[]).empty("a:lstStyle", &[]);
            for line in notes.lines() {
                xml.start("a:p", &[]);
                if !line.is_empty() {
                    xml.start("a:r", &[])
                        .empty("a:rPr", &[("sz", "1200")])
                        .start("a:t", &[])
                        .text(line)
                        .end()
                        .end();
                }
                xml.end();
            }
            xml.end();
        }
        xml.end();
    }
    xml.end().end();
    xml.start("p:clrMapOvr", &[])
        .empty("a:masterClrMapping", &[])
        .end();
    xml.finish()
}

const NOTES_MASTER: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:notesMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/></p:notesMaster>"#;
