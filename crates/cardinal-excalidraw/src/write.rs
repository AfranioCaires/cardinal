use std::collections::HashMap;

use cardinal_core::layout::{drawn_bounds, route};
use cardinal_core::shapes::{glyph, Glyph};
use cardinal_core::{
    extra, Bends, Diagram, DiagramKind, Element, ElementId, ElementKind, Line, LinePath, Marker,
    Point, TextAlign,
};
use serde_json::{json, Map, Value};

use crate::format::{family_id, hex, measure, seed, DEFAULT_STROKE};
use crate::keys;

/// Writes `d` as an Excalidraw scene.
///
/// Free shapes become rectangles, ellipses and diamonds by their outline; every other boxed element, such as
/// an entity or a table, becomes a rectangle with its text. Labels become text bound to their container, lines
/// become arrows bound to the elements they attach to, freehand lines become freehand strokes, images become image
/// elements with their files, and groups become group ids. Elements read from Excalidraw start from their original JSON, so fields Cardinal does not model
/// survive a round trip.
pub fn write(d: &Diagram) -> String {
    let w = Writer::new(d);
    let mut out = Vec::new();
    let mut files = Map::new();
    for e in d.elements.iter().filter(|e| d.shown(e)) {
        if let Some(pic) = &e.picture {
            let file = file_id(pic);
            out.extend(w.image(e, &file));
            files.insert(
                file.clone(),
                json!({ "id": file, "mimeType": pic.mime(), "dataURL": pic.url(), "created": 1 }),
            );
            continue;
        }
        match &e.kind {
            ElementKind::Group => {}
            ElementKind::Line(l) => out.extend(w.line(e, l)),
            ElementKind::Text => out.push(w.free_text(e)),
            _ => out.extend(w.shape(e)),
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
    d: &'a Diagram,
    sketch: bool,
    /// Roughness of shapes without their own: the board's hand-drawn level, or architect for a precise diagram.
    roughness: u8,
    ids: HashMap<ElementId, String>,
    /// Lines attached to each element, listed in its `boundElements`.
    arrows: HashMap<ElementId, Vec<ElementId>>,
}

/// The display text of an element whose content is more than its text, such as the fields of a table.
fn label(e: &Element) -> String {
    match &e.kind {
        ElementKind::Table(t) => {
            let fields: Vec<String> = t
                .fields
                .iter()
                .map(|f| {
                    if f.data_type.is_empty() {
                        f.name.clone()
                    } else {
                        format!("{}: {}", f.name, f.data_type)
                    }
                })
                .collect();
            format!("{}\n{}", e.text, fields.join("\n"))
        }
        ElementKind::Legend { items } => std::iter::once(e.text.clone())
            .chain(items.iter().map(|i| i.text.clone()))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => e.text.clone(),
    }
}

fn head(arrow: bool, marker: Marker, open: bool) -> Value {
    let name = match marker {
        Marker::Triangle => "triangle_outline",
        Marker::Diamond => "diamond_outline",
        Marker::FilledDiamond => "diamond",
        Marker::One | Marker::MandatoryOne | Marker::ZeroOrOne => "crowfoot_one",
        Marker::Many | Marker::ZeroOrMany => "crowfoot_many",
        Marker::OneOrMany => "crowfoot_one_or_many",
        Marker::None if arrow => ["triangle", "arrow"][open as usize],
        Marker::None => return Value::Null,
    };
    Value::String(name.into())
}

impl<'a> Writer<'a> {
    fn new(d: &'a Diagram) -> Self {
        let ids = d
            .elements
            .iter()
            .map(|e| {
                let id = e
                    .extra
                    .get(keys::ID)
                    .cloned()
                    .unwrap_or_else(|| format!("cardinal-{}", e.id.0));
                (e.id, id)
            })
            .collect();
        let mut arrows: HashMap<ElementId, Vec<ElementId>> = HashMap::new();
        for e in &d.elements {
            if let ElementKind::Line(l) = &e.kind {
                for end in [l.a.element, l.b.element].into_iter().flatten() {
                    arrows.entry(end).or_default().push(e.id);
                }
            }
        }
        Self {
            d,
            sketch: d.kind == DiagramKind::Excalidraw || extra::sketch_level(&d.extra).is_some(),
            roughness: extra::sketch_level(&d.extra)
                .unwrap_or((d.kind == DiagramKind::Excalidraw) as u8),
            ids,
            arrows,
        }
    }

    /// The fields every element has, over the element's original JSON when it came from Excalidraw.
    fn base(&self, e: &Element, kind: &str, x: f32, y: f32, w: f32, h: f32) -> Map<String, Value> {
        let mut m = e
            .extra
            .get(keys::ELEMENT)
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .and_then(|v| v.as_object().cloned())
            .filter(|m| m.get("type").and_then(Value::as_str) == Some(kind))
            .unwrap_or_default();
        let defaults = json!({
            "angle": 0,
            "fillStyle": "solid",
            "strokeWidth": 2,
            "strokeStyle": "solid",
            "roughness": self.roughness,
            "roundness": null,
            "seed": seed(e.id.0),
            "version": 1,
            "versionNonce": seed(e.id.0 ^ 0x5bd1),
            "updated": 1,
        });
        for (k, v) in defaults.as_object().into_iter().flatten() {
            m.entry(k.clone()).or_insert_with(|| v.clone());
        }
        m.insert("angle".into(), json!(e.rotation.to_radians()));
        if let Some(r) = e
            .extra
            .get(extra::ROUGHNESS)
            .and_then(|r| r.parse::<u8>().ok())
        {
            m.insert("roughness".into(), json!(r));
        }
        if let Some(f) = e.extra.get(extra::FILL_STYLE) {
            m.insert("fillStyle".into(), json!(f));
        }
        if let Some(w) = e
            .extra
            .get(extra::STROKE_WIDTH)
            .and_then(|w| w.parse::<f32>().ok())
        {
            m.insert("strokeWidth".into(), json!(w * 2.0));
        }
        let dash = e.extra.get(extra::STROKE_STYLE).map(String::as_str);
        if let Some(s @ ("dashed" | "dotted")) = dash {
            m.insert("strokeStyle".into(), json!(s));
        }
        let stroke = e
            .style
            .border
            .map(hex)
            .unwrap_or_else(|| DEFAULT_STROKE.into());
        let fill = e
            .style
            .fill
            .map(hex)
            .unwrap_or_else(|| "transparent".into());
        let set = [
            ("id", json!(self.ids[&e.id])),
            ("type", json!(kind)),
            ("x", json!(x)),
            ("y", json!(y)),
            ("width", json!(w)),
            ("height", json!(h)),
            ("seed", json!(extra::seed(e.id.0, &e.extra))),
            ("strokeColor", json!(stroke)),
            ("backgroundColor", json!(fill)),
            (
                "opacity",
                json!((e.style.alpha.unwrap_or(1.0) * 100.0).round()),
            ),
            ("groupIds", json!(self.groups(e))),
            ("frameId", self.frame(e)),
            ("boundElements", Value::Null),
            ("isDeleted", json!(false)),
            ("locked", json!(e.locked)),
            (
                "link",
                [json!(e.link), Value::Null][e.link.is_empty() as usize].clone(),
            ),
        ];
        for (k, v) in set {
            m.insert(k.into(), v);
        }
        m
    }

    /// The groups `e` belongs to, innermost first.
    fn groups(&self, e: &Element) -> Vec<String> {
        let mut out = Vec::new();
        let mut at = e.owner;
        while let Some(o) = at.and_then(|id| self.d.get(id)) {
            if matches!(o.kind, ElementKind::Group) {
                out.push(self.ids[&o.id].clone());
            }
            at = o.owner;
        }
        out
    }

    /// The frame holding `e`: its owner when that is a frame or a free container.
    fn frame(&self, e: &Element) -> Value {
        e.owner
            .and_then(|o| self.d.get(o))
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
        [Value::Null, Value::Array(list.clone())][(!list.is_empty()) as usize].clone()
    }

    fn shape(&self, e: &Element) -> Vec<Value> {
        let b = drawn_bounds(e);
        let frame = writes_frame(e);
        let (kind, round) = match &e.kind {
            ElementKind::Shape { .. } if frame => ("frame", false),
            ElementKind::Shape { shape } => match glyph(shape) {
                Glyph::Ellipse | Glyph::Dot | Glyph::Bullseye => ("ellipse", false),
                Glyph::Diamond => ("diamond", false),
                Glyph::Rounded | Glyph::Stadium | Glyph::Tile(_) => ("rectangle", true),
                _ => ("rectangle", false),
            },
            ElementKind::Relationship => ("diamond", false),
            ElementKind::Attribute(_) => ("ellipse", false),
            _ => ("rectangle", false),
        };
        let mut m = self.base(e, kind, b.x, b.y, b.w, b.h);
        let edges = e.extra.get(extra::EDGES).is_some_and(|v| v == "round");
        if kind == "rectangle" {
            m.insert(
                "roundness".into(),
                [Value::Null, json!({ "type": 3 })][(round || edges) as usize].clone(),
            );
        }
        let foreign = match &e.kind {
            ElementKind::Shape { shape } if !shape.starts_with("sketch_") => Some(shape),
            _ => None,
        };
        if let Some(shape) = foreign {
            let custom = m.entry("customData").or_insert_with(|| json!({}));
            if let Some(c) = custom.as_object_mut() {
                c.insert(keys::SHAPE.into(), json!(shape));
                if let Some(icon) = e.extra.get(extra::ICON) {
                    c.insert(keys::ICON.into(), json!(icon));
                }
            }
        }
        let text = label(e);
        if frame {
            m.insert("name".into(), json!(text));
            m.insert("boundElements".into(), self.bound(e.id, None));
            return vec![Value::Object(m)];
        }
        let text_id = format!("{}-text", self.ids[&e.id]);
        let has_text = !text.trim().is_empty();
        m.insert(
            "boundElements".into(),
            self.bound(e.id, has_text.then_some(text_id.as_str())),
        );
        let mut out = vec![Value::Object(m)];
        if has_text {
            out.push(self.text(
                e,
                &text,
                &text_id,
                Some(self.ids[&e.id].as_str()),
                b.center(),
            ));
        }
        out
    }

    /// An image element showing file `file`, with the label as a text element below it, since Excalidraw binds
    /// no text to images.
    fn image(&self, e: &Element, file: &str) -> Vec<Value> {
        let b = e.bounds;
        let mut m = self.base(e, "image", b.x, b.y, b.w, b.h);
        let stroke = e.style.border.map_or_else(|| "transparent".into(), hex);
        m.insert("strokeColor".into(), json!(stroke));
        let edges = e.extra.get(extra::EDGES).is_some_and(|v| v == "round");
        m.insert(
            "roundness".into(),
            [Value::Null, json!({ "type": 3 })][edges as usize].clone(),
        );
        m.insert("fileId".into(), json!(file));
        m.insert("status".into(), json!("saved"));
        m.insert("scale".into(), json!([1, 1]));
        let crop = e.crop.map_or(Value::Null, |c| {
            json!({
                "x": c.x,
                "y": c.y,
                "width": c.w,
                "height": c.h,
                "naturalWidth": c.natural_w,
                "naturalHeight": c.natural_h,
            })
        });
        m.insert("crop".into(), crop);
        m.insert("boundElements".into(), self.bound(e.id, None));
        let custom = m.entry("customData").or_insert_with(|| json!({}));
        if let Some(c) = custom.as_object_mut() {
            c.insert(keys::SHAPE.into(), json!(cardinal_core::shapes::IMAGE));
        }
        let mut out = vec![Value::Object(m)];
        if !e.text.trim().is_empty() {
            let id = format!("{}-text", self.ids[&e.id]);
            let at = Point::new(b.x + b.w / 2.0, b.bottom() + 14.0);
            out.push(self.text(e, &e.text, &id, None, at));
        }
        out
    }

    /// A text element for `content`, centered on `at` when bound to `container`.
    fn text(
        &self,
        e: &Element,
        content: &str,
        id: &str,
        container: Option<&str>,
        at: Point,
    ) -> Value {
        let size = e.style.font.as_ref().map_or(16.0, |f| f.size);
        let family = family_id(
            e.style.font.as_ref().map_or("", |f| f.family.as_str()),
            self.sketch,
        );
        let (w, h) = measure(content, size);
        let align = match e.style.align {
            Some(TextAlign::Left) => "left",
            Some(TextAlign::Right) => "right",
            _ => "center",
        };
        let mut m = e
            .extra
            .get(keys::TEXT)
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        let ink = e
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
            "angle": e.rotation.to_radians(),
            "strokeColor": ink,
            "backgroundColor": "transparent",
            "fillStyle": "solid",
            "strokeWidth": 2,
            "strokeStyle": "solid",
            "roughness": self.roughness,
            "opacity": 100,
            "groupIds": self.groups(e),
            "frameId": self.frame(e),
            "roundness": null,
            "seed": seed(e.id.0 ^ 0x77),
            "version": 1,
            "versionNonce": seed(e.id.0 ^ 0x99),
            "isDeleted": false,
            "boundElements": null,
            "updated": 1,
            "link": null,
            "locked": e.locked,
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
        for (k, v) in fields.as_object().into_iter().flatten() {
            m.insert(k.clone(), v.clone());
        }
        Value::Object(m)
    }

    fn free_text(&self, e: &Element) -> Value {
        let content = label(e);
        let mut v = self.text(e, &content, &self.ids[&e.id], None, e.bounds.center());
        if let Some(m) = v.as_object_mut() {
            m.insert("x".into(), json!(e.bounds.x));
            m.insert("y".into(), json!(e.bounds.y));
            m.insert("boundElements".into(), self.bound(e.id, None));
        }
        v
    }

    fn line(&self, e: &Element, l: &Line) -> Vec<Value> {
        let path = route(self.d, e);
        let Some(&first) = path.first() else {
            return Vec::new();
        };
        let freehand = e.extra.get(extra::FREEHAND).is_some_and(|v| v == "1");
        let arrow = l.a.arrow || l.b.arrow || !l.a.marker.is_none() || !l.b.marker.is_none();
        let kind = if freehand {
            "freedraw"
        } else {
            ["line", "arrow"][arrow as usize]
        };
        let xs = path.iter().map(|p| p.x);
        let ys = path.iter().map(|p| p.y);
        let (x0, x1) = (
            xs.clone().fold(f32::MAX, f32::min),
            xs.fold(f32::MIN, f32::max),
        );
        let (y0, y1) = (
            ys.clone().fold(f32::MAX, f32::min),
            ys.fold(f32::MIN, f32::max),
        );
        let mut m = self.base(e, kind, first.x, first.y, x1 - x0, y1 - y0);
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
        let text_id = format!("{}-text", self.ids[&e.id]);
        let has_text = !e.text.trim().is_empty();
        m.insert("points".into(), Value::Array(points));
        m.insert("strokeWidth".into(), json!(l.width * 2.0));
        let dotted = e
            .extra
            .get(extra::STROKE_STYLE)
            .is_some_and(|s| s == "dotted");
        m.insert(
            "strokeStyle".into(),
            json!(["solid", "dashed", "dotted"][[l.dashed as usize, 2][dotted as usize]]),
        );
        m.insert("boundElements".into(), self.bound_text(has_text, &text_id));
        if freehand {
            m.insert("pressures".into(), json!([]));
            m.insert("simulatePressure".into(), json!(true));
            return vec![Value::Object(m)];
        }
        m.insert("lastCommittedPoint".into(), Value::Null);
        m.insert("startBinding".into(), binding(l.a.element));
        m.insert("endBinding".into(), binding(l.b.element));
        m.insert(
            "startArrowhead".into(),
            head(l.a.arrow, l.a.marker, l.open_arrow),
        );
        m.insert(
            "endArrowhead".into(),
            head(l.b.arrow, l.b.marker, l.open_arrow),
        );
        let curved = l.bends == Bends::Curved && l.path == LinePath::Straight;
        m.insert(
            "roundness".into(),
            [Value::Null, json!({ "type": 2 })][curved as usize].clone(),
        );
        m.insert("elbowed".into(), json!(l.path == LinePath::Orthogonal));
        let mut out = vec![Value::Object(m)];
        if has_text {
            let mid = path[path.len() / 2];
            let at = match path.len() % 2 {
                0 => {
                    let p = path[path.len() / 2 - 1];
                    Point::new((p.x + mid.x) / 2.0, (p.y + mid.y) / 2.0)
                }
                _ => mid,
            };
            out.push(self.text(e, &e.text, &text_id, Some(self.ids[&e.id].as_str()), at));
        }
        out
    }

    fn bound_text(&self, has_text: bool, id: &str) -> Value {
        [Value::Null, json!([{ "id": id, "type": "text" }])][has_text as usize].clone()
    }
}

/// Whether `e` is written as an Excalidraw frame: a frame, or the free container frames were read as before.
fn writes_frame(e: &Element) -> bool {
    cardinal_core::shapes::is_frame(e)
        || matches!(&e.kind, ElementKind::Shape { shape } if shape == "free_container")
}
