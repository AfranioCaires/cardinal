use std::collections::HashMap;

use cardinal_core::{Point, Rect};

use crate::style::StyleMap;
use crate::xml::Node;

/// `mxCell` attributes that Cardinal interprets; every other attribute is preserved verbatim.
const MODELED: &[&str] = &[
    "id", "value", "style", "vertex", "edge", "parent", "source", "target",
];

/// One `mxCell`, unwrapped from its `<UserObject>` or `<object>` if it had one.
#[derive(Clone, Debug)]
pub(crate) struct Cell {
    pub id: String,
    pub value: String,
    pub style: String,
    pub vertex: bool,
    pub edge: bool,
    pub parent: Option<String>,
    pub source: Option<String>,
    pub target: Option<String>,
    pub geometry: Option<Node>,
    /// `mxCell` attributes outside [`MODELED`].
    pub other: Vec<(String, String)>,
    /// The wrapper element without its children, when the cell had one.
    pub wrapper: Option<Node>,
    /// The original element, re-emitted as is for structural cells.
    pub raw: Node,
}

impl Cell {
    /// Reads a child of `<root>`: an `mxCell` or a wrapper holding one. `None` for anything else.
    pub fn from_node(node: &Node) -> Option<Cell> {
        let (cell, wrapper) = match node.name.as_str() {
            "mxCell" => (node, None),
            _ => {
                let inner = node.child("mxCell")?;
                let mut w = node.clone();
                w.children.clear();
                (inner, Some(w))
            }
        };
        let id = wrapper
            .as_ref()
            .and_then(|w| w.attr("id"))
            .or_else(|| cell.attr("id"))
            .unwrap_or_default()
            .to_string();
        let value = match &wrapper {
            Some(w) => w.attr("label"),
            None => cell.attr("value"),
        }
        .unwrap_or_default()
        .to_string();
        let owned = |k: &str| cell.attr(k).map(str::to_string);
        Some(Cell {
            id,
            value,
            style: cell.attr("style").unwrap_or_default().to_string(),
            vertex: cell.attr("vertex") == Some("1"),
            edge: cell.attr("edge") == Some("1"),
            parent: owned("parent"),
            source: owned("source"),
            target: owned("target"),
            geometry: cell.child("mxGeometry").cloned(),
            other: cell
                .attrs
                .iter()
                .filter(|(k, _)| !MODELED.contains(&k.as_str()))
                .cloned()
                .collect(),
            wrapper,
            raw: node.clone(),
        })
    }

    /// The parsed style.
    pub fn style_map(&self) -> StyleMap {
        StyleMap::parse(&self.style)
    }

    /// Geometry child `mxPoint` with `as="{name}"`.
    pub fn geometry_point(&self, name: &str) -> Option<Point> {
        let g = self.geometry.as_ref()?;
        g.children
            .iter()
            .find(|c| c.name == "mxPoint" && c.attr("as") == Some(name))
            .map(|p| Point::new(p.num("x"), p.num("y")))
    }

    /// Waypoints from `<Array as="points">`, relative to the parent.
    pub fn waypoints(&self) -> Vec<Point> {
        let Some(g) = &self.geometry else {
            return Vec::new();
        };
        g.children
            .iter()
            .filter(|c| c.name == "Array" && c.attr("as") == Some("points"))
            .flat_map(|a| a.children.iter())
            .map(|p| Point::new(p.num("x"), p.num("y")))
            .collect()
    }

    /// Whether the geometry is `relative="1"`.
    pub fn relative(&self) -> bool {
        self.geometry
            .as_ref()
            .is_some_and(|g| g.attr("relative") == Some("1"))
    }
}

/// What a cell is for the conversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// The parentless root, usually id `0`.
    Root,
    /// A layer: a child of the root.
    Layer,
    /// A group: an invisible vertex holding other cells, read as a Cardinal group.
    Group,
    /// Any other cell that is neither vertex nor edge, kept as raw XML.
    Structural,
    /// A shape.
    Vertex,
    /// A connector.
    Edge,
    /// A label attached to an edge, folded into the line text.
    EdgeLabel,
}

/// Every cell of one page, with roles and absolute geometry.
pub(crate) struct Cells {
    pub list: Vec<Cell>,
    pub roles: Vec<Role>,
    index: HashMap<String, usize>,
}

impl Cells {
    /// Collects the cells under `<root>` and classifies them.
    pub fn new(root: &Node) -> Self {
        let list: Vec<Cell> = root.children.iter().filter_map(Cell::from_node).collect();
        let index = list
            .iter()
            .enumerate()
            .map(|(i, c)| (c.id.clone(), i))
            .collect();
        let mut cells = Cells {
            list,
            roles: Vec::new(),
            index,
        };
        let root_id = cells
            .list
            .iter()
            .find(|c| c.parent.is_none())
            .map(|c| c.id.clone());
        cells.roles = (0..cells.list.len())
            .map(|i| cells.classify(i, root_id.as_deref()))
            .collect();
        cells
    }

    fn classify(&self, i: usize, root_id: Option<&str>) -> Role {
        let c = &self.list[i];
        let Some(parent) = c.parent.as_deref() else {
            return Role::Root;
        };
        if Some(parent) == root_id {
            return Role::Layer;
        }
        if c.edge {
            return Role::Edge;
        }
        if !c.vertex {
            return Role::Structural;
        }
        if self.get(parent).is_some_and(|p| p.edge) {
            return Role::EdgeLabel;
        }
        if c.style_map().has("group") {
            return Role::Group;
        }
        Role::Vertex
    }

    /// The cell with this id.
    pub fn get(&self, id: &str) -> Option<&Cell> {
        self.index.get(id).map(|&i| &self.list[i])
    }

    /// Role of the cell with this id.
    pub fn role(&self, id: &str) -> Option<Role> {
        self.index.get(id).map(|&i| self.roles[i])
    }

    /// Absolute top-left corner of the coordinate frame children of `id` are placed in.
    pub fn origin(&self, id: Option<&str>) -> Point {
        self.origin_at(id, 0)
    }

    fn origin_at(&self, id: Option<&str>, depth: usize) -> Point {
        // Cycles in malformed files would otherwise recurse forever.
        if depth > 64 {
            return Point::default();
        }
        let Some(cell) = id.and_then(|id| self.get(id)) else {
            return Point::default();
        };
        if cell.edge {
            return self.origin_at(cell.parent.as_deref(), depth + 1);
        }
        let r = self.bounds_at(cell, depth + 1);
        Point::new(r.x, r.y)
    }

    /// Absolute bounds of a vertex or group, resolving parent offsets and relative geometry.
    pub fn bounds(&self, cell: &Cell) -> Rect {
        self.bounds_at(cell, 0)
    }

    fn bounds_at(&self, cell: &Cell, depth: usize) -> Rect {
        let Some(g) = &cell.geometry else {
            return Rect::default();
        };
        let (x, y, w, h) = (g.num("x"), g.num("y"), g.num("width"), g.num("height"));
        let parent = cell.parent.as_deref();
        let parent_vertex = parent
            .and_then(|p| self.get(p))
            .filter(|p| !p.edge && p.parent.is_some());
        let origin = self.origin_at(parent, depth + 1);
        match (cell.relative(), parent_vertex) {
            (true, Some(p)) => {
                let pr = self.bounds_at(p, depth + 1);
                let off = cell.geometry_point("offset").unwrap_or_default();
                Rect::new(pr.x + x * pr.w + off.x, pr.y + y * pr.h + off.y, w, h)
            }
            _ => Rect::new(origin.x + x, origin.y + y, w, h),
        }
    }
}
