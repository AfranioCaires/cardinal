use std::collections::{BTreeMap, HashMap};

use cardinal_core::extra::{FillStyle, StrokeStyle};
use cardinal_core::shapes::{self, Glyph};
use cardinal_core::{
    extra, Bends, Diagram, DiagramKind, Element, ElementId, ElementKind, Font, Line, LineEnd,
    LinePath, Point, Rect, TextAlign,
};
use cardinal_i18n::tr;
use serde_json::Value;

use crate::format::{
    color, family_name, line_width, num, read_head, stroke, text, DEFAULT_STROKE_WIDTH,
};
use crate::{keys, Error, Scene};

/// Reads an Excalidraw scene, or the JSON Excalidraw puts on the clipboard, into an
/// [`DiagramKind::Excalidraw`] board.
///
/// Rectangles, ellipses and diamonds become the board's shapes, keeping their pen width, dash and corners, frames become containers, arrows and lines become
/// lines attached to the elements they are bound to, freehand strokes become freehand lines, and text bound to
/// a container becomes that container's label, and images become image shapes. Groups are kept by their outermost
/// group. Embeds, images whose file is missing and the rotation of elements Cardinal cannot turn have no Cardinal counterpart and are reported in the
/// warnings.
pub fn read(input: &str) -> Result<Scene, Error> {
    let root: Value = serde_json::from_str(input).map_err(|e| Error::Json(e.to_string()))?;
    if !matches!(text(&root, "type"), "excalidraw" | "excalidraw/clipboard") {
        return Err(Error::NotExcalidraw);
    }
    let live: Vec<&Value> = root
        .get("elements")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|e| !e.get("isDeleted").and_then(Value::as_bool).unwrap_or(false))
                .collect()
        })
        .unwrap_or_default();
    let mut reader = Reader {
        diagram: Diagram::new(DiagramKind::Excalidraw, "Excalidraw"),
        ids: HashMap::new(),
        warnings: Vec::new(),
        files: root.get("files").cloned().unwrap_or(Value::Null),
    };
    let mut next = 0u32;
    for value in &live {
        let bound = !text(value, "containerId").is_empty() && text(value, "type") == "text";
        if !bound && converts(text(value, "type")) && !reader.ids.contains_key(text(value, "id")) {
            next += 1;
            reader
                .ids
                .insert(text(value, "id").to_string(), ElementId(next));
        }
    }
    let mut skipped = BTreeMap::<&str, usize>::new();
    let mut turned = false;
    for value in &live {
        let kind = text(value, "type");
        if kind == "text" && !text(value, "containerId").is_empty() {
            continue;
        }
        let Some(element) = reader.element(value) else {
            *skipped.entry(kind).or_default() += 1;
            continue;
        };
        turned |= num(value, "angle", 0.0).abs() > 0.001 && !cardinal_core::layout::turns(&element);
        reader.diagram.elements.push(element);
    }
    reader.drop_dangling_ends();
    for value in live.iter().filter(|v| text(v, "type") == "text") {
        reader.bind_text(value);
    }
    reader.frames(&live);
    reader.groups(&live);
    for (kind, count) in skipped {
        reader
            .warnings
            .push(tr!("excalidraw.left_out", n = count, kind = kind));
    }
    if turned {
        reader.warnings.push(tr!("excalidraw.upright").into());
    }
    Ok(Scene {
        diagram: reader.diagram,
        warnings: reader.warnings,
    })
}

/// Whether an Excalidraw element type becomes a Cardinal element.
fn converts(kind: &str) -> bool {
    matches!(
        kind,
        "rectangle"
            | "ellipse"
            | "diamond"
            | "text"
            | "arrow"
            | "line"
            | "freedraw"
            | "frame"
            | "magicframe"
            | "image"
    )
}

struct Reader {
    diagram: Diagram,
    /// Excalidraw element id to Cardinal id, for every element that converts.
    ids: HashMap<String, ElementId>,
    warnings: Vec<String>,
    /// The scene's `files`: the images its image elements show, by file id.
    files: Value,
}

fn bounds(value: &Value) -> Rect {
    Rect::new(
        num(value, "x", 0.0),
        num(value, "y", 0.0),
        num(value, "width", 0.0).max(1.0),
        num(value, "height", 0.0).max(1.0),
    )
}

/// The end of a line from an Excalidraw arrowhead name, and whether the head is drawn filled.
fn end(head: Option<&str>) -> (LineEnd, bool) {
    let (arrow, marker, filled) = read_head(head);
    let line_end = LineEnd {
        arrow,
        marker,
        ..LineEnd::default()
    };
    (line_end, filled)
}

/// The board's own shape drawn with glyph `glyph`.
fn board_shape(glyph: Glyph) -> &'static str {
    shapes::for_kind(DiagramKind::Excalidraw)
        .find(|d| d.glyph == glyph)
        .map_or("free_rectangle", |d| d.id)
}

/// Whether an Excalidraw element has round corners.
fn rounded(value: &Value) -> bool {
    value.get("roundness").is_some_and(|r| !r.is_null())
}

impl Reader {
    fn id_of(&self, value: &Value) -> Option<ElementId> {
        self.ids.get(text(value, "id")).copied()
    }

    fn element(&self, value: &Value) -> Option<Element> {
        let id = self.id_of(value)?;
        let shape = |s: &str| ElementKind::Shape { shape: s.into() };
        let exported = value
            .get("customData")
            .and_then(|c| c.get(keys::SHAPE))
            .and_then(Value::as_str)
            .filter(|s| cardinal_core::shapes::def(s).is_some());
        let mut element = match text(value, "type") {
            "rectangle" | "ellipse" | "diamond" if exported.is_some() => {
                Element::new(id, shape(exported.unwrap_or_default()), bounds(value), "")
            }
            "rectangle" => {
                let mut rectangle =
                    Element::new(id, shape(board_shape(Glyph::Rect)), bounds(value), "");
                if rounded(value) {
                    extra::set_rounded(&mut rectangle.extra, true);
                }
                rectangle
            }
            "ellipse" => Element::new(id, shape(board_shape(Glyph::Ellipse)), bounds(value), ""),
            "diamond" => Element::new(id, shape(board_shape(Glyph::Diamond)), bounds(value), ""),
            "frame" | "magicframe" => {
                let name = [text(value, "name"), "Frame"][text(value, "name").is_empty() as usize];
                let mut frame =
                    Element::new(id, shape(board_shape(Glyph::Frame)), bounds(value), name);
                frame.container = true;
                frame
            }
            "text" => self.free_text(id, value),
            "arrow" | "line" | "freedraw" => self.line(id, value),
            "image" => {
                let pic = self
                    .files
                    .get(text(value, "fileId"))
                    .map(|f| text(f, "dataURL"))
                    .and_then(cardinal_core::Picture::from_url)?;
                let mut image =
                    Element::new(id, shape(cardinal_core::shapes::IMAGE), bounds(value), "");
                image.picture = Some(pic);
                if rounded(value) {
                    extra::set_rounded(&mut image.extra, true);
                }
                image.crop =
                    value
                        .get("crop")
                        .filter(|c| c.is_object())
                        .map(|c| cardinal_core::Crop {
                            x: num(c, "x", 0.0),
                            y: num(c, "y", 0.0),
                            w: num(c, "width", 1.0),
                            h: num(c, "height", 1.0),
                            natural_w: num(c, "naturalWidth", 1.0),
                            natural_h: num(c, "naturalHeight", 1.0),
                        });
                image
            }
            _ => return None,
        };
        if element.line().is_none() {
            element.rotation = num(value, "angle", 0.0).to_degrees().rem_euclid(360.0);
        }
        let icon = value
            .get("customData")
            .and_then(|c| c.get(keys::ICON))
            .and_then(Value::as_str);
        if let Some(icon) = icon.filter(|_| exported.is_some()) {
            element.extra.insert(extra::ICON.into(), icon.into());
        }
        let line = element.line().is_some();
        let stroke_color = stroke(text(value, "strokeColor"));
        match &element.kind {
            ElementKind::Text => element.style.text_color = stroke_color,
            _ => element.style.border = stroke_color,
        }
        if !line && !matches!(element.kind, ElementKind::Text) {
            element.style.fill = color(text(value, "backgroundColor"));
        }
        let opacity = num(value, "opacity", 100.0);
        if opacity < 100.0 {
            element.style.alpha = Some((opacity / 100.0).clamp(0.0, 1.0));
        }
        element.locked = value
            .get("locked")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        element.link = text(value, "link").to_string();
        element
            .extra
            .insert(keys::ID.into(), text(value, "id").to_string());
        keep_look(&mut element, value);
        element
            .extra
            .insert(keys::ELEMENT.into(), value.to_string());
        Some(element)
    }

    fn free_text(&self, id: ElementId, value: &Value) -> Element {
        let mut element = Element::new(id, ElementKind::Text, bounds(value), text_of(value));
        extra::TextBox::None.store(&mut element.extra);
        style_text(&mut element, value);
        element
    }

    fn line(&self, id: ElementId, value: &Value) -> Element {
        let (x, y) = (num(value, "x", 0.0), num(value, "y", 0.0));
        let points: Vec<Point> = value
            .get("points")
            .and_then(Value::as_array)
            .map(|pts| {
                pts.iter()
                    .filter_map(|point| {
                        let coordinates = point.as_array()?;
                        Some(Point::new(
                            x + coordinates.first()?.as_f64()? as f32,
                            y + coordinates.get(1)?.as_f64()? as f32,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let freehand = text(value, "type") == "freedraw";
        let bound = |k: &str| {
            value
                .get(k)
                .and_then(|b| b.get("elementId"))
                .and_then(Value::as_str)
                .and_then(|i| self.ids.get(i).copied())
        };
        let (mut start, filled_start) = end(value.get("startArrowhead").and_then(Value::as_str));
        let (mut finish, filled_finish) = end(value.get("endArrowhead").and_then(Value::as_str));
        start.element = bound("startBinding");
        finish.element = bound("endBinding");
        let elbowed = value
            .get("elbowed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let round = rounded(value);
        let line = Line {
            a: start,
            line_end: finish,
            points,
            dashed: StrokeStyle::parse(text(value, "strokeStyle")) != StrokeStyle::Solid,
            width: line_width(num(value, "strokeWidth", DEFAULT_STROKE_WIDTH as f64)),
            open_arrow: !(filled_start || filled_finish),
            smart: false,
            path: [LinePath::Straight, LinePath::Orthogonal][elbowed as usize],
            bends: [Bends::Sharp, Bends::Curved][(round && !elbowed && !freehand) as usize],
            jumps: false,
        };
        let first = line.points.first().copied().unwrap_or_default();
        let rect = line
            .points
            .iter()
            .fold(Rect::from_points(first, first), |r, p| {
                r.union(&Rect::from_points(*p, *p))
            });
        let mut element = Element::new(id, ElementKind::Line(line), rect, "");
        if freehand {
            element.extra.insert(extra::FREEHAND.into(), "1".into());
        }
        element
    }

    /// Unbinds line ends from elements that were left out, such as images whose file is missing.
    fn drop_dangling_ends(&mut self) {
        let made: std::collections::HashSet<ElementId> =
            self.diagram.elements.iter().map(|e| e.id).collect();
        for element in &mut self.diagram.elements {
            if let cardinal_core::ElementKind::Line(line) = &mut element.kind {
                line.a.element = line.a.element.filter(|id| made.contains(id));
                line.line_end.element = line.line_end.element.filter(|id| made.contains(id));
            }
        }
    }

    /// Puts a text element bound to a container into the container's label.
    fn bind_text(&mut self, value: &Value) {
        let Some(owner) = self.ids.get(text(value, "containerId")).copied() else {
            return;
        };
        let Some(element) = self.diagram.get_mut(owner) else {
            return;
        };
        element.set_text(text_of(value));
        style_text(element, value);
        element.extra.insert(keys::TEXT.into(), value.to_string());
    }

    /// Makes the elements inside a frame owned by the frame's container.
    fn frames(&mut self, live: &[&Value]) {
        for value in live {
            let (Some(id), Some(frame)) = (
                self.id_of(value),
                value
                    .get("frameId")
                    .and_then(Value::as_str)
                    .and_then(|f| self.ids.get(f).copied()),
            ) else {
                continue;
            };
            if let Some(element) = self.diagram.get_mut(id) {
                element.owner = Some(frame);
            }
        }
    }

    /// Groups the elements that share an outermost Excalidraw group.
    fn groups(&mut self, live: &[&Value]) {
        let mut groups: BTreeMap<String, Vec<ElementId>> = BTreeMap::new();
        for value in live {
            let Some(id) = self.id_of(value) else {
                continue;
            };
            let outer = value
                .get("groupIds")
                .and_then(Value::as_array)
                .and_then(|g| g.last())
                .and_then(Value::as_str);
            if let Some(text) = outer {
                groups.entry(text.to_string()).or_default().push(id);
            }
        }
        for members in groups.values().filter(|m| m.len() > 1) {
            self.diagram.group(members);
        }
    }
}

fn text_of(value: &Value) -> String {
    let original = value
        .get("originalText")
        .and_then(Value::as_str)
        .unwrap_or_else(|| text(value, "text"));
    original.to_string()
}

/// Copies the font, size and alignment of an Excalidraw text element onto `element`.
fn style_text(element: &mut Element, value: &Value) {
    element.style.font = Some(Font {
        family: family_name(
            value
                .get("fontFamily")
                .and_then(Value::as_u64)
                .unwrap_or(crate::format::family::VIRGIL),
        ),
        size: num(value, "fontSize", 20.0),
        bold: false,
        italic: false,
    });
    if element.line().is_some() || matches!(element.kind, ElementKind::Shape { .. }) {
        element.style.text_color = stroke(text(value, "strokeColor"));
    }
    element.style.align = match text(value, "textAlign") {
        "left" => Some(TextAlign::Left),
        "right" => Some(TextAlign::Right),
        "center" if matches!(element.kind, ElementKind::Text) => Some(TextAlign::Center),
        _ => None,
    };
}

/// Keeps the seed, roughness and fill style of `value` on `element`, which the sketch renderer draws it with.
fn keep_look(element: &mut Element, value: &Value) {
    if let Some(seed) = value.get("seed").and_then(Value::as_u64).filter(|s| *s > 0) {
        element
            .extra
            .insert(extra::SEED.into(), (seed as u32).max(1).to_string());
    }
    if let Some(roughness) = value.get("roughness").and_then(Value::as_f64) {
        extra::set_roughness(
            &mut element.extra,
            (roughness.round() as i64).clamp(0, 2) as u8,
        );
    }
    if let Some(fill) = FillStyle::parse(text(value, "fillStyle")) {
        fill.store(&mut element.extra);
    }
    StrokeStyle::parse(text(value, "strokeStyle")).store(&mut element.extra);
    let width = num(value, "strokeWidth", DEFAULT_STROKE_WIDTH as f64);
    if element.line().is_none() && (width - DEFAULT_STROKE_WIDTH).abs() > 0.01 {
        element
            .extra
            .insert(extra::STROKE_WIDTH.into(), line_width(width).to_string());
    }
}
