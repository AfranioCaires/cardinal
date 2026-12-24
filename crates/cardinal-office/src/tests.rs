use std::collections::HashMap;

use cardinal_core::{Diagram, DiagramKind, ElementId, ElementKind, Line, LineEnd, Rect};
use cardinal_readers::zip;
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

use crate::docx::{Document, Line as RunningLine, Page, Part, Run, Running, Theme, Words};
use crate::pptx::{Deck, DeckSlide, Item, Paragraph, Table};
use crate::{write_docx, write_pptx, write_pptx_deck, write_pptx_slides, write_vsdx, Scene};

/// Every part of a package as `(name, text)`.
fn parts(package: &[u8]) -> Vec<(String, String)> {
    zip::entries(package)
        .iter()
        .map(|entry| {
            let data = zip::extract(package, entry).expect("the entry inflates");
            (
                entry.name.clone(),
                String::from_utf8(data).expect("parts are UTF-8"),
            )
        })
        .collect()
}

fn part(package: &[u8], name: &str) -> String {
    parts(package)
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no part {name}"))
        .1
}

/// The attributes of every element called `tag`.
fn elements(xml: &str, tag: &str) -> Vec<HashMap<String, String>> {
    let mut reader = Reader::from_str(xml);
    let mut found = Vec::new();
    loop {
        match reader.read_event().expect("the part is well formed") {
            Event::Start(e) | Event::Empty(e) if e.name().as_ref() == tag => {
                found.push(
                    e.attributes()
                        .map(|a| a.expect("attribute"))
                        .map(|a| {
                            (
                                a.key.as_ref().to_string(),
                                a.normalized_value(XmlVersion::Implicit1_0)
                                    .expect("value")
                                    .into_owned(),
                            )
                        })
                        .collect(),
                );
            }
            Event::Eof => return found,
            _ => {}
        }
    }
}

/// The text content of every element called `tag`, with entity references resolved.
fn texts(xml: &str, tag: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    let mut found = Vec::new();
    let mut current: Option<String> = None;
    loop {
        match reader.read_event().expect("the part is well formed") {
            Event::Start(e) if e.name().as_ref() == tag => current = Some(String::new()),
            Event::Text(t) => {
                if let Some(text) = current.as_mut() {
                    text.push_str(&t.xml_content(XmlVersion::Implicit1_0));
                }
            }
            Event::GeneralRef(reference) => {
                let name = reference.as_ref().to_string();
                let resolved = quick_xml::escape::resolve_predefined_entity(&name);
                if let (Some(text), Some(resolved)) = (current.as_mut(), resolved) {
                    text.push_str(resolved);
                }
            }
            Event::End(e) if e.name().as_ref() == tag => found.extend(current.take()),
            Event::Eof => return found,
            _ => {}
        }
    }
}

/// Two boxes with a line from the first to the second.
fn two_boxes(first: &str, second: &str) -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "test");
    let a = diagram.add(
        ElementKind::Entity,
        Rect::new(100.0, 50.0, 192.0, 96.0),
        first,
    );
    let b = diagram.add(
        ElementKind::Entity,
        Rect::new(400.0, 250.0, 192.0, 96.0),
        second,
    );
    link(&mut diagram, a, b);
    diagram
}

fn link(diagram: &mut Diagram, from: ElementId, to: ElementId) {
    let line = Line {
        a: LineEnd {
            element: Some(from),
            ..LineEnd::default()
        },
        line_end: LineEnd {
            element: Some(to),
            arrow: true,
            ..LineEnd::default()
        },
        ..Line::default()
    };
    diagram.add(ElementKind::Line(line), Rect::default(), "");
}

fn flowchart() -> Diagram {
    cardinal_interop::parse_mermaid(
        "flowchart TD\n  A[Start] --> B(Rounded)\n  B --> C{Choice}\n  C --> D((Done))\n",
    )
    .expect("the flowchart parses")
}

#[test]
fn a_pptx_package_has_every_required_part() {
    let names: Vec<String> = parts(&write_pptx(&two_boxes("A", "B")))
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    for required in [
        "[Content_Types].xml",
        "_rels/.rels",
        "ppt/presentation.xml",
        "ppt/_rels/presentation.xml.rels",
        "ppt/slides/slide1.xml",
        "ppt/slides/_rels/slide1.xml.rels",
        "ppt/slideLayouts/slideLayout1.xml",
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/theme/theme1.xml",
        "docProps/core.xml",
    ] {
        assert!(names.iter().any(|n| n == required), "missing {required}");
    }
    assert_eq!(
        names.first().map(String::as_str),
        Some("[Content_Types].xml")
    );
}

#[test]
fn a_vsdx_package_has_every_required_part() {
    let names: Vec<String> = parts(&write_vsdx(&two_boxes("A", "B")))
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    for required in [
        "[Content_Types].xml",
        "_rels/.rels",
        "docProps/core.xml",
        "docProps/app.xml",
        "visio/document.xml",
        "visio/_rels/document.xml.rels",
        "visio/pages/pages.xml",
        "visio/pages/_rels/pages.xml.rels",
        "visio/pages/page1.xml",
    ] {
        assert!(names.iter().any(|n| n == required), "missing {required}");
    }
}

#[test]
fn every_xml_part_of_both_packages_parses() {
    let diagram = flowchart();
    for package in [write_pptx(&diagram), write_vsdx(&diagram)] {
        for (name, text) in parts(&package) {
            let mut reader = Reader::from_str(&text);
            loop {
                match reader.read_event() {
                    Ok(Event::Eof) => break,
                    Ok(_) => {}
                    Err(error) => panic!("{name}: {error}"),
                }
            }
        }
    }
}

#[test]
fn a_pptx_shape_converts_its_pixel_position_to_emu() {
    let slide = part(&write_pptx(&two_boxes("A", "B")), "ppt/slides/slide1.xml");
    let offsets = elements(&slide, "a:off");
    // The drawing starts one 24 pixel margin from the corner, and a pixel is 9525 EMU.
    let second = offsets
        .iter()
        .find(|o| o["x"] == "3086100")
        .expect("the second box is at 324 px");
    assert_eq!(second["y"], "2133600");
}

#[test]
fn a_pptx_slide_is_as_large_as_the_drawing() {
    let presentation = part(&write_pptx(&two_boxes("A", "B")), "ppt/presentation.xml");
    let size = &elements(&presentation, "p:sldSz")[0];
    assert_eq!(size["cx"], (540 * 9525).to_string());
    assert_eq!(size["cy"], (344 * 9525).to_string());
}

#[test]
fn a_vsdx_shape_converts_its_position_to_inches_with_y_pointing_up() {
    let page = part(&write_vsdx(&two_boxes("A", "B")), "visio/pages/page1.xml");
    let shape = page.split("<Shape ").nth(2).expect("the second shape");
    assert!(shape.contains(r#"<Cell N="PinX" V="4.375"/>"#), "{shape}");
    assert!(shape.contains(r#"<Cell N="PinY" V="0.75"/>"#), "{shape}");
    let pages = part(&write_vsdx(&two_boxes("A", "B")), "visio/pages/pages.xml");
    assert!(
        pages.contains(r#"<Cell N="PageHeight" V="3.583333"/>"#),
        "{pages}"
    );
}

#[test]
fn a_pptx_connector_is_glued_to_both_shapes() {
    let slide = part(&write_pptx(&two_boxes("A", "B")), "ppt/slides/slide1.xml");
    let start = &elements(&slide, "a:stCxn")[0];
    let end = &elements(&slide, "a:endCxn")[0];
    let shapes = elements(&slide, "p:cNvPr");
    let named =
        |name: &str| shapes.iter().find(|s| s["name"] == name).expect("shape")["id"].clone();
    assert_eq!(start["id"], named("Shape 2"));
    assert_eq!(end["id"], named("Shape 3"));
    assert_eq!(elements(&slide, "a:tailEnd").len(), 1);
    assert!(elements(&slide, "a:headEnd").is_empty());
}

#[test]
fn a_vsdx_connector_is_glued_to_both_shapes() {
    let page = part(&write_vsdx(&two_boxes("A", "B")), "visio/pages/page1.xml");
    let connects = elements(&page, "Connect");
    assert_eq!(connects.len(), 2);
    assert_eq!(connects[0]["FromSheet"], "3");
    assert_eq!(connects[0]["FromCell"], "BeginX");
    assert_eq!(connects[0]["ToSheet"], "1");
    assert_eq!(connects[1]["FromCell"], "EndX");
    assert_eq!(connects[1]["ToSheet"], "2");
    assert!(page.contains(r#"<Cell N="EndArrow" V="1"/>"#));
    assert!(!page.contains(r#"N="BeginArrow""#));
}

#[test]
fn text_is_escaped_in_both_formats() {
    let diagram = two_boxes("R&D <\"core\">", "B");
    let slide = part(&write_pptx(&diagram), "ppt/slides/slide1.xml");
    let page = part(&write_vsdx(&diagram), "visio/pages/page1.xml");
    assert!(slide.contains("R&amp;D &lt;"));
    assert!(page.contains("R&amp;D &lt;"));
    assert_eq!(texts(&slide, "a:t")[0], "R&D <\"core\">");
    assert_eq!(texts(&page, "Text")[0], "R&D <\"core\">");
}

#[test]
fn characters_xml_forbids_are_dropped_from_text() {
    let page = part(
        &write_vsdx(&two_boxes("a\u{1}b", "B")),
        "visio/pages/page1.xml",
    );
    assert_eq!(texts(&page, "Text")[0], "ab");
}

#[test]
fn flowchart_shapes_map_to_the_closest_preset() {
    let slide = part(&write_pptx(&flowchart()), "ppt/slides/slide1.xml");
    let presets: Vec<String> = elements(&slide, "a:prstGeom")
        .into_iter()
        .map(|g| g["prst"].clone())
        .collect();
    for wanted in ["rect", "roundRect", "diamond", "ellipse"] {
        assert!(
            presets.iter().any(|p| p == wanted),
            "{wanted} in {presets:?}"
        );
    }
}

#[test]
fn a_container_is_written_behind_its_members() {
    let mut diagram = Diagram::new(DiagramKind::Free, "test");
    diagram.add(
        ElementKind::Entity,
        Rect::new(20.0, 20.0, 80.0, 40.0),
        "member",
    );
    let frame = diagram.add(
        ElementKind::Entity,
        Rect::new(0.0, 0.0, 200.0, 200.0),
        "frame",
    );
    if let Some(element) = diagram.get_mut(frame) {
        element.container = true;
    }
    let scene = Scene::of(&diagram);
    let order: Vec<&str> = scene.nodes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(order, ["frame", "member"]);
}

#[test]
fn a_label_on_a_line_becomes_a_text_box_in_pptx_and_the_text_of_the_connector_in_vsdx() {
    let mut diagram = two_boxes("A", "B");
    if let Some(line) = diagram.elements.iter_mut().find(|e| e.kind.is_line()) {
        line.text = "orders".into();
    }
    let slide = part(&write_pptx(&diagram), "ppt/slides/slide1.xml");
    let page = part(&write_vsdx(&diagram), "visio/pages/page1.xml");
    assert_eq!(texts(&slide, "a:t"), ["A", "B", "orders"]);
    assert_eq!(texts(&page, "Text"), ["A", "B", "orders"]);
}

#[test]
fn a_route_with_bends_is_written_as_a_custom_geometry() {
    let mut diagram = two_boxes("A", "B");
    if let Some(line) = diagram.elements.iter_mut().find(|e| e.kind.is_line()) {
        if let Some(line) = line.line_mut() {
            line.path = cardinal_core::LinePath::Orthogonal;
        }
    }
    let slide = part(&write_pptx(&diagram), "ppt/slides/slide1.xml");
    assert_eq!(elements(&slide, "a:custGeom").len(), 1);
}

#[test]
fn one_slide_is_written_for_every_scene() {
    let scenes = [Scene::of(&flowchart()), Scene::of(&two_boxes("A", "B"))];
    let package = write_pptx_slides(&scenes);
    let names: Vec<String> = parts(&package).into_iter().map(|(n, _)| n).collect();
    assert!(names.iter().any(|n| n == "ppt/slides/slide2.xml"));
    let presentation = part(&package, "ppt/presentation.xml");
    assert_eq!(elements(&presentation, "p:sldId").len(), 2);
}

#[test]
fn a_huge_drawing_is_scaled_down_to_fit_the_largest_slide() {
    let mut diagram = Diagram::new(DiagramKind::Free, "test");
    diagram.add(
        ElementKind::Entity,
        Rect::new(0.0, 0.0, 20_000.0, 100.0),
        "wide",
    );
    let presentation = part(&write_pptx(&diagram), "ppt/presentation.xml");
    let size = &elements(&presentation, "p:sldSz")[0];
    let width: i64 = size["cx"].parse().expect("a number");
    assert!(width <= 51_206_400, "{width}");
}

#[test]
fn an_image_is_sized_from_its_png_or_jpeg_header() {
    use crate::docx::{Image, ImageFormat};
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(30_u32.to_be_bytes());
    png.extend(20_u32.to_be_bytes());
    let image = Image::from_bytes(png).expect("a PNG header");
    assert_eq!(
        (image.format, image.width, image.height),
        (ImageFormat::Png, 30, 20)
    );
    let jpeg = vec![
        0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC0, 0, 11, 8, 0, 20, 0, 30, 1, 0, 0, 0,
    ];
    let image = Image::from_bytes(jpeg).expect("a JPEG header");
    assert_eq!(
        (image.format, image.width, image.height),
        (ImageFormat::Jpeg, 30, 20)
    );
}

#[test]
fn bytes_that_are_not_a_png_or_jpeg_are_no_image() {
    use crate::docx::Image;
    assert!(Image::from_bytes(b"<svg/>".to_vec()).is_none());
    assert!(Image::from_bytes(b"\x89PNG\r\n\x1a\n".to_vec()).is_none());
    assert!(Image::from_bytes(vec![0xFF, 0xD8, 0xFF]).is_none());
}

fn labelled() -> Diagram {
    let mut diagram = two_boxes("A", "B");
    if let Some(line) = diagram.elements.iter_mut().find(|e| e.kind.is_line()) {
        line.text = "orders".into();
    }
    diagram
}

#[test]
fn a_pptx_line_label_stays_on_one_line_over_a_white_fill() {
    let slide = part(&write_pptx(&labelled()), "ppt/slides/slide1.xml");
    let wraps: Vec<String> = elements(&slide, "a:bodyPr")
        .iter()
        .map(|b| b["wrap"].clone())
        .collect();
    assert_eq!(wraps, ["square", "square", "none"]);
    let label = slide.rsplit("<p:sp>").next().expect("the label is last");
    assert!(label.contains("<a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>"));
}

#[test]
fn a_vsdx_line_label_is_a_text_box_filled_with_the_page_color() {
    let page = part(&write_vsdx(&labelled()), "visio/pages/page1.xml");
    let fills: Vec<String> = elements(&page, "Cell")
        .iter()
        .filter(|c| c["N"] == "FillForegnd")
        .map(|c| c["V"].clone())
        .collect();
    assert_eq!(fills.len(), 3);
    assert_eq!(fills.last().map(String::as_str), Some("#FFFFFF"));
    assert_eq!(texts(&page, "Text"), ["A", "B", "orders"]);
}

#[test]
fn a_pptx_diamond_lets_its_text_use_the_whole_box() {
    let diagram = flowchart();
    let slide = part(&write_pptx(&diagram), "ppt/slides/slide1.xml");
    assert!(elements(&slide, "a:bodyPr")
        .iter()
        .any(|b| b["lIns"].starts_with('-')));
}

#[test]
fn a_connector_leaves_a_parallelogram_on_its_slanted_edge() {
    let diagram = cardinal_interop::parse_mermaid(
        "flowchart LR
  A[/Ship/] --> B[Done]
",
    )
    .expect("the flowchart parses");
    let scene = Scene::of(&diagram);
    let ship = &scene.nodes[0];
    let start = scene.connectors[0].points[0];
    let slant = ship.bounds.x + 0.875 * ship.bounds.w;
    assert!((start.x - slant).abs() < 0.5, "{} vs {slant}", start.x);
}

#[test]
fn the_font_table_gives_every_font_a_family_so_substitutes_are_not_serif() {
    let ink = cardinal_core::Color(0, 0, 0, 255);
    let theme = Theme {
        body_font: "Inter".into(),
        heading_font: "Fraunces".into(),
        display_font: "Inter".into(),
        mono_font: "JetBrains Mono".into(),
        body_size: 11.0,
        small_size: 9.0,
        heading_sizes: [20.0, 16.0, 13.0],
        title_size: 28.0,
        leading: 0.4,
        ink,
        muted: ink,
        rule: ink,
        fill: ink,
        hairline: 0.5,
    };
    let page = Page {
        width: 210.0,
        height: 297.0,
        margin_top: 20.0,
        margin_bottom: 20.0,
        margin_left: 20.0,
        margin_right: 20.0,
    };
    let bytes = write_docx(&Document {
        title: String::new(),
        theme,
        page,
        running: Default::default(),
        blocks: Vec::new(),
    });
    let table = part(&bytes, "word/fontTable.xml");
    let families: Vec<String> = elements(&table, "w:family")
        .iter()
        .map(|f| f["w:val"].clone())
        .collect();
    assert_eq!(families, ["swiss", "roman", "modern"]);
    assert_eq!(elements(&table, "w:pitch")[2]["w:val"], "fixed");
}

fn plain_document(running: Running) -> Vec<u8> {
    let ink = cardinal_core::Color(0, 0, 0, 255);
    write_docx(&Document {
        title: String::new(),
        theme: Theme {
            body_font: "Inter".into(),
            heading_font: "Inter".into(),
            display_font: "Inter".into(),
            mono_font: "JetBrains Mono".into(),
            body_size: 11.0,
            small_size: 9.0,
            heading_sizes: [20.0, 16.0, 13.0],
            title_size: 28.0,
            leading: 0.4,
            ink,
            muted: ink,
            rule: ink,
            fill: ink,
            hairline: 0.5,
        },
        page: Page {
            width: 210.0,
            height: 297.0,
            margin_top: 20.0,
            margin_bottom: 20.0,
            margin_left: 20.0,
            margin_right: 20.0,
        },
        running,
        blocks: Vec::new(),
    })
}

fn line(parts: Vec<Part>, first_page: bool) -> RunningLine {
    RunningLine {
        parts,
        align: cardinal_core::paper::Align::Start,
        font: "Inter".into(),
        italic: false,
        color: cardinal_core::Color(0, 0, 0, 255),
        rule: None,
        first_page,
    }
}

#[test]
fn a_docx_header_and_footer_are_parts_the_section_refers_to_after_the_cover() {
    let package = plain_document(Running {
        header: Some(line(
            vec![
                Part::Text(Words::plain("TITLE")),
                Part::Tab,
                Part::Date {
                    format: "dd/MM/yyyy".into(),
                },
            ],
            false,
        )),
        footer: Some(line(
            vec![Part::Page { padded: true }, Part::Pages { padded: false }],
            false,
        )),
    });
    let header = part(&package, "word/header1.xml");
    assert_eq!(texts(&header, "w:t")[0], "TITLE");
    assert_eq!(texts(&header, "w:instrText"), [" DATE \\@ \"dd/MM/yyyy\" "]);
    let footer = part(&package, "word/footer1.xml");
    let fields = texts(&footer, "w:instrText");
    assert_eq!(fields, [" PAGE \\# \"00\" ", " NUMPAGES "]);
    let document = part(&package, "word/document.xml");
    let relationships = elements(
        &part(&package, "word/_rels/document.xml.rels"),
        "Relationship",
    );
    let types = part(&package, "[Content_Types].xml");
    for (reference, target) in [
        ("w:headerReference", "header1.xml"),
        ("w:footerReference", "footer1.xml"),
    ] {
        let id = &elements(&document, reference)[0]["r:id"];
        let found = relationships.iter().find(|r| &r["Id"] == id);
        assert_eq!(found.map(|r| r["Target"].as_str()), Some(target));
        assert!(types.contains(&format!("/word/{target}")));
    }
    assert_eq!(elements(&document, "w:titlePg").len(), 1);
}

#[test]
fn a_docx_line_the_first_page_repeats_gets_a_part_of_its_own_beside_one_it_leaves_out() {
    let package = plain_document(Running {
        header: Some(line(Vec::new(), false)),
        footer: Some(line(vec![Part::Page { padded: false }], true)),
    });
    let document = part(&package, "word/document.xml");
    let footers = elements(&document, "w:footerReference");
    assert_eq!(footers.len(), 2);
    assert_eq!(footers[1]["w:type"], "first");
    assert_eq!(elements(&document, "w:headerReference").len(), 1);
    assert_eq!(
        texts(&part(&package, "word/footer2.xml"), "w:instrText"),
        [" PAGE "]
    );
}

#[test]
fn a_docx_first_page_like_the_others_has_no_title_page() {
    let package = plain_document(Running {
        header: Some(line(Vec::new(), true)),
        footer: None,
    });
    let document = part(&package, "word/document.xml");
    assert!(elements(&document, "w:titlePg").is_empty());
    assert_eq!(elements(&document, "w:headerReference").len(), 1);
}

#[test]
fn a_docx_without_running_texts_has_no_header_parts() {
    let package = plain_document(Running::default());
    let names: Vec<String> = parts(&package).into_iter().map(|(n, _)| n).collect();
    assert!(!names
        .iter()
        .any(|n| n.starts_with("word/header") || n.starts_with("word/footer")));
    let document = part(&package, "word/document.xml");
    assert!(elements(&document, "w:titlePg").is_empty());
}

fn deck_slide(items: Vec<Item>) -> String {
    let package = write_pptx_deck(&Deck {
        title: String::new(),
        width: 960.0,
        height: 540.0,
        background: cardinal_core::Color(255, 255, 255, 255),
        slides: vec![DeckSlide {
            items,
            ..DeckSlide::default()
        }],
    });
    part(&package, "ppt/slides/slide1.xml")
}

#[test]
fn a_deck_table_is_a_table_frame_with_its_rows_and_columns() {
    let cell = |text: &str| Paragraph {
        runs: vec![Run::plain(text)],
        font: "Inter".into(),
        size: 18.0,
        color: cardinal_core::Color(0, 0, 0, 255),
        bold: false,
        italic: false,
        align: cardinal_core::paper::Align::Start,
        bullet: None,
        level: 0,
        space_after: 0.0,
    };
    let slide = deck_slide(vec![Item::Table(Table {
        bounds: Rect::new(0.0, 0.0, 600.0, 150.0),
        rows: vec![
            vec![cell("a"), cell("b")],
            vec![cell("c"), cell("d")],
            vec![cell("e")],
        ],
        rule: cardinal_core::Color(0, 0, 0, 255),
    })]);
    assert_eq!(slide.matches("<a:tbl>").count(), 1);
    assert_eq!(elements(&slide, "a:gridCol").len(), 2);
    assert_eq!(elements(&slide, "a:tr").len(), 3);
    assert_eq!(slide.matches("<a:tc>").count(), 6);
    assert_eq!(texts(&slide, "a:t"), ["a", "b", "c", "d", "e"]);
}

#[test]
fn deck_builds_appear_on_one_click_each() {
    let diagram = labelled();
    let ids: Vec<ElementId> = diagram.elements.iter().map(|e| e.id).collect();
    let slide = deck_slide(vec![Item::Shapes {
        scene: Scene::of(&diagram),
        builds: vec![vec![ids[1]], vec![ids[2]]],
    }]);
    let effects: Vec<_> = elements(&slide, "p:cTn")
        .into_iter()
        .filter(|c| c.get("nodeType").is_some_and(|t| t == "clickEffect"))
        .collect();
    assert_eq!(effects.len(), 2);
    let targets: Vec<String> = elements(&slide, "p:spTgt")
        .iter()
        .map(|t| t["spid"].clone())
        .collect();
    // The second box, then the line and its label.
    assert_eq!(targets.len(), 3);
    let shapes: Vec<String> = elements(&slide, "p:cNvPr")
        .iter()
        .map(|s| s["id"].clone())
        .collect();
    assert!(targets.iter().all(|id| shapes.contains(id)), "{targets:?}");
    assert_eq!(elements(&slide, "p:bldP").len(), 2);
    let mut seen: Vec<String> = elements(&slide, "p:cTn")
        .iter()
        .map(|c| c["id"].clone())
        .collect();
    let all = seen.len();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), all);
}
