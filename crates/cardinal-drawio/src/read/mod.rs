use std::collections::{BTreeMap, HashMap};

use cardinal_core::{Diagram, DiagramKind, Element, ElementId, ElementKind, Layer, LayerId, Rect};
use cardinal_i18n::{tr, tr_n};

use crate::codec::shape::{self, Approx};
use crate::codec::{edge as edge_codec, label};
use crate::xml::{self, Node};
use crate::{decode, keys, Error, Page};

/// Cell collection, classification and absolute geometry.
mod cells;
/// Edges into lines: ends, waypoints and folded labels.
mod edge;
/// Partial borders and the row and column rules of draw.io tables.
mod sides;

use cells::{Cell, Cells, Role};

/// Reads draw.io content into one [`Page`] per `<diagram>`.
///
/// Accepts a whole `<mxfile>` (pages stored as XML or compressed), a lone `<diagram>`, a bare
/// `<mxGraphModel>` and clipboard data, which may be URL encoded. Content that can only be
/// approximated produces warnings on its page rather than an error.
pub fn read(input: &str) -> Result<Vec<Page>, Error> {
    let text = input.trim_start_matches('\u{feff}').trim();
    if text.starts_with('%') {
        let decoded = decode::url(text).map_err(Error::Xml)?;
        return read(&decoded);
    }
    let root = xml::parse(text)?;
    match root.name.as_str() {
        "mxfile" => root
            .children
            .iter()
            .filter(|c| c.name == "diagram")
            .enumerate()
            .map(|(i, d)| diagram_page(d, i))
            .collect(),
        "diagram" => Ok(vec![diagram_page(&root, 0)?]),
        "mxGraphModel" => Ok(vec![convert("Page-1", None, &root)]),
        other => Err(Error::NotDrawio(other.to_string())),
    }
}

fn diagram_page(d: &Node, index: usize) -> Result<Page, Error> {
    let name = d
        .attr("name")
        .map_or_else(|| format!("Page-{}", index + 1), str::to_string);
    let id = d.attr("id");
    if let Some(model) = d.child("mxGraphModel") {
        return Ok(convert(&name, id, model));
    }
    let payload = d.text.trim();
    if payload.is_empty() {
        return Ok(convert(&name, id, &Node::new("mxGraphModel")));
    }
    let fail = |reason: String| Error::Compressed {
        page: name.clone(),
        reason,
    };
    let inner = decode::compressed(payload).map_err(fail)?;
    let model = xml::parse(&inner).map_err(|e| fail(e.to_string()))?;
    Ok(convert(&name, id, &model))
}

/// Converts one `<mxGraphModel>` into a page.
fn convert(name: &str, page_id: Option<&str>, model: &Node) -> Page {
    let empty = Node::new("root");
    let cells = Cells::new(model.child("root").unwrap_or(&empty));
    let mut d = Diagram::new(DiagramKind::Free, name);
    let mut approx: BTreeMap<String, usize> = BTreeMap::new();

    let mut ids = HashMap::new();
    let mut bounds = HashMap::new();
    for (c, role) in cells.list.iter().zip(&cells.roles) {
        if matches!(role, Role::Vertex | Role::Edge | Role::Group) {
            ids.insert(c.id.clone(), ElementId(ids.len() as u32 + 1));
        }
        if matches!(role, Role::Vertex | Role::Group) {
            bounds.insert(c.id.clone(), cells.bounds(c));
        }
    }
    let mut labels: HashMap<&str, Vec<&Cell>> = HashMap::new();
    for (c, role) in cells.list.iter().zip(&cells.roles) {
        if let (Role::EdgeLabel, Some(p)) = (role, c.parent.as_deref()) {
            labels.entry(p).or_default().push(c);
        }
    }

    let mut layers = String::new();
    let mut structural = String::new();
    for (c, role) in cells.list.iter().zip(&cells.roles) {
        match role {
            Role::Root => {
                d.extra.insert(keys::ROOT_ID.into(), c.id.clone());
            }
            Role::Layer => layers.push_str(&c.raw.to_xml()),
            Role::Structural => structural.push_str(&c.raw.to_xml()),
            Role::Group => {
                let mut e = Element::new(ids[&c.id], ElementKind::Group, bounds[&c.id], "");
                let s = c.style_map();
                e.style = shape::element_style(&s, bounds[&c.id], false);
                e.locked = s.flag("locked");
                preserve(c, &mut e.extra);
                d.elements.push(e);
            }
            Role::EdgeLabel => {}
            Role::Vertex => {
                let mut e = vertex(c, ids[&c.id], bounds[&c.id], &mut approx);
                let own = match &e.kind {
                    ElementKind::Shape { shape } => shape::own_sides(shape),
                    _ => None,
                };
                e.style.sides = sides::sides(&cells, c).filter(|s| Some(*s) != own);
                d.elements.push(e);
            }
            Role::Edge => {
                let children = labels.get(c.id.as_str()).map_or(&[][..], Vec::as_slice);
                let e = edge_element(&cells, c, &ids, &bounds, children, &mut approx);
                d.elements.push(e);
            }
        }
    }

    hold(&cells, &ids, &mut d);
    read_layers(&cells, &mut d);
    for e in d.elements.iter_mut() {
        if let Some(link) = e.extra.remove(&format!("{}link", keys::WRAPPER_ATTR)) {
            e.link = link;
        }
    }

    let mut attrs = model.clone();
    attrs.children.clear();
    d.extra.insert(keys::MODEL.into(), attrs.to_xml());
    if let Some(id) = page_id {
        d.extra.insert(keys::PAGE_ID.into(), id.to_string());
    }
    for (key, xml) in [(keys::LAYERS, layers), (keys::STRUCTURAL, structural)] {
        if !xml.is_empty() {
            d.extra.insert(key.into(), xml);
        }
    }
    let warnings = approx
        .into_iter()
        .map(|(what, n)| {
            tr!(
                "drawio.approximated",
                what = what,
                cells = tr_n!("drawio.cells", n)
            )
        })
        .collect();
    Page {
        name: name.to_string(),
        diagram: d,
        warnings,
    }
}

/// Gives every element read from a cell inside a group or vertex that holder as its owner, and marks holding vertices as containers.
fn hold(cells: &Cells, ids: &HashMap<String, ElementId>, d: &mut Diagram) {
    let owners: Vec<Option<ElementId>> = d
        .elements
        .iter()
        .map(|e| {
            let p = e.extra.get(keys::PARENT)?;
            cells
                .role(p)
                .filter(|r| matches!(r, Role::Vertex | Role::Group))
                .and_then(|_| ids.get(p).copied())
        })
        .collect();
    let holders: std::collections::HashSet<ElementId> = owners.iter().flatten().copied().collect();
    for (e, owner) in d.elements.iter_mut().zip(owners) {
        e.owner = owner;
        let styled = e
            .extra
            .get(keys::STYLE)
            .map(|s| crate::style::StyleMap::parse(s))
            .is_some_and(|s| s.flag("container") || s.has("swimlane"));
        e.container = e.kind.is_box() && (styled || holders.contains(&e.id));
    }
}

/// Fills [`Diagram::layers`] when the page has more than one layer, and puts each element on the layer its cell lives in.
fn read_layers(cells: &Cells, d: &mut Diagram) {
    let found: Vec<&Cell> = cells
        .list
        .iter()
        .zip(&cells.roles)
        .filter(|(_, r)| **r == Role::Layer)
        .map(|(c, _)| c)
        .collect();
    if found.len() < 2 {
        return;
    }
    d.layers = found
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let name = Some(c.value.trim())
                .filter(|v| !v.is_empty())
                .map_or_else(|| format!("Layer {}", i + 1), str::to_string);
            let mut l = Layer::new(LayerId(i as u32 + 1), name);
            l.hidden = c.other.iter().any(|(k, v)| k == "visible" && v == "0");
            l.locked = c.style_map().flag("locked");
            l.extra.insert(keys::LAYER_CELL.into(), c.raw.to_xml());
            l
        })
        .collect();
    let index: HashMap<&str, usize> = found
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.as_str(), i))
        .collect();
    for e in d.elements.iter_mut() {
        let mut at = e.extra.get(keys::PARENT).cloned();
        for _ in 0..64 {
            let Some(id) = at.take() else { break };
            if let Some(i) = index.get(id.as_str()) {
                e.layer = (*i > 0).then_some(LayerId(*i as u32 + 1));
                break;
            }
            at = cells.get(&id).and_then(|c| c.parent.clone());
        }
    }
}

fn vertex(c: &Cell, id: ElementId, r: Rect, approx: &mut BTreeMap<String, usize>) -> Element {
    let s = c.style_map();
    // Service icons are written with their picture too, for draw.io to show, but come back as icons.
    let ours = s
        .get(cardinal_core::codec::SHAPE_KEY)
        .is_none_or(|v| v == cardinal_core::shapes::IMAGE);
    let picture = s
        .get("image")
        .filter(|_| ours && s.get(cardinal_core::codec::ICON_KEY).is_none())
        .and_then(shape::picture);
    let (shape, note) = match picture {
        Some(_) => (cardinal_core::shapes::IMAGE, None),
        None => shape::shape_for(&s),
    };
    if let Some(note) = note {
        let what = match note {
            Approx::Image => tr!("drawio.linked_image").to_string(),
            Approx::Shape(n) => tr!("drawio.shape_as", name = n, shape = shape),
        };
        *approx.entry(what).or_default() += 1;
    }
    let rounded = shape::rounded_glyph(shape);
    let mut e = Element::new(
        id,
        ElementKind::Shape {
            shape: shape.to_string(),
        },
        r,
        String::new(),
    );
    e.style = shape::element_style(&s, r, rounded);
    e.picture = picture;
    e.locked = s.flag("locked");
    e.rotation = s.num("rotation").unwrap_or(0.0).rem_euclid(360.0);
    if let Some(icon) = s.get(cardinal_core::codec::ICON_KEY) {
        e.extra
            .insert(cardinal_core::extra::ICON.into(), icon.to_string());
    }
    preserve(c, &mut e.extra);
    if c.relative() {
        if let Some(off) = c.geometry_point("offset") {
            e.extra.insert(
                keys::OFFSET.into(),
                format!("{},{}", crate::style::num(off.x), crate::style::num(off.y)),
            );
        }
    }
    set_label(c, &mut e);
    e
}

fn edge_element(
    cells: &Cells,
    c: &Cell,
    ids: &HashMap<String, ElementId>,
    bounds: &HashMap<String, Rect>,
    children: &[&Cell],
    approx: &mut BTreeMap<String, usize>,
) -> Element {
    let s = c.style_map();
    let mut e = Element::new(ids[&c.id], ElementKind::Text, Rect::default(), "");
    preserve(c, &mut e.extra);
    let mut line = edge::line(cells, c, ids, bounds, &mut e.extra);
    let (_, unknown) = edge_codec::decor(&s);
    for name in unknown {
        *approx
            .entry(tr!("drawio.arrow_as", name = name))
            .or_default() += 1;
    }
    set_label(c, &mut e);
    let folded = edge::labels(std::mem::take(&mut e.text), children);
    e.text = folded.text;
    line.a.label = folded.a;
    line.b.label = folded.b;
    for (slot, xml) in folded.raw {
        e.extra.insert(format!("{}{slot}", keys::LABEL_CELL), xml);
    }
    e.style = shape::element_style(&s, Rect::default(), false);
    e.locked = s.flag("locked");
    e.kind = ElementKind::Line(line);
    e
}

fn set_label(c: &Cell, e: &mut Element) {
    let text = edge::label_text(c);
    if c.style_map().flag("html") {
        let (rich, spans) = label::html_to_rich(&c.value);
        e.rich = (!spans.is_empty()).then_some(cardinal_core::RichText { text: rich, spans });
    }
    if text != c.value {
        e.extra.insert(keys::VALUE_HTML.into(), c.value.clone());
    }
    e.text = text;
}

/// Stores the cell data Cardinal does not model in `extra`.
fn preserve(c: &Cell, extra: &mut BTreeMap<String, String>) {
    extra.insert(keys::ID.into(), c.id.clone());
    if let Some(p) = &c.parent {
        extra.insert(keys::PARENT.into(), p.clone());
    }
    if !c.style.is_empty() {
        extra.insert(keys::STYLE.into(), c.style.clone());
    }
    if let Some(w) = &c.wrapper {
        extra.insert(keys::WRAPPER.into(), w.name.clone());
        for (k, v) in w.attrs.iter().filter(|(k, _)| k != "id" && k != "label") {
            extra.insert(format!("{}{k}", keys::WRAPPER_ATTR), v.clone());
        }
    }
    for (k, v) in &c.other {
        extra.insert(format!("{}{k}", keys::CELL_ATTR), v.clone());
    }
    let Some(g) = &c.geometry else { return };
    for (k, v) in &g.attrs {
        if !matches!(k.as_str(), "x" | "y" | "width" | "height" | "as") {
            extra.insert(format!("{}{k}", keys::GEOMETRY_ATTR), v.clone());
        }
    }
    let unmodeled: String = g
        .children
        .iter()
        .filter(|ch| !modeled_geometry_child(ch, c))
        .map(Node::to_xml)
        .collect();
    if !unmodeled.is_empty() {
        extra.insert(keys::GEOMETRY_XML.into(), unmodeled);
    }
}

fn modeled_geometry_child(ch: &Node, c: &Cell) -> bool {
    match (ch.name.as_str(), ch.attr("as")) {
        ("Array", Some("points")) => c.edge,
        ("mxPoint", Some("sourcePoint" | "targetPoint")) => c.edge,
        ("mxPoint", Some("offset")) => !c.edge && c.relative(),
        _ => false,
    }
}
