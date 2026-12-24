use std::collections::{HashMap, HashSet};

use cardinal_core::extra::{self, eraser as keys, FlowDirection};
use cardinal_core::{
    shapes, Diagram, DiagramKind, Element, ElementId, ElementKind, LinePath, Point,
};

use super::lex::{self, Named, Node, Statement};
use super::{
    after_colon, bracket, connector, draw_connector, names, props_of, quote_name, style, Context,
    EraserKind, Look,
};
use crate::mermaid_kinds::{add, lines, shape_of};

/// Flow chart shapes and the shape each is drawn with. The first Eraser shape of a Cardinal shape is the one written.
const SHAPES: &[(&str, &str)] = &[
    ("rectangle", "flow_process"),
    ("oval", "flow_terminator"),
    ("diamond", "flow_decision"),
    ("document", "flow_document"),
    ("circle", "flow_connector"),
    ("ellipse", "flow_ellipse"),
    ("ellipse", "free_circle"),
    ("cylinder", "free_cylinder"),
    ("hexagon", "free_hexagon"),
    ("parallelogram", "flow_parallelogram"),
    ("trapezoid", "flow_trapezoid"),
    ("star", "flow_star"),
    ("triangle", "flow_triangle"),
    ("triangle", "free_triangle"),
    ("diamond", "free_diamond"),
    ("document", "free_document"),
    ("rectangle", "free_rectangle"),
    ("cylinder", "sys_database"),
];

const NODE: &str = "flow_process";
const SERVICE: &str = "sys_service";

/// The shapes nodes and groups of `kind` are drawn with by default.
fn defaults(kind: EraserKind) -> (&'static str, &'static str) {
    match kind {
        EraserKind::CloudArchitecture => (SERVICE, "sys_zone"),
        _ => (NODE, "free_container"),
    }
}

/// The shape a node of `kind` with `look` is drawn with.
fn shape_for(kind: EraserKind, look: &Look) -> &'static str {
    if kind != EraserKind::CloudArchitecture {
        let written = look.shape.as_deref().unwrap_or("rectangle");
        return SHAPES
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(written))
            .map_or(NODE, |(_, shape)| shape);
    }
    let Some(icon) = look.icon.as_deref() else {
        return SERVICE;
    };
    if style::service(icon).is_some() {
        return shapes::ICON_SHAPE;
    }
    style::GENERAL
        .iter()
        .find(|(name, _)| *name == icon)
        .map_or(SERVICE, |(_, shape)| shape)
}

struct Reader<'a> {
    context: &'a mut Context,
    kind: EraserKind,
    named: HashMap<String, ElementId>,
    /// Nodes made by a connection before any declaration, which a later declaration may move into its group.
    implicit: HashSet<ElementId>,
    pairs: Vec<(ElementId, ElementId)>,
}

impl Reader<'_> {
    fn block(&mut self, nodes: &[Node], owner: Option<ElementId>) {
        for node in nodes {
            if self.context.common(node) {
                continue;
            }
            if let Some(body) = &node.body {
                let (name, props, _) = lex::bracketed(&node.text);
                let named = Named {
                    raw: name.trim().to_string(),
                    props: props.map(lex::props).unwrap_or_default(),
                };
                if named.raw.is_empty() {
                    self.context.unknown(node);
                    continue;
                }
                let group = self.node(&named, owner, true);
                self.block(body, Some(group));
                continue;
            }
            match lex::statement(&node.text) {
                Some(Statement::Names(declared)) => {
                    for named in &declared {
                        self.node(named, owner, false);
                    }
                }
                Some(Statement::Connection(connection)) => self.connect(&connection, owner),
                None => self.context.unknown(node),
            }
        }
    }

    /// The node or group `named`, made in `owner` on first use, with its properties given. A node a connection made
    /// moves into the group that declares it later.
    fn node(&mut self, named: &Named, owner: Option<ElementId>, group: bool) -> ElementId {
        let name = named.name();
        let look = Look::of(&named.props);
        let shape = if group {
            defaults(self.kind).1
        } else {
            shape_for(self.kind, &look)
        };
        let existing = self.named.get(&name).copied();
        let id = if let Some(id) = existing {
            let moved = self.implicit.remove(&id) || group;
            let reshaped = look.icon.is_some() || look.shape.is_some() || group;
            if let Some(element) = self.context.diagram.get_mut(id) {
                if moved {
                    element.owner = owner;
                }
                if reshaped {
                    reshape(element, shape, group);
                }
            }
            id
        } else {
            let id = add(&mut self.context.diagram, shape, &name, owner);
            if let Some(element) = self.context.diagram.get_mut(id) {
                element.container |= group;
            }
            self.named.insert(name, id);
            id
        };
        self.dress(id, &look);
        id
    }

    /// Gives node `id` its label, color and icon, and its shape's name when no shape draws it.
    fn dress(&mut self, id: ElementId, look: &Look) {
        let Some(element) = self.context.diagram.get_mut(id) else {
            return;
        };
        let name = element
            .extra
            .get(keys::NAME)
            .cloned()
            .unwrap_or_else(|| element.text.clone());
        look.dress(element);
        if element.text != name {
            element.extra.insert(keys::NAME.into(), name);
        }
        if let Some(icon) = look.icon.as_deref().and_then(style::icon_id) {
            element.extra.insert(extra::ICON.into(), icon);
        }
        let Some(shape) = &look.shape else {
            return;
        };
        let drawn = SHAPES
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case(shape));
        if !drawn {
            element.extra.insert(keys::SHAPE.into(), shape.clone());
        }
    }

    fn connect(&mut self, connection: &lex::Connection, owner: Option<ElementId>) {
        let stops: Vec<Vec<ElementId>> = connection
            .stops
            .iter()
            .map(|stop| {
                stop.iter()
                    .map(|named| {
                        let known = self.named.contains_key(&named.name());
                        let id = self.node(named, owner, false);
                        if !known {
                            self.implicit.insert(id);
                        }
                        id
                    })
                    .collect()
            })
            .collect();
        let look = Look::of(&connection.props);
        for (i, operator) in connection.connectors.iter().enumerate() {
            let (Some(sources), Some(targets)) = (stops.get(i), stops.get(i + 1)) else {
                continue;
            };
            for &from in sources {
                for &to in targets {
                    let id =
                        cardinal_core::edit::add_line(&mut self.context.diagram, from, to, true);
                    draw_connector(&mut self.context.diagram, id, operator);
                    if let Some(element) = self.context.diagram.get_mut(id) {
                        element.text = connection.label.clone();
                        look.dress(element);
                    }
                    if let Some(line) = self.context.diagram.get_mut(id).and_then(Element::line_mut)
                    {
                        line.path = LinePath::Orthogonal;
                    }
                    self.pairs.push((from, to));
                }
            }
        }
    }
}

/// Gives `element` the catalogue shape `shape`, at that shape's size.
fn reshape(element: &mut Element, shape: &str, group: bool) {
    let Some(def) = shapes::def(shape) else {
        return;
    };
    element.kind = ElementKind::Shape {
        shape: def.id.into(),
    };
    element.bounds.w = def.size.0;
    element.bounds.h = def.size.1;
    element.container = group || def.glyph.is_container();
}

/// Builds a system design or a flowchart from the statements of a cloud architecture diagram or a flow chart, and
/// lays it out in its direction.
pub(super) fn read(context: &mut Context, nodes: &[Node], kind: EraserKind) {
    context.diagram.kind = match kind {
        EraserKind::CloudArchitecture => DiagramKind::SystemDesign,
        _ => DiagramKind::Flowchart,
    };
    let mut reader = Reader {
        context,
        kind,
        named: HashMap::new(),
        implicit: HashSet::new(),
        pairs: Vec::new(),
    };
    reader.block(nodes, None);
    let pairs = reader.pairs;
    let diagram = &mut context.diagram;
    let direction = extra::flow_direction(&diagram.extra).unwrap_or(match kind {
        EraserKind::Flowchart => FlowDirection::Down,
        _ => FlowDirection::Right,
    });
    let fresh: HashSet<ElementId> = diagram.elements.iter().map(|e| e.id).collect();
    crate::flowchart::place::arrange(diagram, &fresh, &pairs, direction, Point::new(40.0, 40.0));
}

/// The Eraser shape of a flow chart node: the one kept from Eraser, else the one its shape draws.
fn eraser_shape(element: &Element) -> Option<String> {
    if let Some(shape) = element.extra.get(keys::SHAPE) {
        return Some(shape.clone());
    }
    let shape = shape_of(element)?;
    SHAPES
        .iter()
        .find(|(_, s)| *s == shape)
        .map(|(name, _)| (*name).to_string())
        .filter(|name| name != "rectangle")
}

/// The icon of a cloud node with no Eraser icon kept: the bound service icon's name, or the general icon its
/// shape draws.
fn eraser_icon(element: &Element) -> Option<String> {
    if element.extra.contains_key(keys::ICON) {
        return None;
    }
    if let Some(icon) = element
        .extra
        .get(extra::ICON)
        .and_then(|s| style::icon_name(s))
    {
        return Some(icon);
    }
    let shape = shape_of(element)?;
    style::GENERAL
        .iter()
        .find(|(_, s)| *s == shape && *s != SERVICE)
        .map(|(name, _)| (*name).to_string())
}

/// Writes the nodes, groups and connections of `diagram` as a cloud architecture diagram or a flow chart.
pub(super) fn write(diagram: &Diagram, kind: EraserKind, out: &mut String) {
    let nodes: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| shape_of(e).is_some())
        .collect();
    let named = names(nodes.iter().copied());
    let writer = Writer {
        kind,
        nodes: &nodes,
        named: &named,
    };
    writer.members(None, 0, out);
    for (line, from, to) in lines(diagram) {
        let (Some((source, _)), Some((target, _)), Some(drawn)) =
            (named.get(&from), named.get(&to), line.line())
        else {
            continue;
        };
        out.push_str(&format!(
            "{} {} {}{}\n",
            quote_name(source),
            connector(drawn),
            quote_name(target),
            after_colon(line)
        ));
    }
}

struct Writer<'a> {
    kind: EraserKind,
    nodes: &'a [&'a Element],
    named: &'a HashMap<ElementId, (String, Option<String>)>,
}

impl Writer<'_> {
    /// Writes the nodes held by `owner`, and the groups among them with what they hold, indented `depth` levels.
    fn members(&self, owner: Option<ElementId>, depth: usize, out: &mut String) {
        let pad = "  ".repeat(depth);
        for element in self.nodes.iter().filter(|e| e.owner == owner) {
            let Some((name, label)) = self.named.get(&element.id) else {
                continue;
            };
            let mut first = Vec::new();
            if let Some(label) = label {
                first.push(("label".to_string(), label.clone()));
            }
            let group = shapes::holds_others(element);
            match self.kind {
                EraserKind::CloudArchitecture => {
                    if let Some(icon) = eraser_icon(element) {
                        first.push(("icon".into(), icon));
                    }
                }
                _ if !group => {
                    if let Some(shape) = eraser_shape(element) {
                        first.push(("shape".into(), shape));
                    }
                }
                _ => {}
            }
            let props = bracket(&props_of(element, first, element.style.border));
            let name = quote_name(name);
            if !group {
                out.push_str(&format!("{pad}{name}{props}\n"));
                continue;
            }
            out.push_str(&format!("{pad}{name}{props} {{\n"));
            self.members(Some(element.id), depth + 1, out);
            out.push_str(&format!("{pad}}}\n"));
        }
    }
}
