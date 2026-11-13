use std::collections::{BTreeMap, HashMap};

use cardinal_core::{
    extra, Bends, Diagram, DiagramKind, Element, ElementId, ElementKind, Font, Line, LineEnd,
    LinePath, Marker, Point, Rect, TextAlign,
};
use serde_json::Value;

use crate::format::{color, family_name, num, stroke, text};
use crate::{keys, Error, Scene};

/// Reads an Excalidraw scene, or the JSON Excalidraw puts on the clipboard, into an
/// [`DiagramKind::Excalidraw`] board.
///
/// Rectangles, ellipses and diamonds become the board's shapes, keeping their pen width, dash and corners, frames become containers, arrows and lines become
/// lines attached to the elements they are bound to, freehand strokes become freehand lines, and text bound to
/// a container becomes that container's label, and images become image shapes. Groups are kept by their outermost
/// group. Embeds, images whose file is missing and rotation have no Cardinal counterpart and are reported in the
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
    let mut r = Reader {
        d: Diagram::new(DiagramKind::Excalidraw, "Excalidraw"),
        ids: HashMap::new(),
        warnings: Vec::new(),
        files: root.get("files").cloned().unwrap_or(Value::Null),
    };
    let mut next = 0u32;
    for v in &live {
        let bound = !text(v, "containerId").is_empty() && text(v, "type") == "text";
        if !bound && converts(text(v, "type")) && !r.ids.contains_key(text(v, "id")) {
            next += 1;
            r.ids.insert(text(v, "id").to_string(), ElementId(next));
        }
    }
    let mut skipped = BTreeMap::<&str, usize>::new();
    let mut turned = false;
    for v in &live {
        let kind = text(v, "type");
        if kind == "text" && !text(v, "containerId").is_empty() {
            continue;
        }
        let Some(e) = r.element(v) else {
            *skipped.entry(kind).or_default() += 1;
            continue;
        };
        turned |= num(v, "angle", 0.0).abs() > 0.001 && !cardinal_core::layout::turns(&e);
        r.d.elements.push(e);
    }
    r.drop_dangling_ends();
    for v in live.iter().filter(|v| text(v, "type") == "text") {
        r.bind_text(v);
    }
    r.frames(&live);
    r.groups(&live);
    for (kind, n) in skipped {
        r.warnings.push(format!(
            "{n} {kind} element(s) left out: Cardinal has no equivalent"
        ));
    }
    if turned {
        r.warnings
            .push("rotated lines, texts and images were imported upright".into());
    }
    Ok(Scene {
        diagram: r.d,
        warnings: r.warnings,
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
    d: Diagram,
    /// Excalidraw element id to Cardinal id, for every element that converts.
    ids: HashMap<String, ElementId>,
    warnings: Vec<String>,
    /// The scene's `files`: the images its image elements show, by file id.
    files: Value,
}

fn bounds(v: &Value) -> Rect {
    Rect::new(
        num(v, "x", 0.0),
        num(v, "y", 0.0),
        num(v, "width", 0.0).max(1.0),
        num(v, "height", 0.0).max(1.0),
    )
}

/// The end of a line from an Excalidraw arrowhead name, and whether the head is drawn filled.
fn end(head: Option<&str>) -> (LineEnd, bool) {
    let mut e = LineEnd::default();
    let mut filled = false;
    match head {
        None => {}
        Some("triangle") => {
            e.arrow = true;
            filled = true;
        }
        Some("triangle_outline") => e.marker = Marker::Triangle,
        Some("diamond") => e.marker = Marker::FilledDiamond,
        Some("diamond_outline") => e.marker = Marker::Diamond,
        Some("crowfoot_one") => e.marker = Marker::One,
        Some("crowfoot_many") => e.marker = Marker::Many,
        Some("crowfoot_one_or_many") => e.marker = Marker::OneOrMany,
        Some(_) => e.arrow = true,
    }
    (e, filled)
}

impl Reader {
    fn id_of(&self, v: &Value) -> Option<ElementId> {
        self.ids.get(text(v, "id")).copied()
    }

    fn element(&self, v: &Value) -> Option<Element> {
        let id = self.id_of(v)?;
        let shape = |s: &str| ElementKind::Shape { shape: s.into() };
        let exported = v
            .get("customData")
            .and_then(|c| c.get(keys::SHAPE))
            .and_then(Value::as_str)
            .filter(|s| cardinal_core::shapes::def(s).is_some());
        let mut e = match text(v, "type") {
            "rectangle" | "ellipse" | "diamond" if exported.is_some() => {
                Element::new(id, shape(exported.unwrap_or_default()), bounds(v), "")
            }
            "rectangle" => {
                let mut r = Element::new(id, shape("sketch_rectangle"), bounds(v), "");
                if v.get("roundness").is_some_and(|r| !r.is_null()) {
                    r.extra.insert(extra::EDGES.into(), "round".into());
                }
                r
            }
            "ellipse" => Element::new(id, shape("sketch_ellipse"), bounds(v), ""),
            "diamond" => Element::new(id, shape("sketch_diamond"), bounds(v), ""),
            "frame" | "magicframe" => {
                let name = [text(v, "name"), "Frame"][text(v, "name").is_empty() as usize];
                let mut f = Element::new(id, shape("sketch_frame"), bounds(v), name);
                f.container = true;
                f
            }
            "text" => self.free_text(id, v),
            "arrow" | "line" | "freedraw" => self.line(id, v),
            "image" => {
                let pic = self
                    .files
                    .get(text(v, "fileId"))
                    .map(|f| text(f, "dataURL"))
                    .and_then(cardinal_core::Picture::from_url)?;
                let mut e = Element::new(id, shape(cardinal_core::shapes::IMAGE), bounds(v), "");
                e.picture = Some(pic);
                if v.get("roundness").is_some_and(|r| !r.is_null()) {
                    e.extra.insert(extra::EDGES.into(), "round".into());
                }
                e.crop = v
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
                e
            }
            _ => return None,
        };
        if e.line().is_none() {
            e.rotation = num(v, "angle", 0.0).to_degrees().rem_euclid(360.0);
        }
        let icon = v
            .get("customData")
            .and_then(|c| c.get(keys::ICON))
            .and_then(Value::as_str);
        if let Some(icon) = icon.filter(|_| exported.is_some()) {
            e.extra.insert(extra::ICON.into(), icon.into());
        }
        let line = e.line().is_some();
        let stroke_color = stroke(text(v, "strokeColor"));
        match &e.kind {
            ElementKind::Text => e.style.text_color = stroke_color,
            _ => e.style.border = stroke_color,
        }
        if !line && !matches!(e.kind, ElementKind::Text) {
            e.style.fill = color(text(v, "backgroundColor"));
        }
        let opacity = num(v, "opacity", 100.0);
        if opacity < 100.0 {
            e.style.alpha = Some((opacity / 100.0).clamp(0.0, 1.0));
        }
        e.locked = v.get("locked").and_then(Value::as_bool).unwrap_or(false);
        e.link = text(v, "link").to_string();
        e.extra.insert(keys::ID.into(), text(v, "id").to_string());
        keep_look(&mut e, v);
        e.extra.insert(keys::ELEMENT.into(), v.to_string());
        Some(e)
    }

    fn free_text(&self, id: ElementId, v: &Value) -> Element {
        let mut e = Element::new(id, ElementKind::Text, bounds(v), text_of(v));
        e.extra.insert(extra::TEXT_KIND.into(), "0".into());
        style_text(&mut e, v);
        e
    }

    fn line(&self, id: ElementId, v: &Value) -> Element {
        let (x, y) = (num(v, "x", 0.0), num(v, "y", 0.0));
        let points: Vec<Point> = v
            .get("points")
            .and_then(Value::as_array)
            .map(|pts| {
                pts.iter()
                    .filter_map(|p| {
                        let p = p.as_array()?;
                        Some(Point::new(
                            x + p.first()?.as_f64()? as f32,
                            y + p.get(1)?.as_f64()? as f32,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let freehand = text(v, "type") == "freedraw";
        let bound = |k: &str| {
            v.get(k)
                .and_then(|b| b.get("elementId"))
                .and_then(Value::as_str)
                .and_then(|i| self.ids.get(i).copied())
        };
        let (mut a, filled_a) = end(v.get("startArrowhead").and_then(Value::as_str));
        let (mut b, filled_b) = end(v.get("endArrowhead").and_then(Value::as_str));
        a.element = bound("startBinding");
        b.element = bound("endBinding");
        let elbowed = v.get("elbowed").and_then(Value::as_bool).unwrap_or(false);
        let round = v.get("roundness").is_some_and(|r| !r.is_null());
        let line = Line {
            a,
            b,
            points,
            dashed: matches!(text(v, "strokeStyle"), "dashed" | "dotted"),
            width: num(v, "strokeWidth", 2.0) / 2.0,
            open_arrow: !(filled_a || filled_b),
            smart: false,
            path: [LinePath::Straight, LinePath::Orthogonal][elbowed as usize],
            bends: [Bends::Sharp, Bends::Curved][(round && !elbowed && !freehand) as usize],
            jumps: false,
        };
        let first = line.points.first().copied().unwrap_or_default();
        let r = line
            .points
            .iter()
            .fold(Rect::from_points(first, first), |r, p| {
                r.union(&Rect::from_points(*p, *p))
            });
        let mut e = Element::new(id, ElementKind::Line(line), r, "");
        if freehand {
            e.extra.insert(extra::FREEHAND.into(), "1".into());
        }
        e
    }

    /// Unbinds line ends from elements that were left out, such as images whose file is missing.
    fn drop_dangling_ends(&mut self) {
        let made: std::collections::HashSet<ElementId> =
            self.d.elements.iter().map(|e| e.id).collect();
        for e in &mut self.d.elements {
            if let cardinal_core::ElementKind::Line(l) = &mut e.kind {
                l.a.element = l.a.element.filter(|id| made.contains(id));
                l.b.element = l.b.element.filter(|id| made.contains(id));
            }
        }
    }

    /// Puts a text element bound to a container into the container's label.
    fn bind_text(&mut self, v: &Value) {
        let Some(owner) = self.ids.get(text(v, "containerId")).copied() else {
            return;
        };
        let Some(e) = self.d.get_mut(owner) else {
            return;
        };
        e.set_text(text_of(v));
        style_text(e, v);
        e.extra.insert(keys::TEXT.into(), v.to_string());
    }

    /// Makes the elements inside a frame owned by the frame's container.
    fn frames(&mut self, live: &[&Value]) {
        for v in live {
            let (Some(id), Some(frame)) = (
                self.id_of(v),
                v.get("frameId")
                    .and_then(Value::as_str)
                    .and_then(|f| self.ids.get(f).copied()),
            ) else {
                continue;
            };
            if let Some(e) = self.d.get_mut(id) {
                e.owner = Some(frame);
            }
        }
    }

    /// Groups the elements that share an outermost Excalidraw group.
    fn groups(&mut self, live: &[&Value]) {
        let mut groups: BTreeMap<String, Vec<ElementId>> = BTreeMap::new();
        for v in live {
            let Some(id) = self.id_of(v) else { continue };
            let outer = v
                .get("groupIds")
                .and_then(Value::as_array)
                .and_then(|g| g.last())
                .and_then(Value::as_str);
            if let Some(g) = outer {
                groups.entry(g.to_string()).or_default().push(id);
            }
        }
        for members in groups.values().filter(|m| m.len() > 1) {
            self.d.group(members);
        }
    }
}

fn text_of(v: &Value) -> String {
    let t = v
        .get("originalText")
        .and_then(Value::as_str)
        .unwrap_or_else(|| text(v, "text"));
    t.to_string()
}

/// Copies the font, size and alignment of an Excalidraw text element onto `e`.
fn style_text(e: &mut Element, v: &Value) {
    e.style.font = Some(Font {
        family: family_name(
            v.get("fontFamily")
                .and_then(Value::as_u64)
                .unwrap_or(crate::format::family::VIRGIL),
        ),
        size: num(v, "fontSize", 20.0),
        bold: false,
        italic: false,
    });
    if e.line().is_some() || matches!(e.kind, ElementKind::Shape { .. }) {
        e.style.text_color = stroke(text(v, "strokeColor"));
    }
    e.style.align = match text(v, "textAlign") {
        "left" => Some(TextAlign::Left),
        "right" => Some(TextAlign::Right),
        "center" if matches!(e.kind, ElementKind::Text) => Some(TextAlign::Center),
        _ => None,
    };
}

/// Keeps the seed, roughness and fill style of `v` on `e`, which the sketch renderer draws it with.
fn keep_look(e: &mut Element, v: &Value) {
    if let Some(seed) = v.get("seed").and_then(Value::as_u64).filter(|s| *s > 0) {
        e.extra
            .insert(extra::SEED.into(), (seed as u32).max(1).to_string());
    }
    if let Some(r) = v.get("roughness").and_then(Value::as_f64) {
        e.extra.insert(
            extra::ROUGHNESS.into(),
            (r.round() as i64).clamp(0, 2).to_string(),
        );
    }
    let fill = text(v, "fillStyle");
    if matches!(fill, "hachure" | "cross-hatch" | "solid") {
        e.extra.insert(extra::FILL_STYLE.into(), fill.into());
    }
    let dash = text(v, "strokeStyle");
    if matches!(dash, "dashed" | "dotted") {
        e.extra.insert(extra::STROKE_STYLE.into(), dash.into());
    }
    let width = num(v, "strokeWidth", 2.0);
    if e.line().is_none() && (width - 2.0).abs() > 0.01 {
        e.extra
            .insert(extra::STROKE_WIDTH.into(), (width / 2.0).to_string());
    }
}
