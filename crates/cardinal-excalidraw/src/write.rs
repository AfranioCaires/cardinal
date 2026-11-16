use std::collections::HashMap;

use cardinal_core::codec::flat_text;
use cardinal_core::extra::{default_seed, FillStyle, StrokeStyle};
use cardinal_core::layout::{drawn_bounds, outline, route, Outline};
use cardinal_core::shapes::{self, glyph, Glyph};
use cardinal_core::{
    extra, Bends, Diagram, DiagramKind, Element, ElementId, ElementKind, Line, LinePath, Marker,
    Point, Rect, TextAlign,
};
use serde_json::{json, Map, Value};

use crate::format::{
    self, family_id, fill, hex, measure, stroke_width, write_head, DEFAULT_STROKE,
};
use crate::keys;

/// Writes `diagram` as an Excalidraw scene.
///
/// Free shapes become rectangles, ellipses and diamonds by their outline; every other boxed element, such as
/// an entity or a table, becomes a rectangle with its text. Labels become text bound to their container, lines
/// become arrows bound to the elements they attach to, freehand lines become freehand strokes, images become image
/// elements with their files, and groups become group ids. Elements read from Excalidraw start from their original JSON, so fields Cardinal does not model
/// survive a round trip.
pub fn write(diagram: &Diagram) -> String {
    let writer = Writer::new(diagram);
    let mut out = Vec::new();
    let mut files = Map::new();
    for element in diagram.elements.iter().filter(|e| diagram.shown(e)) {
        if let Some(pic) = &element.picture {
            let file = file_id(pic);
            out.extend(writer.image(element, &file));
            files.insert(
                file.clone(),
                json!({ "id": file, "mimeType": pic.mime(), "dataURL": pic.url(), "created": 1 }),
            );
            continue;
        }
        match &element.kind {
            ElementKind::Group => {}
            ElementKind::Line(line) => out.extend(writer.line(element, line)),
            ElementKind::Text => out.push(writer.free_text(element)),
            _ => out.extend(writer.shape(element)),
        }
    }
    let scene = json!({
        "type": "excalidraw",
        "version": 2,
        "source": "cardinal-diagrams",
        "elements": out,
        "appState": { "viewBackgroundColor": "#ffffff", "gridSize": null },
        "files": files,
    });
    serde_json::to_string_pretty(&scene).unwrap_or_default()
}

/// The Excalidraw file id of `pic`, the same for every element showing it.
fn file_id(pic: &cardinal_core::Picture) -> String {
    format!("cardinal-{:016x}", pic.id())
}

struct Writer<'a> {
    diagram: &'a Diagram,
    sketch: bool,
    /// Roughness of shapes without their own: the board's hand-drawn level, or architect for a precise diagram.
    roughness: u8,
    ids: HashMap<ElementId, String>,
    /// Lines attached to each element, listed in its `boundElements`.
    arrows: HashMap<ElementId, Vec<ElementId>>,
}

fn head(arrow: bool, marker: Marker, open: bool) -> Value {
    write_head(arrow, marker, open).map_or(Value::Null, |h| Value::String(h.into()))
}

/// `roundness` for a rectangle or image, by whether its corners are round.
fn roundness(round: bool) -> Value {
    [Value::Null, json!({ "type": 3 })][round as usize].clone()
}

impl<'a> Writer<'a> {
    fn new(diagram: &'a Diagram) -> Self {
        let ids = diagram
            .elements
            .iter()
            .map(|element| {
                let id = element
                    .extra
                    .get(keys::ID)
                    .cloned()
                    .unwrap_or_else(|| format!("cardinal-{}", element.id.0));
                (element.id, id)
            })
            .collect();
        let mut arrows: HashMap<ElementId, Vec<ElementId>> = HashMap::new();
        for element in &diagram.elements {
            if let ElementKind::Line(line) = &element.kind {
                for end in [line.a.element, line.line_end.element]
                    .into_iter()
                    .flatten()
                {
                    arrows.entry(end).or_default().push(element.id);
                }
            }
        }
        Self {
            diagram,
            sketch: diagram.sketched(),
            roughness: extra::sketch_level(&diagram.extra)
                .unwrap_or(diagram.kind.spec().whiteboard as u8),
            ids,
            arrows,
        }
    }

    /// The fields every element has, over the element's original JSON when it came from Excalidraw.
    fn base(
        &self,
        element: &Element,
        kind: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> Map<String, Value> {
        let mut map = element
            .extra
            .get(keys::ELEMENT)
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .and_then(|v| v.as_object().cloned())
            .filter(|m| m.get("type").and_then(Value::as_str) == Some(kind))
            .unwrap_or_default();
        let defaults = json!({
            "angle": 0,
            "fillStyle": FillStyle::Solid.name(),
            "strokeWidth": format::DEFAULT_STROKE_WIDTH as u32,
            "strokeStyle": StrokeStyle::Solid.name(),
            "roughness": self.roughness,
            "roundness": null,
            "version": 1,
            "versionNonce": default_seed(element.id.0 ^ 0x5bd1),
            "updated": 1,
        });
        for (k, v) in defaults.as_object().into_iter().flatten() {
            map.entry(k.clone()).or_insert_with(|| v.clone());
        }
        map.insert("angle".into(), json!(element.rotation.to_radians()));
        if let Some(roughness) = extra::roughness(&element.extra) {
            map.insert("roughness".into(), json!(roughness));
        }
        if element.extra.contains_key(extra::FILL_STYLE) {
            map.insert(
                "fillStyle".into(),
                json!(FillStyle::of(&element.extra).name()),
            );
        }
        if let Some(w) = extra::stroke_width(&element.extra) {
            map.insert("strokeWidth".into(), json!(stroke_width(w)));
        }
        let dash = StrokeStyle::of(&element.extra);
        if dash != StrokeStyle::Solid {
            map.insert("strokeStyle".into(), json!(dash.name()));
        }
        let stroke = element
            .style
            .border
            .map(hex)
            .unwrap_or_else(|| DEFAULT_STROKE.into());
        let fill = fill(element.style.fill);
        let set = [
            ("id", json!(self.ids[&element.id])),
            ("type", json!(kind)),
            ("x", json!(x)),
            ("y", json!(y)),
            ("width", json!(w)),
            ("height", json!(h)),
            ("seed", json!(extra::seed(element.id.0, &element.extra))),
            ("strokeColor", json!(stroke)),
            ("backgroundColor", json!(fill)),
            (
                "opacity",
                json!((element.style.alpha.unwrap_or(1.0) * 100.0).round()),
            ),
            ("groupIds", json!(self.groups(element))),
            ("frameId", self.frame(element)),
            ("boundElements", Value::Null),
            ("isDeleted", json!(false)),
            ("locked", json!(element.locked)),
            (
                "link",
                [json!(element.link), Value::Null][element.link.is_empty() as usize].clone(),
            ),
        ];
        for (text, value) in set {
            map.insert(text.into(), value);
        }
        map
    }

    /// The groups `element` belongs to, innermost first.
    fn groups(&self, element: &Element) -> Vec<String> {
        let mut out = Vec::new();
        let mut at = element.owner;
        while let Some(element) = at.and_then(|id| self.diagram.get(id)) {
            if matches!(element.kind, ElementKind::Group) {
                out.push(self.ids[&element.id].clone());
            }
            at = element.owner;
        }
        out
    }

    /// The frame holding `element`: its owner when that is a frame or a free container.
    fn frame(&self, element: &Element) -> Value {
        element
            .owner
            .and_then(|o| self.diagram.get(o))
            .filter(|o| writes_frame(o))
            .map_or(Value::Null, |o| json!(self.ids[&o.id]))
    }

    fn bound(&self, id: ElementId, text: Option<&str>) -> Value {
        let mut list: Vec<Value> = self
            .arrows
            .get(&id)
            .into_iter()
            .flatten()
            .map(|a| json!({ "id": self.ids[a], "type": "arrow" }))
            .collect();
        list.extend(text.map(|t| json!({ "id": t, "type": "text" })));
        match list.is_empty() {
            true => Value::Null,
            false => Value::Array(list),
        }
    }

    /// The id of the text element written for the label of `element`.
    fn text_id(&self, element: &Element) -> String {
        format!("{}-text", self.ids[&element.id])
    }

    fn shape(&self, element: &Element) -> Vec<Value> {
        let bounds = drawn_bounds(element);
        let frame = writes_frame(element);
        let kind = match outline(element) {
            _ if frame => "frame",
            Outline::Ellipse(_) => "ellipse",
            Outline::Diamond(_) => "diamond",
            Outline::Rect(_) | Outline::Triangle(_) => "rectangle",
        };
        let mut map = self.base(element, kind, bounds.x, bounds.y, bounds.w, bounds.h);
        if kind == "rectangle" {
            let round = matches!(&element.kind, ElementKind::Shape { shape }
                if matches!(glyph(shape), Glyph::Rounded | Glyph::Stadium | Glyph::Tile(_)));
            map.insert(
                "roundness".into(),
                roundness(round || extra::rounded(&element.extra)),
            );
        }
        // Shapes of the board itself are Excalidraw's own; any other shape names itself for the way back.
        let foreign = match &element.kind {
            ElementKind::Shape { shape }
                if !shapes::def(shape).is_some_and(|d| d.kind == DiagramKind::Excalidraw) =>
            {
                Some(shape)
            }
            _ => None,
        };
        if let Some(shape) = foreign {
            let custom = map.entry("customData").or_insert_with(|| json!({}));
            if let Some(object) = custom.as_object_mut() {
                object.insert(keys::SHAPE.into(), json!(shape));
                if let Some(icon) = element.extra.get(extra::ICON) {
                    object.insert(keys::ICON.into(), json!(icon));
                }
            }
        }
        let text = flat_text(element, None);
        if frame {
            map.insert("name".into(), json!(text));
            map.insert("boundElements".into(), self.bound(element.id, None));
            return vec![Value::Object(map)];
        }
        let text_id = self.text_id(element);
        let has_text = !text.trim().is_empty();
        map.insert(
            "boundElements".into(),
            self.bound(element.id, has_text.then_some(text_id.as_str())),
        );
        let mut out = vec![Value::Object(map)];
        if has_text {
            out.push(self.text(
                element,
                &text,
                &text_id,
                Some(self.ids[&element.id].as_str()),
                bounds.center(),
            ));
        }
        out
    }

    /// An image element showing file `file`, with the label as a text element below it, since Excalidraw binds
    /// no text to images.
    fn image(&self, element: &Element, file: &str) -> Vec<Value> {
        let bounds = element.bounds;
        let mut map = self.base(element, "image", bounds.x, bounds.y, bounds.w, bounds.h);
        let stroke = element
            .style
            .border
            .map_or_else(|| "transparent".into(), hex);
        map.insert("strokeColor".into(), json!(stroke));
        map.insert(
            "roundness".into(),
            roundness(extra::rounded(&element.extra)),
        );
        map.insert("fileId".into(), json!(file));
        map.insert("status".into(), json!("saved"));
        map.insert("scale".into(), json!([1, 1]));
        let crop = element.crop.map_or(Value::Null, |c| {
            json!({
                "x": c.x,
                "y": c.y,
                "width": c.w,
                "height": c.h,
                "naturalWidth": c.natural_w,
                "naturalHeight": c.natural_h,
            })
        });
        map.insert("crop".into(), crop);
        map.insert("boundElements".into(), self.bound(element.id, None));
        let custom = map.entry("customData").or_insert_with(|| json!({}));
        if let Some(object) = custom.as_object_mut() {
            object.insert(keys::SHAPE.into(), json!(cardinal_core::shapes::IMAGE));
        }
        let mut out = vec![Value::Object(map)];
        if !element.text.trim().is_empty() {
            let id = self.text_id(element);
            let at = Point::new(bounds.x + bounds.w / 2.0, bounds.bottom() + 14.0);
            out.push(self.text(element, &element.text, &id, None, at));
        }
        out
    }

    /// A text element for `content`, centered on `at` when bound to `container`.
    fn text(
        &self,
        element: &Element,
        content: &str,
        id: &str,
        container: Option<&str>,
        at: Point,
    ) -> Value {
        let size = element.style.font.as_ref().map_or(16.0, |f| f.size);
        let family = family_id(
            element
                .style
                .font
                .as_ref()
                .map_or("", |f| f.family.as_str()),
            self.sketch,
        );
        let (w, h) = measure(content, size);
        let align = match element.style.align {
            Some(TextAlign::Left) => "left",
            Some(TextAlign::Right) => "right",
            _ => "center",
        };
        let mut map = element
            .extra
            .get(keys::TEXT)
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        let ink = element
            .style
            .text_color
            .map(hex)
            .unwrap_or_else(|| DEFAULT_STROKE.into());
        let fields = json!({
            "id": id,
            "type": "text",
            "x": at.x - w / 2.0,
            "y": at.y - h / 2.0,
            "width": w,
            "height": h,
            "angle": element.rotation.to_radians(),
            "strokeColor": ink,
            "backgroundColor": fill(None),
            "fillStyle": FillStyle::Solid.name(),
            "strokeWidth": format::DEFAULT_STROKE_WIDTH as u32,
            "strokeStyle": StrokeStyle::Solid.name(),
            "roughness": self.roughness,
            "opacity": 100,
            "groupIds": self.groups(element),
            "frameId": self.frame(element),
            "roundness": null,
            "seed": default_seed(element.id.0 ^ 0x77),
            "version": 1,
            "versionNonce": default_seed(element.id.0 ^ 0x99),
            "isDeleted": false,
            "boundElements": null,
            "updated": 1,
            "link": null,
            "locked": element.locked,
            "text": content,
            "originalText": content,
            "fontSize": size,
            "fontFamily": family,
            "textAlign": align,
            "verticalAlign": "middle",
            "containerId": container,
            "autoResize": true,
            "lineHeight": 1.25,
        });
        for (text, value) in fields.as_object().into_iter().flatten() {
            map.insert(text.clone(), value.clone());
        }
        Value::Object(map)
    }

    fn free_text(&self, element: &Element) -> Value {
        let content = flat_text(element, None);
        let mut value = self.text(
            element,
            &content,
            &self.ids[&element.id],
            None,
            element.bounds.center(),
        );
        if let Some(map) = value.as_object_mut() {
            map.insert("x".into(), json!(element.bounds.x));
            map.insert("y".into(), json!(element.bounds.y));
            map.insert("boundElements".into(), self.bound(element.id, None));
        }
        value
    }

    fn line(&self, element: &Element, line: &Line) -> Vec<Value> {
        let path = route(self.diagram, element);
        let Some(&first) = path.first() else {
            return Vec::new();
        };
        let freehand = extra::freehand(&element.extra);
        let arrow = line.a.arrow
            || line.line_end.arrow
            || !line.a.marker.is_none()
            || !line.line_end.marker.is_none();
        let kind = if freehand {
            "freedraw"
        } else {
            ["line", "arrow"][arrow as usize]
        };
        let bounds = Rect::around(&path).unwrap_or_default();
        let mut map = self.base(element, kind, first.x, first.y, bounds.w, bounds.h);
        let points: Vec<Value> = path
            .iter()
            .map(|p| json!([p.x - first.x, p.y - first.y]))
            .collect();
        let binding = |id: Option<ElementId>| {
            id.and_then(|id| self.ids.get(&id)).map_or(
                Value::Null,
                |eid| json!({ "elementId": eid, "focus": 0, "gap": 4 }),
            )
        };
        let text_id = self.text_id(element);
        let has_text = !element.text.trim().is_empty();
        map.insert("points".into(), Value::Array(points));
        map.insert("strokeWidth".into(), json!(stroke_width(line.width)));
        let dash = match (StrokeStyle::of(&element.extra), line.dashed) {
            (StrokeStyle::Dotted, _) => StrokeStyle::Dotted,
            (_, true) => StrokeStyle::Dashed,
            _ => StrokeStyle::Solid,
        };
        map.insert("strokeStyle".into(), json!(dash.name()));
        map.insert(
            "boundElements".into(),
            self.bound(element.id, has_text.then_some(text_id.as_str())),
        );
        if freehand {
            map.insert("pressures".into(), json!([]));
            map.insert("simulatePressure".into(), json!(true));
            return vec![Value::Object(map)];
        }
        map.insert("lastCommittedPoint".into(), Value::Null);
        map.insert("startBinding".into(), binding(line.a.element));
        map.insert("endBinding".into(), binding(line.line_end.element));
        map.insert(
            "startArrowhead".into(),
            head(line.a.arrow, line.a.marker, line.open_arrow),
        );
        map.insert(
            "endArrowhead".into(),
            head(line.line_end.arrow, line.line_end.marker, line.open_arrow),
        );
        let curved = line.bends == Bends::Curved && line.path == LinePath::Straight;
        map.insert(
            "roundness".into(),
            [Value::Null, json!({ "type": 2 })][curved as usize].clone(),
        );
        map.insert("elbowed".into(), json!(line.path == LinePath::Orthogonal));
        let mut out = vec![Value::Object(map)];
        if has_text {
            let mid = path[path.len() / 2];
            let at = match path.len() % 2 {
                0 => {
                    let point = path[path.len() / 2 - 1];
                    Point::new((point.x + mid.x) / 2.0, (point.y + mid.y) / 2.0)
                }
                _ => mid,
            };
            out.push(self.text(
                element,
                &element.text,
                &text_id,
                Some(self.ids[&element.id].as_str()),
                at,
            ));
        }
        out
    }
}

/// Whether `element` is written as an Excalidraw frame: a frame, or the free container frames were read as before.
fn writes_frame(element: &Element) -> bool {
    cardinal_core::shapes::is_frame(element)
        || matches!(&element.kind, ElementKind::Shape { shape } if shape == "free_container")
}
