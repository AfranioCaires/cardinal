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

fn diagram_page(node: &Node, index: usize) -> Result<Page, Error> {
    let name = node
        .attr("name")
        .map_or_else(|| format!("Page-{}", index + 1), str::to_string);
    let id = node.attr("id");
    if let Some(model) = node.child("mxGraphModel") {
        return Ok(convert(&name, id, model));
    }
    let payload = node.text.trim();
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
    let mut diagram = Diagram::new(DiagramKind::Free, name);
    let mut approx: BTreeMap<String, usize> = BTreeMap::new();

    let mut ids = HashMap::new();
    let mut bounds = HashMap::new();
    for (cell, role) in cells.list.iter().zip(&cells.roles) {
        if matches!(role, Role::Vertex | Role::Edge | Role::Group) {
            ids.insert(cell.id.clone(), ElementId(ids.len() as u32 + 1));
        }
        if matches!(role, Role::Vertex | Role::Group) {
            bounds.insert(cell.id.clone(), cells.bounds(cell));
        }
    }
    let mut labels: HashMap<&str, Vec<&Cell>> = HashMap::new();
    for (cell, role) in cells.list.iter().zip(&cells.roles) {
        if let (Role::EdgeLabel, Some(text)) = (role, cell.parent.as_deref()) {
            labels.entry(text).or_default().push(cell);
        }
    }

    let mut layers = String::new();
    let mut structural = String::new();
    for (cell, role) in cells.list.iter().zip(&cells.roles) {
        match role {
            Role::Root => {
                diagram.extra.insert(keys::ROOT_ID.into(), cell.id.clone());
            }
            Role::Layer => layers.push_str(&cell.raw.to_xml()),
            Role::Structural => structural.push_str(&cell.raw.to_xml()),
            Role::Group => {
                let mut element =
                    Element::new(ids[&cell.id], ElementKind::Group, bounds[&cell.id], "");
                let style_map = cell.style_map();
                element.style = shape::element_style(&style_map, bounds[&cell.id], false);
                element.locked = style_map.flag("locked");
                preserve(cell, &mut element.extra);
                diagram.elements.push(element);
            }
            Role::EdgeLabel => {}
            Role::Vertex => {
                let mut element = vertex(cell, ids[&cell.id], bounds[&cell.id], &mut approx);
                let own = match &element.kind {
                    ElementKind::Shape { shape } => shape::own_sides(shape),
                    _ => None,
                };
                element.style.sides = sides::sides(&cells, cell).filter(|s| Some(*s) != own);
                diagram.elements.push(element);
            }
            Role::Edge => {
                let children = labels.get(cell.id.as_str()).map_or(&[][..], Vec::as_slice);
                let element = edge_element(&cells, cell, &ids, &bounds, children, &mut approx);
                diagram.elements.push(element);
            }
        }
    }

    hold(&cells, &ids, &mut diagram);
    read_layers(&cells, &mut diagram);
    for element in diagram.elements.iter_mut() {
        if let Some(link) = element.extra.remove(&format!("{}link", keys::WRAPPER_ATTR)) {
            element.link = link;
        }
    }

    let mut attrs = model.clone();
    attrs.children.clear();
    diagram.extra.insert(keys::MODEL.into(), attrs.to_xml());
    if let Some(id) = page_id {
        diagram.extra.insert(keys::PAGE_ID.into(), id.to_string());
    }
    for (key, xml) in [(keys::LAYERS, layers), (keys::STRUCTURAL, structural)] {
        if !xml.is_empty() {
            diagram.extra.insert(key.into(), xml);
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
        diagram,
        warnings,
    }
}

/// Gives every element read from a cell inside a group or vertex that holder as its owner, and marks holding vertices as containers.
fn hold(cells: &Cells, ids: &HashMap<String, ElementId>, diagram: &mut Diagram) {
    let owners: Vec<Option<ElementId>> = diagram
        .elements
        .iter()
        .map(|element| {
            let text = element.extra.get(keys::PARENT)?;
            cells
                .role(text)
                .filter(|r| matches!(r, Role::Vertex | Role::Group))
                .and_then(|_| ids.get(text).copied())
        })
        .collect();
    let holders: std::collections::HashSet<ElementId> = owners.iter().flatten().copied().collect();
    for (element, owner) in diagram.elements.iter_mut().zip(owners) {
        element.owner = owner;
        let styled = element
            .extra
            .get(keys::STYLE)
            .map(|s| crate::style::StyleMap::parse(s))
            .is_some_and(|s| s.flag("container") || s.has("swimlane"));
        element.container = element.kind.is_box() && (styled || holders.contains(&element.id));
    }
}

/// Fills [`Diagram::layers`] when the page has more than one layer, and puts each element on the layer its cell lives in.
fn read_layers(cells: &Cells, diagram: &mut Diagram) {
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
    diagram.layers = found
        .iter()
        .enumerate()
        .map(|(i, cell)| {
            let name = Some(cell.value.trim())
                .filter(|v| !v.is_empty())
                .map_or_else(|| format!("Layer {}", i + 1), str::to_string);
            let mut layer = Layer::new(LayerId(i as u32 + 1), name);
            layer.hidden = cell.other.iter().any(|(k, v)| k == "visible" && v == "0");
            layer.locked = cell.style_map().flag("locked");
            layer
                .extra
                .insert(keys::LAYER_CELL.into(), cell.raw.to_xml());
            layer
        })
        .collect();
    let index: HashMap<&str, usize> = found
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.as_str(), i))
        .collect();
    for element in diagram.elements.iter_mut() {
        let mut at = element.extra.get(keys::PARENT).cloned();
        for _ in 0..64 {
            let Some(id) = at.take() else { break };
            if let Some(i) = index.get(id.as_str()) {
                element.layer = (*i > 0).then_some(LayerId(*i as u32 + 1));
                break;
            }
            at = cells.get(&id).and_then(|c| c.parent.clone());
        }
    }
}

fn vertex(cell: &Cell, id: ElementId, rect: Rect, approx: &mut BTreeMap<String, usize>) -> Element {
    let style_map = cell.style_map();
    // Service icons are written with their picture too, for draw.io to show, but come back as icons.
    let ours = style_map
        .get(cardinal_core::codec::SHAPE_KEY)
        .is_none_or(|v| v == cardinal_core::shapes::IMAGE);
    let picture = style_map
        .get("image")
        .filter(|_| ours && style_map.get(cardinal_core::codec::ICON_KEY).is_none())
        .and_then(shape::picture);
    let (shape, note) = match picture {
        Some(_) => (cardinal_core::shapes::IMAGE, None),
        None => shape::shape_for(&style_map),
    };
    if let Some(note) = note {
        let what = match note {
            Approx::Image => tr!("drawio.linked_image").to_string(),
            Approx::Shape(name) => tr!("drawio.shape_as", name = name, shape = shape),
        };
        *approx.entry(what).or_default() += 1;
    }
    let rounded = shape::rounded_glyph(shape);
    let mut element = Element::new(
        id,
        ElementKind::Shape {
            shape: shape.to_string(),
        },
        rect,
        String::new(),
    );
    element.style = shape::element_style(&style_map, rect, rounded);
    element.picture = picture;
    element.locked = style_map.flag("locked");
    element.rotation = style_map.num("rotation").unwrap_or(0.0).rem_euclid(360.0);
    if let Some(icon) = style_map.get(cardinal_core::codec::ICON_KEY) {
        element
            .extra
            .insert(cardinal_core::extra::ICON.into(), icon.to_string());
    }
    preserve(cell, &mut element.extra);
    if cell.relative() {
        if let Some(off) = cell.geometry_point("offset") {
            element.extra.insert(
                keys::OFFSET.into(),
                format!("{},{}", crate::style::num(off.x), crate::style::num(off.y)),
            );
        }
    }
    set_label(cell, &mut element);
    element
}

fn edge_element(
    cells: &Cells,
    cell: &Cell,
    ids: &HashMap<String, ElementId>,
    bounds: &HashMap<String, Rect>,
    children: &[&Cell],
    approx: &mut BTreeMap<String, usize>,
) -> Element {
    let style_map = cell.style_map();
    let mut element = Element::new(ids[&cell.id], ElementKind::Text, Rect::default(), "");
    preserve(cell, &mut element.extra);
    let mut line = edge::line(cells, cell, ids, bounds, &mut element.extra);
    let (_, unknown) = edge_codec::decor(&style_map);
    for name in unknown {
        *approx
            .entry(tr!("drawio.arrow_as", name = name))
            .or_default() += 1;
    }
    set_label(cell, &mut element);
    let folded = edge::labels(std::mem::take(&mut element.text), children);
    element.text = folded.text;
    line.a.label = folded.a;
    line.line_end.label = folded.b;
    for (slot, xml) in folded.raw {
        element
            .extra
            .insert(format!("{}{slot}", keys::LABEL_CELL), xml);
    }
    element.style = shape::element_style(&style_map, Rect::default(), false);
    element.locked = style_map.flag("locked");
    element.kind = ElementKind::Line(line);
    element
}

fn set_label(cell: &Cell, element: &mut Element) {
    let text = edge::label_text(cell);
    if cell.style_map().flag("html") {
        let (rich, spans) = label::html_to_rich(&cell.value);
        element.rich = (!spans.is_empty()).then_some(cardinal_core::RichText { text: rich, spans });
    }
    if text != cell.value {
        element
            .extra
            .insert(keys::VALUE_HTML.into(), cell.value.clone());
    }
    element.text = text;
}

/// Stores the cell data Cardinal does not model in `extra`.
fn preserve(cell: &Cell, extra: &mut BTreeMap<String, String>) {
    extra.insert(keys::ID.into(), cell.id.clone());
    if let Some(parent) = &cell.parent {
        extra.insert(keys::PARENT.into(), parent.clone());
    }
    if !cell.style.is_empty() {
        extra.insert(keys::STYLE.into(), cell.style.clone());
    }
    if let Some(wrapper) = &cell.wrapper {
        extra.insert(keys::WRAPPER.into(), wrapper.name.clone());
        for (k, v) in wrapper
            .attrs
            .iter()
            .filter(|(k, _)| k != "id" && k != "label")
        {
            extra.insert(format!("{}{k}", keys::WRAPPER_ATTR), v.clone());
        }
    }
    for (k, v) in &cell.other {
        extra.insert(format!("{}{k}", keys::CELL_ATTR), v.clone());
    }
    let Some(node) = &cell.geometry else { return };
    for (k, text) in &node.attrs {
        if !matches!(k.as_str(), "x" | "y" | "width" | "height" | "as") {
            extra.insert(format!("{}{k}", keys::GEOMETRY_ATTR), text.clone());
        }
    }
    let unmodeled: String = node
        .children
        .iter()
        .filter(|ch| !modeled_geometry_child(ch, cell))
        .map(Node::to_xml)
        .collect();
    if !unmodeled.is_empty() {
        extra.insert(keys::GEOMETRY_XML.into(), unmodeled);
    }
}

fn modeled_geometry_child(ch: &Node, cell: &Cell) -> bool {
    match (ch.name.as_str(), ch.attr("as")) {
        ("Array", Some("points")) => cell.edge,
        ("mxPoint", Some("sourcePoint" | "targetPoint")) => cell.edge,
        ("mxPoint", Some("offset")) => !cell.edge && cell.relative(),
        _ => false,
    }
}
