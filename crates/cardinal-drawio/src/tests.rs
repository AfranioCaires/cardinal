use cardinal_core::{Diagram, Element, ElementKind, Line, Marker, Point, Rect};

use crate::{keys, looks_like_drawio, read, write, Page};

/// Round trips through the writer and edits made in Cardinal.
mod roundtrip;

/// Wraps cell XML in a page with the two standard root cells.
fn model(cells: &str) -> String {
    format!(
        r#"<mxGraphModel dx="800" dy="600" grid="1"><root><mxCell id="0" /><mxCell id="1" parent="0" />{cells}</root></mxGraphModel>"#
    )
}

fn file(cells: &str) -> String {
    format!(
        r#"<mxfile host="test"><diagram id="page-a" name="First">{}</diagram></mxfile>"#,
        model(cells)
    )
}

fn one_page(xml: &str) -> Page {
    let mut pages = read(xml).expect("fixture should parse");
    assert_eq!(pages.len(), 1);
    pages.remove(0)
}

fn by_id<'a>(diagram: &'a Diagram, drawio_id: &str) -> &'a Element {
    diagram
        .elements
        .iter()
        .find(|e| e.extra.get(keys::ID).map(String::as_str) == Some(drawio_id))
        .unwrap_or_else(|| panic!("no element with draw.io id {drawio_id}"))
}

fn shape_of(element: &Element) -> &str {
    match &element.kind {
        ElementKind::Shape { shape } => shape,
        other => panic!("not a shape: {other:?}"),
    }
}

fn line_of(element: &Element) -> &Line {
    element.line().expect("element should be a line")
}

const BOXES: &str = r#"
<mxCell id="box" value="Box" style="rounded=0;whiteSpace=wrap;html=1;fillColor=#dae8fc;strokeColor=#6c8ebf;shadow=1;glass=1;" vertex="1" parent="1">
  <mxGeometry x="40" y="60" width="120" height="60" as="geometry" />
</mxCell>
<mxCell id="oval" value="Oval" style="ellipse;whiteSpace=wrap;html=1;sketch=1;" vertex="1" parent="1">
  <mxGeometry x="300" y="60" width="80" height="80" as="geometry" />
</mxCell>
"#;

#[test]
fn reads_shapes_from_an_uncompressed_file() {
    let page = one_page(&file(BOXES));
    assert_eq!(page.name, "First");
    assert_eq!(page.diagram.kind, cardinal_core::DiagramKind::Free);
    assert_eq!(page.diagram.elements.len(), 2);
    let element = by_id(&page.diagram, "box");
    assert_eq!(shape_of(element), "free_rectangle");
    assert_eq!(element.bounds, Rect::new(40.0, 60.0, 120.0, 60.0));
    assert_eq!(element.text, "Box");
    assert_eq!(
        element.style.fill,
        Some(cardinal_core::Color(0xda, 0xe8, 0xfc, 255))
    );
    assert_eq!(shape_of(by_id(&page.diagram, "oval")), "free_circle");
    assert_eq!(
        page.diagram.extra.get(keys::PAGE_ID).map(String::as_str),
        Some("page-a")
    );
    assert!(page.warnings.is_empty(), "{:?}", page.warnings);
}

#[test]
fn decodes_compressed_pages() {
    let compressed = crate::decode::compress(&model(BOXES));
    let xml = format!(
        r#"<mxfile><diagram id="z" name="Packed">{compressed}</diagram><diagram name="Plain">{}</diagram></mxfile>"#,
        model("")
    );
    let pages = read(&xml).unwrap();
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].name, "Packed");
    assert_eq!(pages[0].diagram.elements.len(), 2);
    assert_eq!(by_id(&pages[0].diagram, "oval").bounds.x, 300.0);
    assert_eq!(pages[1].name, "Plain");
    assert!(pages[1].diagram.elements.is_empty());
}

#[test]
fn reports_corrupt_compressed_pages() {
    let err = read(r#"<mxfile><diagram name="Bad">not base64 at all!</diagram></mxfile>"#);
    assert!(matches!(err, Err(crate::Error::Compressed { .. })));
    assert!(matches!(read("<svg/>"), Err(crate::Error::NotDrawio(_))));
}

#[test]
fn reads_clipboard_content_plain_and_url_encoded() {
    let plain = model(BOXES);
    let encoded: String = plain
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    assert!(looks_like_drawio(&plain));
    assert!(looks_like_drawio(encoded.as_bytes()));
    assert!(looks_like_drawio(file("")));
    assert!(!looks_like_drawio("<svg></svg>"));
    for input in [plain, encoded] {
        let page = one_page(&input);
        assert_eq!(page.diagram.elements.len(), 2);
        assert_eq!(by_id(&page.diagram, "box").text, "Box");
    }
}

#[test]
fn nested_geometry_becomes_absolute_and_holders_own_their_cells() {
    let cells = r#"
<mxCell id="lane" value="Lane" style="swimlane;startSize=20;" vertex="1" parent="1">
  <mxGeometry x="100" y="100" width="400" height="300" as="geometry" />
</mxCell>
<mxCell id="grp" value="" style="group" vertex="1" connectable="0" parent="lane">
  <mxGeometry x="50" y="40" width="200" height="100" as="geometry" />
</mxCell>
<mxCell id="inner" value="Inner" style="rounded=1;" vertex="1" parent="grp">
  <mxGeometry x="10" y="20" width="60" height="30" as="geometry" />
</mxCell>
<mxCell id="direct" value="Direct" style="" vertex="1" parent="lane">
  <mxGeometry x="5" y="25" width="60" height="30" as="geometry" />
</mxCell>"#;
    let page = one_page(&file(cells));
    let diagram = &page.diagram;
    assert_eq!(diagram.elements.len(), 4);
    let (lane, grp) = (by_id(diagram, "lane"), by_id(diagram, "grp"));
    assert_eq!(shape_of(lane), "free_container");
    assert!(lane.container);
    assert!(matches!(grp.kind, cardinal_core::ElementKind::Group));
    assert_eq!(grp.owner, Some(lane.id));
    assert_eq!(grp.bounds, Rect::new(150.0, 140.0, 200.0, 100.0));
    assert_eq!(by_id(diagram, "inner").owner, Some(grp.id));
    assert_eq!(by_id(diagram, "direct").owner, Some(lane.id));
    let inner = by_id(diagram, "inner");
    assert_eq!(inner.bounds, Rect::new(160.0, 160.0, 60.0, 30.0));
    assert_eq!(shape_of(inner), "free_rounded_rectangle");
    assert_eq!(
        inner.extra.get(keys::PARENT).map(String::as_str),
        Some("grp")
    );
    assert_eq!(
        by_id(diagram, "direct").bounds,
        Rect::new(105.0, 125.0, 60.0, 30.0)
    );
    assert!(!diagram.extra.contains_key(keys::STRUCTURAL));
    let again = one_page(&write(&[("Page", diagram)])).diagram;
    let holding = |d: &Diagram| -> Vec<_> {
        d.elements
            .iter()
            .map(|e| (e.id, e.owner, e.container, e.bounds))
            .collect()
    };
    assert_eq!(holding(&again), holding(diagram));
}

#[test]
fn html_labels_become_plain_text() {
    let cells = r#"
<mxCell id="a" value="Hello&lt;br&gt;World &amp;amp; &lt;b&gt;more&lt;/b&gt;" style="html=1;" vertex="1" parent="1">
  <mxGeometry width="100" height="40" as="geometry" />
</mxCell>
<mxCell id="b" value="&lt;div&gt;first&lt;/div&gt;&lt;div&gt;second&amp;nbsp;line&lt;/div&gt;" style="text;html=1;" vertex="1" parent="1">
  <mxGeometry width="100" height="40" as="geometry" />
</mxCell>
<mxCell id="c" value="a &lt; b" style="rounded=0;" vertex="1" parent="1">
  <mxGeometry width="100" height="40" as="geometry" />
</mxCell>"#;
    let page = one_page(&file(cells));
    let rich = by_id(&page.diagram, "a");
    assert_eq!(rich.text, "Hello\nWorld & more");
    assert!(rich.extra[keys::VALUE_HTML].contains("<b>more</b>"));
    let divs = by_id(&page.diagram, "b");
    assert_eq!(divs.text, "first\nsecond line");
    assert_eq!(shape_of(divs), "free_text");
    let plain = by_id(&page.diagram, "c");
    assert_eq!(
        plain.text, "a < b",
        "without html=1 the value is plain text"
    );
    assert!(!plain.extra.contains_key(keys::VALUE_HTML));
}

const EDGES: &str = r#"
<mxCell id="lane" value="" style="swimlane;" vertex="1" parent="1">
  <mxGeometry x="100" y="50" width="600" height="400" as="geometry" />
</mxCell>
<mxCell id="s" value="Source" style="rounded=0;" vertex="1" parent="lane">
  <mxGeometry x="20" y="40" width="100" height="40" as="geometry" />
</mxCell>
<mxCell id="t" value="Target" style="rounded=0;" vertex="1" parent="1">
  <mxGeometry x="500" y="300" width="100" height="40" as="geometry" />
</mxCell>
<mxCell id="e1" value="uses" style="edgeStyle=orthogonalEdgeStyle;endArrow=block;endFill=0;startArrow=diamond;dashed=1;strokeWidth=2;jumpStyle=arc;" edge="1" parent="lane" source="s" target="t">
  <mxGeometry relative="1" as="geometry">
    <Array as="points"><mxPoint x="300" y="60" /><mxPoint x="300" y="270" /></Array>
  </mxGeometry>
</mxCell>
<mxCell id="e1-src" value="1" style="edgeLabel;html=1;" vertex="1" connectable="0" parent="e1">
  <mxGeometry x="-0.9" relative="1" as="geometry"><mxPoint as="offset" /></mxGeometry>
</mxCell>
<mxCell id="e1-dst" value="0..*" style="edgeLabel;html=1;" vertex="1" connectable="0" parent="e1">
  <mxGeometry x="0.9" relative="1" as="geometry"><mxPoint as="offset" /></mxGeometry>
</mxCell>
<mxCell id="e2" value="" style="endArrow=open;html=1;" edge="1" parent="1">
  <mxGeometry relative="1" as="geometry">
    <mxPoint x="10" y="500" as="sourcePoint" />
    <mxPoint x="210" y="500" as="targetPoint" />
  </mxGeometry>
</mxCell>
<mxCell id="e3" value="" style="endArrow=none;html=1;" edge="1" parent="1" source="s" target="t">
  <mxGeometry relative="1" as="geometry" />
</mxCell>"#;

#[test]
fn edges_keep_ends_waypoints_arrows_and_labels() {
    let page = one_page(&file(EDGES));
    let diagram = &page.diagram;
    assert_eq!(
        diagram.elements.len(),
        6,
        "edge labels are folded into their line"
    );
    let (source, target) = (by_id(diagram, "s").id, by_id(diagram, "t").id);

    let e1 = by_id(diagram, "e1");
    let line = line_of(e1);
    assert_eq!(
        (line.a.element, line.line_end.element),
        (Some(source), Some(target))
    );
    assert_eq!(line.line_end.marker, Marker::Triangle);
    assert_eq!(line.a.marker, Marker::FilledDiamond);
    assert!(!line.a.arrow && !line.line_end.arrow);
    assert!(line.dashed);
    assert_eq!(line.width, 2.0);
    assert!(!line.smart, "waypoints pin the route");
    // Waypoints are relative to the lane at (100, 50); the ends start at the shape centres.
    assert_eq!(
        line.points,
        vec![
            Point::new(170.0, 110.0),
            Point::new(400.0, 110.0),
            Point::new(400.0, 320.0),
            Point::new(550.0, 320.0),
        ]
    );
    assert_eq!(e1.text, "uses");
    assert_eq!(
        (line.a.label.as_str(), line.line_end.label.as_str()),
        ("1", "0..*")
    );

    let l2 = line_of(by_id(diagram, "e2"));
    assert_eq!((l2.a.element, l2.line_end.element), (None, None));
    assert_eq!(
        l2.points,
        vec![Point::new(10.0, 500.0), Point::new(210.0, 500.0)]
    );
    assert!(l2.line_end.arrow && l2.open_arrow && !l2.a.arrow);
    assert!(l2.smart);

    let l3 = line_of(by_id(diagram, "e3"));
    assert!(!l3.a.arrow && !l3.line_end.arrow);
    assert_eq!(l3.line_end.marker, Marker::None);
}

#[test]
fn wrappers_and_unknown_shapes_are_kept() {
    let cells = r#"
<UserObject label="Linked" link="https://example.com" tooltip="Open it" id="u1">
  <mxCell style="shape=cylinder3;whiteSpace=wrap;boundedLbl=1;size=15;" vertex="1" parent="1">
    <mxGeometry x="10" y="10" width="60" height="80" as="geometry" />
  </mxCell>
</UserObject>
<mxCell id="img" value="" style="shape=image;image=https://example.com/a.png;" vertex="1" parent="1">
  <mxGeometry x="100" y="10" width="40" height="40" as="geometry" />
</mxCell>"#;
    let page = one_page(&file(cells));
    let element = by_id(&page.diagram, "u1");
    assert_eq!(element.text, "Linked");
    assert_eq!(element.extra[keys::WRAPPER], "UserObject");
    assert_eq!(element.link, "https://example.com");
    let again = one_page(&crate::write(&[("p", &page.diagram)]));
    assert_eq!(by_id(&again.diagram, "u1").link, "https://example.com");
    assert_eq!(shape_of(element), "free_cylinder");
    assert_eq!(page.warnings.len(), 1, "{:?}", page.warnings);
    assert!(page.warnings.iter().any(|w| w.contains("image")));
}

#[test]
fn extra_layers_are_kept_with_their_cells() {
    let cells = r#"
<mxCell id="notes" value="Notes" parent="0" />
<mxCell id="n1" value="On notes layer" style="shape=note;" vertex="1" parent="notes">
  <mxGeometry x="5" y="5" width="80" height="50" as="geometry" />
</mxCell>"#;
    let page = one_page(&file(cells));
    let n1 = by_id(&page.diagram, "n1");
    assert_eq!(shape_of(n1), "free_note");
    assert_eq!(n1.extra[keys::PARENT], "notes");
    assert_eq!(n1.bounds.x, 5.0);
    let layers = &page.diagram.extra[keys::LAYERS];
    assert!(layers.contains(r#"id="1""#) && layers.contains(r#"id="notes""#));
}

#[test]
fn layers_come_in_with_their_state_and_go_back_out() {
    let cells = r#"
<mxCell id="top" value="Notes" style="locked=1;" parent="0" visible="0" />
<mxCell id="a" value="A" style="rounded=0;" vertex="1" parent="1">
  <mxGeometry x="0" y="0" width="60" height="30" as="geometry" />
</mxCell>
<mxCell id="b" value="B" style="rounded=0;" vertex="1" parent="top">
  <mxGeometry x="100" y="0" width="60" height="30" as="geometry" />
</mxCell>"#;
    let diagram = one_page(&file(cells)).diagram;
    let names: Vec<(&str, bool, bool)> = diagram
        .layers
        .iter()
        .map(|l| (l.name.as_str(), l.hidden, l.locked))
        .collect();
    assert_eq!(names, [("Layer 1", false, false), ("Notes", true, true)]);
    assert_eq!(by_id(&diagram, "a").layer, None);
    assert_eq!(by_id(&diagram, "b").layer, Some(diagram.layers[1].id));
    let mut edited = diagram.clone();
    edited.layers[1].name = "Comments".into();
    edited.layers[1].hidden = false;
    let again = one_page(&write(&[("Page", &edited)])).diagram;
    assert_eq!(again.layers[1].name, "Comments");
    assert!(!again.layers[1].hidden && again.layers[1].locked);
    assert_eq!(by_id(&again, "b").layer, Some(again.layers[1].id));
}

#[test]
fn shape_libraries_round_trip_and_read_compressed_entries() {
    let diagram = one_page(&file(
        r#"<mxCell id="a" value="Card" style="rounded=1;" vertex="1" parent="1"><mxGeometry x="0" y="0" width="120" height="60" as="geometry" /></mxCell>"#,
    ))
    .diagram;
    let lib = crate::write_library(&[("Card", &diagram)]);
    assert!(lib.starts_with("<mxlibrary>"), "{lib}");
    let back = crate::read_library(&lib).unwrap();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].0, "Card");
    assert_eq!(back[0].1.elements[0].text, "Card");
    let packed = crate::decode::compress(&model(
        r#"<mxCell id="b" value="Packed" vertex="1" parent="1"><mxGeometry width="40" height="40" as="geometry" /></mxCell>"#,
    ));
    let text = format!(
        r#"<mxlibrary>[{{"xml":"{packed}","w":40,"h":40}},{{"data":"data:image/png;base64,AA==","w":10,"h":10}}]</mxlibrary>"#
    );
    let read = crate::read_library(&text).unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(
        (read[0].0.as_str(), read[0].1.elements[0].text.as_str()),
        ("", "Packed")
    );
    assert!(crate::read_library("<mxlibrary>nope</mxlibrary>").is_err());
}

#[test]
fn embedded_images_are_read_and_written() {
    let cells = r#"
<mxCell id="img" value="Logo" style="shape=image;verticalLabelPosition=bottom;image=data:image/png,iVBORw0KGgo=;" vertex="1" parent="1">
  <mxGeometry x="100" y="10" width="40" height="30" as="geometry" />
</mxCell>"#;
    let page = one_page(&file(cells));
    let element = by_id(&page.diagram, "img");
    assert_eq!(shape_of(element), cardinal_core::shapes::IMAGE);
    let pic = element.picture.clone().unwrap();
    assert_eq!(pic.mime(), "image/png");
    assert_eq!(pic.bytes().unwrap(), b"\x89PNG\r\n\x1a\n");
    assert!(page.warnings.is_empty(), "{:?}", page.warnings);
    let mut diagram = cardinal_core::Diagram::new(cardinal_core::DiagramKind::Free, "x");
    let svg = cardinal_core::Picture::from_url("data:image/svg+xml,%3Csvg%2F%3E").unwrap();
    cardinal_core::edit::create_picture(
        &mut diagram,
        svg.clone(),
        cardinal_core::Point::new(50.0, 50.0),
        (20.0, 20.0),
    );
    let xml = crate::write(&[("p", &page.diagram), ("q", &diagram)]);
    let pages = crate::read(&xml).unwrap();
    let again = by_id(&pages[0].diagram, "img");
    assert_eq!(again.picture.as_ref(), Some(&pic));
    let made = pages[1]
        .diagram
        .elements
        .iter()
        .find_map(|e| e.picture.clone())
        .unwrap();
    assert_eq!(made.bytes(), svg.bytes());
}

#[test]
fn rotation_comes_in_and_goes_back_out() {
    let cells = r#"<mxCell id="t" value="" style="rounded=0;rotation=30;" vertex="1" parent="1">
  <mxGeometry x="0" y="0" width="80" height="40" as="geometry" />
</mxCell>"#;
    let page = one_page(&file(cells));
    assert_eq!(by_id(&page.diagram, "t").rotation, 30.0);
    let mut diagram = page.diagram.clone();
    diagram.elements[0].rotation = 0.0;
    let back = one_page(&write(&[("Page", &diagram)]));
    assert_eq!(back.diagram.elements[0].rotation, 0.0);
    let again = one_page(&write(&[("Page", &page.diagram)]));
    assert_eq!(again.diagram.elements[0].rotation, 30.0);
}

#[test]
fn a_cell_placed_relative_to_itself_reads_without_overflowing_the_stack() {
    let xml = file(
        r#"<mxCell id="a" value="A" vertex="1" parent="a"><mxGeometry x="0.5" y="0.5" width="40" height="20" relative="1" as="geometry" /></mxCell><mxCell id="b" value="B" vertex="1" parent="1"><mxGeometry x="10" y="10" width="80" height="40" as="geometry" /></mxCell>"#,
    );
    let pages = read(&xml);
    assert!(pages.is_ok());
}
