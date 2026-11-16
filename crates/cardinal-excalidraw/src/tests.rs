use cardinal_core::{extra, ElementKind, Marker};
use serde_json::Value;

use crate::{looks_like_excalidraw, read, write};

const SCENE: &str = r##"{
  "type": "excalidraw",
  "version": 2,
  "source": "https://excalidraw.com",
  "elements": [
    { "id": "box", "type": "rectangle", "x": 100, "y": 100, "width": 160, "height": 80,
      "strokeColor": "#1e1e1e", "backgroundColor": "#a5d8ff", "roughness": 1, "roundness": { "type": 3 },
      "groupIds": ["g1"], "boundElements": [{ "id": "label", "type": "text" }, { "id": "arrow", "type": "arrow" }],
      "customField": 42 },
    { "id": "label", "type": "text", "x": 130, "y": 128, "width": 100, "height": 25, "text": "API",
      "originalText": "API", "fontSize": 20, "fontFamily": 5, "textAlign": "center", "containerId": "box" },
    { "id": "db", "type": "ellipse", "x": 400, "y": 100, "width": 120, "height": 80,
      "strokeColor": "#e03131", "backgroundColor": "transparent", "groupIds": ["g1"] },
    { "id": "arrow", "type": "arrow", "x": 260, "y": 140, "width": 140, "height": 0,
      "points": [[0, 0], [140, 0]], "strokeStyle": "dashed", "strokeWidth": 2,
      "startBinding": { "elementId": "box", "focus": 0, "gap": 4 },
      "endBinding": { "elementId": "db", "focus": 0, "gap": 4 },
      "startArrowhead": null, "endArrowhead": "crowfoot_many" },
    { "id": "pen", "type": "freedraw", "x": 50, "y": 300, "width": 30, "height": 10,
      "points": [[0, 0], [10, 5], [20, 2], [30, 10]] },
    { "id": "note", "type": "text", "x": 50, "y": 400, "width": 80, "height": 25, "text": "free note",
      "fontSize": 16, "fontFamily": 1, "textAlign": "left", "containerId": null },
    { "id": "pic", "type": "image", "x": 0, "y": 0, "width": 10, "height": 10 },
    { "id": "gone", "type": "rectangle", "x": 0, "y": 0, "width": 10, "height": 10, "isDeleted": true }
  ],
  "appState": {},
  "files": {}
}"##;

#[test]
fn scenes_are_recognized() {
    assert!(looks_like_excalidraw(SCENE));
    assert!(looks_like_excalidraw(
        r#"{"type": "excalidraw/clipboard", "elements": []}"#
    ));
    assert!(!looks_like_excalidraw("<mxfile/>"));
}

#[test]
fn reading_maps_shapes_text_lines_and_groups() {
    let scene = read(SCENE).unwrap();
    let diagram = &scene.diagram;
    assert_eq!(diagram.kind, cardinal_core::DiagramKind::Excalidraw);
    let by_text = |t: &str| diagram.elements.iter().find(|e| e.text == t).unwrap();
    let api = by_text("API");
    assert!(matches!(&api.kind, ElementKind::Shape { shape } if shape == "sketch_rectangle"));
    assert_eq!(
        api.extra.get(extra::EDGES).map(String::as_str),
        Some("round")
    );
    assert_eq!(api.style.font.as_ref().unwrap().size, 20.0);
    assert!(api.style.border.is_none(), "default ink follows the theme");
    let line = diagram
        .elements
        .iter()
        .find_map(|e| e.line().filter(|l| l.a.element.is_some()))
        .unwrap();
    assert!(line.dashed);
    assert_eq!(line.line_end.marker, Marker::Many);
    assert_eq!(line.a.element, Some(api.id));
    let pen = diagram
        .elements
        .iter()
        .find(|e| e.extra.contains_key(extra::FREEHAND))
        .unwrap();
    assert_eq!(pen.line().unwrap().points.len(), 4);
    assert!(matches!(by_text("free note").kind, ElementKind::Text));
    let group = diagram
        .elements
        .iter()
        .find(|e| matches!(e.kind, ElementKind::Group))
        .unwrap();
    assert_eq!(
        diagram
            .elements
            .iter()
            .filter(|e| e.owner == Some(group.id))
            .count(),
        2
    );
    assert_eq!(scene.warnings.len(), 1, "{:?}", scene.warnings);
}

#[test]
fn writing_reads_back_and_keeps_unmodeled_fields() {
    let first = read(SCENE).unwrap().diagram;
    let json = write(&first);
    let value: Value = serde_json::from_str(&json).unwrap();
    let elements = value["elements"].as_array().unwrap();
    let boxed = elements.iter().find(|e| e["id"] == "box").unwrap();
    assert_eq!(boxed["customField"], 42);
    assert_eq!(boxed["backgroundColor"], "#a5d8ff");
    let text = elements.iter().find(|e| e["containerId"] == "box").unwrap();
    assert_eq!(text["text"], "API");
    let arrow = elements.iter().find(|e| e["type"] == "arrow").unwrap();
    assert_eq!(arrow["endBinding"]["elementId"], "db");
    assert_eq!(arrow["endArrowhead"], "crowfoot_many");
    let again = read(&json).unwrap().diagram;
    assert_eq!(again.elements.len(), first.elements.len());
    let texts = |diagram: &cardinal_core::Diagram| {
        let mut labels: Vec<String> = diagram.elements.iter().map(|e| e.text.clone()).collect();
        labels.sort();
        labels
    };
    assert_eq!(texts(&again), texts(&first));
}

#[test]
fn images_travel_with_their_files() {
    let mut diagram = cardinal_core::Diagram::new(cardinal_core::DiagramKind::Excalidraw, "x");
    let pic = cardinal_core::Picture::from_bytes("image/png", b"\x89PNG\r\n\x1a\nabc");
    let id = cardinal_core::edit::create_picture(
        &mut diagram,
        pic.clone(),
        cardinal_core::Point::new(100.0, 100.0),
        (80.0, 40.0),
    );
    diagram.get_mut(id).unwrap().text = "Logo".into();
    let crop = cardinal_core::Crop {
        x: 10.0,
        y: 0.0,
        w: 50.0,
        h: 40.0,
        natural_w: 120.0,
        natural_h: 40.0,
    };
    diagram.get_mut(id).unwrap().crop = Some(crop);
    let red = cardinal_core::Color(224, 49, 49, 255);
    diagram.get_mut(id).unwrap().style.border = Some(red);
    diagram
        .get_mut(id)
        .unwrap()
        .extra
        .insert(cardinal_core::extra::EDGES.into(), "round".into());
    let text = write(&diagram);
    let json: Value = serde_json::from_str(&text).unwrap();
    let file = json["elements"][0]["fileId"].as_str().unwrap();
    assert_eq!(json["elements"][0]["type"], "image");
    assert_eq!(json["files"][file]["dataURL"], pic.url());
    let back = read(&text).unwrap();
    let img = back
        .diagram
        .elements
        .iter()
        .find(|e| e.picture.is_some())
        .unwrap();
    assert_eq!(img.picture.as_ref(), Some(&pic));
    assert_eq!(img.crop, Some(crop));
    assert_eq!(img.style.border, Some(red));
    assert_eq!(
        img.extra
            .get(cardinal_core::extra::EDGES)
            .map(String::as_str),
        Some("round")
    );
    assert_eq!(img.bounds.w, 80.0);
    assert!(back.diagram.elements.iter().any(|e| e.text == "Logo"));
}

#[test]
fn lines_bound_to_left_out_elements_lose_the_binding() {
    let scene = r##"{
  "type": "excalidraw",
  "elements": [
    { "id": "box", "type": "rectangle", "x": 0, "y": 0, "width": 50, "height": 50 },
    { "id": "pic", "type": "image", "x": 200, "y": 0, "width": 50, "height": 50, "fileId": "missing" },
    { "id": "arrow", "type": "arrow", "x": 50, "y": 25, "width": 150, "height": 0,
      "points": [[0, 0], [150, 0]],
      "startBinding": { "elementId": "box", "focus": 0, "gap": 4 },
      "endBinding": { "elementId": "pic", "focus": 0, "gap": 4 } }
  ],
  "files": {}
}"##;
    let diagram = read(scene).unwrap().diagram;
    let line = diagram.elements.iter().find_map(|e| e.line()).unwrap();
    assert!(line.a.element.is_some());
    assert_eq!(line.line_end.element, None);
    write(&diagram);
}

#[test]
fn writing_a_line_without_its_ends_does_not_bind_them() {
    let mut diagram = read(SCENE).unwrap().diagram;
    diagram
        .elements
        .retain(|e| e.line().is_some_and(|l| l.a.element.is_some()));
    let out: Value = serde_json::from_str(&write(&diagram)).unwrap();
    let arrow = &out["elements"][0];
    assert!(arrow["startBinding"].is_null());
    assert!(arrow["endBinding"].is_null());
}

#[test]
fn shapes_keep_their_angle_both_ways() {
    let scene = r#"{"type": "excalidraw", "elements": [
      { "id": "r", "type": "rectangle", "x": 0, "y": 0, "width": 80, "height": 40, "angle": 1.5707963 }
    ]}"#;
    let got = read(scene).unwrap();
    let element = &got.diagram.elements[0];
    assert!(
        (element.rotation - 90.0).abs() < 0.01,
        "{}",
        element.rotation
    );
    assert!(got.warnings.is_empty(), "{:?}", got.warnings);
    let out: Value = serde_json::from_str(&write(&got.diagram)).unwrap();
    let angle = out["elements"][0]["angle"].as_f64().unwrap();
    assert!(
        (angle - std::f64::consts::FRAC_PI_2).abs() < 1e-4,
        "{angle}"
    );
}

#[test]
fn shapes_take_the_excalidraw_type_of_their_outline_and_read_back() {
    let mut diagram = cardinal_core::Diagram::new(cardinal_core::DiagramKind::Bpmn, "x");
    let shapes = [
        ("bpmn_gateway", "diamond"),
        ("bpmn_start", "ellipse"),
        ("dfd_bubble", "ellipse"),
        ("bpmn_task", "rectangle"),
    ];
    for (i, (shape, _)) in shapes.iter().enumerate() {
        let kind = ElementKind::Shape {
            shape: shape.to_string(),
        };
        let rect = cardinal_core::Rect::new(i as f32 * 100.0, 0.0, 60.0, 60.0);
        diagram.add(kind, rect, "");
    }
    let json = write(&diagram);
    let out: Value = serde_json::from_str(&json).unwrap();
    let types: Vec<&str> = out["elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["type"].as_str().unwrap())
        .collect();
    assert_eq!(types, shapes.map(|(_, t)| t));
    let back = read(&json).unwrap().diagram;
    let ids: Vec<&str> = back
        .elements
        .iter()
        .map(|e| match &e.kind {
            ElementKind::Shape { shape } => shape.as_str(),
            _ => "",
        })
        .collect();
    assert_eq!(ids, shapes.map(|(s, _)| s));
}

#[test]
fn frames_hold_their_shapes_both_ways() {
    let scene = r#"{"type": "excalidraw", "elements": [
      { "id": "f", "type": "frame", "x": 0, "y": 0, "width": 300, "height": 200, "name": "Login" },
      { "id": "r", "type": "rectangle", "x": 20, "y": 20, "width": 80, "height": 40, "frameId": "f" }
    ]}"#;
    let got = read(scene).unwrap();
    let diagram = &got.diagram;
    let frame = diagram
        .elements
        .iter()
        .find(|e| cardinal_core::shapes::is_frame(e))
        .unwrap();
    assert_eq!(frame.text, "Login");
    let held = diagram
        .elements
        .iter()
        .find(|e| !cardinal_core::shapes::is_frame(e))
        .unwrap();
    assert_eq!(held.owner, Some(frame.id));
    let out: Value = serde_json::from_str(&write(diagram)).unwrap();
    let els = out["elements"].as_array().unwrap();
    let value = els.iter().find(|v| v["type"] == "frame").unwrap();
    assert_eq!(value["name"], "Login");
    assert!(els
        .iter()
        .any(|v| v["type"] == "rectangle" && v["frameId"] == value["id"]));
}
