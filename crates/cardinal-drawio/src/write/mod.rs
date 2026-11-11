use std::collections::{HashMap, HashSet};

use cardinal_core::{Diagram, ElementId, Point, Rect};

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
    for (i, (name, d)) in pages.iter().enumerate() {
        let wanted = d.extra.get(keys::PAGE_ID).cloned();
        let id = unique(&mut page_ids, wanted, format!("page-{}", i + 1));
        let mut page = Node::new("diagram").with("id", id).with("name", *name);
        page.children.push(model(d));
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
        .unwrap_or_else(|| {
            let mut candidate = fallback.clone();
            let mut n = 2;
            while used.contains(&candidate) {
                candidate = format!("{fallback}-{n}");
                n += 1;
            }
            candidate
        });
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
    pub d: &'a Diagram,
    pub used: HashSet<String>,
    pub ids: HashMap<ElementId, String>,
    pub default_layer: String,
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
            Frame::Element(eid) => self.d.get(*eid).map(|e| e.bounds),
            Frame::Edge { parent } => parent
                .as_deref()
                .and_then(|p| self.frame_rect(p, depth + 1)),
            Frame::Structural { parent, rect } => {
                let o = parent
                    .as_deref()
                    .and_then(|p| self.frame_rect(p, depth + 1))
                    .unwrap_or_default();
                Some(rect.translate(o.x, o.y))
            }
        }
    }

    /// Parent id to write for an element: its preserved parent when that still exists, else the default layer.
    pub fn parent_of(&self, e: &cardinal_core::Element) -> String {
        let own = self.ids.get(&e.id);
        e.extra
            .get(keys::PARENT)
            .filter(|p| self.frames.contains_key(*p) && Some(*p) != own)
            .cloned()
            .unwrap_or_else(|| self.default_layer.clone())
    }

    /// Whether `id` names a cell written in this diagram.
    pub fn exists(&self, id: &str) -> bool {
        self.frames.contains_key(id)
    }
}

fn model(d: &Diagram) -> Node {
    let mut m = d
        .extra
        .get(keys::MODEL)
        .and_then(|x| xml::parse(x).ok())
        .filter(|n| n.name == "mxGraphModel")
        .unwrap_or_else(|| {
            MODEL_DEFAULTS
                .iter()
                .fold(Node::new("mxGraphModel"), |n, (k, v)| n.with(k, *v))
        });
    m.children.clear();
    m.text.clear();

    let root_id = d
        .extra
        .get(keys::ROOT_ID)
        .cloned()
        .unwrap_or_else(|| "0".into());
    let mut layers = fragments(d.extra.get(keys::LAYERS));
    if layers.is_empty() {
        layers.push(
            Node::new("mxCell")
                .with("id", "1")
                .with("parent", root_id.as_str()),
        );
    }
    let structural = fragments(d.extra.get(keys::STRUCTURAL));

    let mut used = HashSet::from([root_id.clone()]);
    let mut frames = HashMap::from([(root_id.clone(), Frame::Zero)]);
    for l in &layers {
        let id = cell_id(l);
        used.insert(id.clone());
        frames.insert(id, Frame::Zero);
    }
    for s in &structural {
        let id = cell_id(s);
        used.insert(id.clone());
        let inner = inner_cell(s);
        let g = inner.child("mxGeometry");
        let rect = g.map_or_else(Rect::default, |g| {
            Rect::new(g.num("x"), g.num("y"), g.num("width"), g.num("height"))
        });
        let parent = inner.attr("parent").map(str::to_string);
        frames.insert(id, Frame::Structural { parent, rect });
    }
    let mut ids = HashMap::new();
    for e in &d.elements {
        let wanted = e.extra.get(keys::ID).cloned();
        let id = unique(&mut used, wanted, format!("c{}", e.id.0));
        let frame = match e.line() {
            Some(_) => Frame::Edge {
                parent: e.extra.get(keys::PARENT).cloned(),
            },
            None => Frame::Element(e.id),
        };
        frames.insert(id.clone(), frame);
        ids.insert(e.id, id);
    }
    let default_layer = cell_id(&layers[0]);
    let mut ctx = Ctx {
        d,
        used,
        ids,
        default_layer,
        frames,
    };

    let mut root = Node::new("root");
    root.children.push(Node::new("mxCell").with("id", root_id));
    root.children.extend(layers);
    root.children.extend(structural);
    for e in &d.elements {
        root.children.extend(cells::element(&mut ctx, e));
    }
    m.children.push(root);
    m
}

/// The id of a cell or of the wrapper around it.
pub(crate) fn cell_id(n: &Node) -> String {
    n.attr("id")
        .or_else(|| n.child("mxCell").and_then(|c| c.attr("id")))
        .unwrap_or_default()
        .to_string()
}

/// The `mxCell` itself, looking inside a `<UserObject>` or `<object>` wrapper.
pub(crate) fn inner_cell(n: &Node) -> &Node {
    match n.name.as_str() {
        "mxCell" => n,
        _ => n.child("mxCell").unwrap_or(n),
    }
}
