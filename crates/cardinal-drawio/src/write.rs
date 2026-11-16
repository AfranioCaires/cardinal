use std::collections::{HashMap, HashSet};

use cardinal_core::{Diagram, ElementId, Point, Rect};

use cardinal_core::codec::unique_name;

use crate::codec::{cell_id, unwrap};
use crate::keys;
use crate::xml::{self, Node};

/// Vertex and edge cells for Cardinal elements.
mod cells;
/// Generated draw.io styles and the overrides applied to preserved ones.
mod styles;

/// Default `<mxGraphModel>` attributes for diagrams that did not come from draw.io.
const MODEL_DEFAULTS: &[(&str, &str)] = &[
    ("dx", "1000"),
    ("dy", "800"),
    ("grid", "1"),
    ("gridSize", "10"),
    ("guides", "1"),
    ("tooltips", "1"),
    ("connect", "1"),
    ("arrows", "1"),
    ("fold", "1"),
    ("page", "1"),
    ("pageScale", "1"),
    ("pageWidth", "850"),
    ("pageHeight", "1100"),
    ("math", "0"),
    ("shadow", "0"),
];

/// Writes diagrams as an uncompressed `<mxfile>`, one `<diagram>` page per `(name, diagram)` pair.
///
/// Elements read from draw.io are written back from their preserved style, id, parent and other
/// cell data, with only the properties Cardinal models overridden; other elements get a generated
/// style close to their Cardinal look.
pub fn write(pages: &[(&str, &Diagram)]) -> String {
    let mut file = Node::new("mxfile")
        .with("host", "Cardinal")
        .with("type", "device")
        .with("pages", pages.len().to_string());
    let mut page_ids = HashSet::new();
    for (i, (name, diagram)) in pages.iter().enumerate() {
        let wanted = diagram.extra.get(keys::PAGE_ID).cloned();
        let id = unique(&mut page_ids, wanted, format!("page-{}", i + 1));
        let mut page = Node::new("diagram").with("id", id).with("name", *name);
        page.children.push(model(diagram));
        file.children.push(page);
    }
    let mut out = String::new();
    file.write(&mut out, 0);
    out
}

/// Returns `wanted` if it is free, else `fallback` made unique with a numeric suffix, and records it.
pub(crate) fn unique(
    used: &mut HashSet<String>,
    wanted: Option<String>,
    fallback: String,
) -> String {
    let id = wanted
        .filter(|w| !w.is_empty() && !used.contains(w))
        .unwrap_or_else(|| unique_name(&fallback, "-", |n| used.contains(n)));
    used.insert(id.clone());
    id
}

/// Parses a sequence of preserved cells stored as concatenated XML.
fn fragments(xml: Option<&String>) -> Vec<Node> {
    let Some(xml) = xml.filter(|x| !x.trim().is_empty()) else {
        return Vec::new();
    };
    xml::parse(&format!("<cells>{xml}</cells>"))
        .map(|n| n.children)
        .unwrap_or_default()
}

/// Where children of a cell are positioned, for converting absolute bounds back to relative ones.
enum Frame {
    /// The root or a layer: absolute coordinates.
    Zero,
    /// A Cardinal element; its current bounds are the frame.
    Element(ElementId),
    /// A preserved structural cell, positioned relative to its own parent.
    Structural { parent: Option<String>, rect: Rect },
    /// An edge, whose children use the frame of the edge's parent.
    Edge { parent: Option<String> },
}

/// Shared state while writing one diagram.
pub(crate) struct Ctx<'a> {
    pub diagram: &'a Diagram,
    pub used: HashSet<String>,
    pub ids: HashMap<ElementId, String>,
    pub default_layer: String,
    /// Cell ids of [`Diagram::layers`], in the same order; empty when the diagram has no layers of its own.
    layer_ids: Vec<String>,
    frames: HashMap<String, Frame>,
}

impl Ctx<'_> {
    /// Absolute origin of the frame `id` places its children in.
    pub fn origin(&self, id: &str) -> Point {
        self.frame_rect(id, 0)
            .map_or_else(Point::default, |r| Point::new(r.x, r.y))
    }

    /// Absolute bounds of a vertex frame, `None` for layers and edges.
    pub fn frame_bounds(&self, id: &str) -> Option<Rect> {
        match self.frames.get(id)? {
            Frame::Zero | Frame::Edge { .. } => None,
            _ => self.frame_rect(id, 0),
        }
    }

    fn frame_rect(&self, id: &str, depth: usize) -> Option<Rect> {
        // Guards against parent cycles in hand-edited files.
        if depth > 64 {
            return None;
        }
        match self.frames.get(id)? {
            Frame::Zero => Some(Rect::default()),
            Frame::Element(eid) => self.diagram.get(*eid).map(|e| e.bounds),
            Frame::Edge { parent } => parent
                .as_deref()
                .and_then(|p| self.frame_rect(p, depth + 1)),
            Frame::Structural { parent, rect } => {
                let origin = parent
                    .as_deref()
                    .and_then(|p| self.frame_rect(p, depth + 1))
                    .unwrap_or_default();
                Some(rect.translate(origin.x, origin.y))
            }
        }
    }

    /// Parent id to write for an element: its owner, else its preserved parent when that is a structural cell
    /// that still exists, else its layer, else its preserved layer, else the default layer.
    pub fn parent_of(&self, element: &cardinal_core::Element) -> String {
        if let Some(owner) = element.owner.and_then(|o| self.ids.get(&o)) {
            return owner.clone();
        }
        let own = self.ids.get(&element.id);
        let preserved = element
            .extra
            .get(keys::PARENT)
            .filter(|p| Some(*p) != own)
            .and_then(|p| self.frames.get(p).map(|f| (p, f)));
        if let Some((text, Frame::Structural { .. })) = preserved {
            return text.clone();
        }
        if let Some(layer) = self.layer_ids.get(self.diagram.layer_index(element)) {
            return layer.clone();
        }
        match preserved {
            Some((parent, Frame::Zero)) => parent.clone(),
            _ => self.default_layer.clone(),
        }
    }

    /// Whether `id` names a cell written in this diagram.
    pub fn exists(&self, id: &str) -> bool {
        self.frames.contains_key(id)
    }
}

/// The `<mxGraphModel>` of diagram `diagram`.
pub(crate) fn model(diagram: &Diagram) -> Node {
    let mut node = diagram
        .extra
        .get(keys::MODEL)
        .and_then(|x| xml::parse(x).ok())
        .filter(|n| n.name == "mxGraphModel")
        .unwrap_or_else(|| {
            MODEL_DEFAULTS
                .iter()
                .fold(Node::new("mxGraphModel"), |n, (k, v)| n.with(k, *v))
        });
    node.children.clear();
    node.text.clear();

    let root_id = diagram
        .extra
        .get(keys::ROOT_ID)
        .cloned()
        .unwrap_or_else(|| "0".into());
    let mut layers = if diagram.layers.is_empty() {
        fragments(diagram.extra.get(keys::LAYERS))
    } else {
        Vec::new()
    };
    let mut used = HashSet::from([root_id.clone()]);
    let mut layer_ids = Vec::new();
    for (i, layer) in diagram.layers.iter().enumerate() {
        let cell = fragments(layer.extra.get(keys::LAYER_CELL))
            .into_iter()
            .next();
        let wanted = cell.as_ref().map(|c| cell_id(c).to_string());
        let id = unique(&mut used, wanted, format!("layer-{}", i + 1));
        layers.push(layer_cell(cell, &id, &root_id, layer));
        layer_ids.push(id);
    }
    if layers.is_empty() {
        layers.push(
            Node::new("mxCell")
                .with("id", "1")
                .with("parent", root_id.as_str()),
        );
    }
    let structural = fragments(diagram.extra.get(keys::STRUCTURAL));

    let mut frames = HashMap::from([(root_id.clone(), Frame::Zero)]);
    for layer in &layers {
        let id = cell_id(layer).to_string();
        used.insert(id.clone());
        frames.insert(id, Frame::Zero);
    }
    for cell in &structural {
        let id = cell_id(cell).to_string();
        used.insert(id.clone());
        let inner = unwrap(cell).map_or(cell, |(c, _)| c);
        let geometry = inner.child("mxGeometry");
        let rect = geometry.map_or_else(Rect::default, |g| {
            Rect::new(g.num("x"), g.num("y"), g.num("width"), g.num("height"))
        });
        let parent = inner.attr("parent").map(str::to_string);
        frames.insert(id, Frame::Structural { parent, rect });
    }
    let mut ids = HashMap::new();
    for element in &diagram.elements {
        let wanted = element.extra.get(keys::ID).cloned();
        let id = unique(&mut used, wanted, format!("c{}", element.id.0));
        let frame = match element.line() {
            Some(_) => Frame::Edge {
                parent: element.extra.get(keys::PARENT).cloned(),
            },
            None => Frame::Element(element.id),
        };
        frames.insert(id.clone(), frame);
        ids.insert(element.id, id);
    }
    let default_layer = cell_id(&layers[0]).to_string();
    let mut ctx = Ctx {
        diagram,
        used,
        ids,
        default_layer,
        layer_ids,
        frames,
    };

    let mut root = Node::new("root");
    root.children.push(Node::new("mxCell").with("id", root_id));
    root.children.extend(layers);
    root.children.extend(structural);
    for element in &diagram.elements {
        root.children.extend(cells::element(&mut ctx, element));
    }
    node.children.push(root);
    node
}

/// The cell for layer `layer`, based on the cell it was read from when there is one.
fn layer_cell(read: Option<Node>, id: &str, root: &str, layer: &cardinal_core::Layer) -> Node {
    let mut node = read.unwrap_or_else(|| Node::new("mxCell"));
    node.set("id", id);
    node.set("parent", root);
    node.set("value", layer.name.as_str());
    if layer.hidden {
        node.set("visible", "0");
    } else {
        node.unset("visible");
    }
    let mut style = crate::style::StyleMap::parse(node.attr("style").unwrap_or_default());
    if layer.locked {
        style.set("locked", "1");
    } else {
        style.remove("locked");
    }
    let style = style.to_string();
    if style.is_empty() {
        node.unset("style");
    } else {
        node.set("style", style);
    }
    node
}
