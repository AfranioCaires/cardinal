use std::collections::HashMap;

use cardinal_core::extra::{eraser as keys, flow_direction, FlowDirection};
use cardinal_core::{shapes, Diagram, DiagramKind, Element, ElementId, Point};
use cardinal_layout::bpmn::Area;

use super::lex::{self, Named, Node, Statement};
use super::{
    after_colon, bracket, connector, draw_connector, names, props_of, quote_name, Context, Look,
};
use crate::mermaid_kinds::{add, lines, shape_of};

const TASK: &str = "bpmn_task";
const GATEWAY: &str = "bpmn_gateway";
const EVENT: &str = "bpmn_intermediate";

/// The shape of a flow object of Eraser `type`: tasks for activities; events are told apart once the flow is known.
fn shape_for(kind: Option<&str>) -> &'static str {
    match kind.map(str::to_ascii_lowercase).as_deref() {
        Some("event") => EVENT,
        Some("gateway") => GATEWAY,
        _ => TASK,
    }
}

/// The Eraser `type` of a BPMN shape.
fn type_of(shape: &str) -> &'static str {
    match shape {
        "bpmn_start" | "bpmn_intermediate" | "bpmn_end" => "event",
        GATEWAY => "gateway",
        _ => "activity",
    }
}

struct Reader<'a> {
    context: &'a mut Context,
    named: HashMap<String, ElementId>,
    containers: Vec<ElementId>,
    pairs: Vec<(ElementId, ElementId)>,
}

impl Reader<'_> {
    /// Reads the statements of a pool (`depth` 1), a lane (2) or the top level (0) into `area`.
    fn block(&mut self, nodes: &[Node], area: &mut Area, depth: usize) {
        for node in nodes {
            if depth == 0 && self.context.common(node) {
                continue;
            }
            if let Some(body) = &node.body {
                if depth >= 2 {
                    self.context.unknown(node);
                    continue;
                }
                let (name, props, _) = lex::bracketed(&node.text);
                let look = Look::of(&props.map(lex::props).unwrap_or_default());
                let shape = if depth == 0 { "bpmn_pool" } else { "bpmn_lane" };
                let name = lex::unquote(name);
                let id = add(&mut self.context.diagram, shape, &name, area.id);
                self.dress(id, &look);
                self.containers.push(id);
                self.named.insert(name, id);
                let mut inner = Area {
                    id: Some(id),
                    lanes: Vec::new(),
                    objects: Vec::new(),
                };
                self.block(body, &mut inner, depth + 1);
                area.lanes.push(inner);
                continue;
            }
            match lex::statement(&node.text) {
                Some(Statement::Names(declared)) => {
                    for named in &declared {
                        if let Some(id) = self.object(named, area.id) {
                            area.objects.push(id);
                        }
                    }
                }
                Some(Statement::Connection(connection)) => {
                    if !self.connect(&connection, area) {
                        self.context.unknown(node);
                    }
                }
                None => self.context.unknown(node),
            }
        }
    }

    /// The flow object `named`, made in `owner` on first use; `None` when it is already known.
    fn object(&mut self, named: &Named, owner: Option<ElementId>) -> Option<ElementId> {
        let name = named.name();
        let look = Look::of(&named.props);
        if let Some(&id) = self.named.get(&name) {
            self.dress(id, &look);
            return None;
        }
        let id = add(
            &mut self.context.diagram,
            shape_for(look.kind.as_deref()),
            &name,
            owner,
        );
        self.dress(id, &look);
        self.named.insert(name, id);
        Some(id)
    }

    fn dress(&mut self, id: ElementId, look: &Look) {
        let Some(element) = self.context.diagram.get_mut(id) else {
            return;
        };
        let name = element.text.clone();
        look.dress(element);
        if element.text != name {
            element.extra.insert(keys::NAME.into(), name);
        }
    }

    /// Draws a connection between flow objects; `false` when it touches a pool or a lane, which Eraser ignores.
    fn connect(&mut self, connection: &lex::Connection, area: &mut Area) -> bool {
        let mut stops = Vec::new();
        for stop in &connection.stops {
            let mut ids = Vec::new();
            for named in stop {
                if let Some(id) = self.object(named, area.id) {
                    area.objects.push(id);
                }
                let Some(&id) = self.named.get(&named.name()) else {
                    return false;
                };
                if self.containers.contains(&id) {
                    return false;
                }
                ids.push(id);
            }
            stops.push(ids);
        }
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
                    self.pairs.push((from, to));
                }
            }
        }
        true
    }
}

/// Marks `id` and what flows out of it as visited, keeping in `forward` the connections that close no loop.
/// Builds a BPMN diagram from the statements of an Eraser BPMN diagram: top-level blocks become pools, the blocks in
/// them lanes, flow objects tasks, gateways and events (start, end or intermediate as the flow says), laid out in
/// columns along the flow, right to left when the text's direction is `left`.
pub(super) fn read(context: &mut Context, nodes: &[Node]) {
    context.diagram.kind = DiagramKind::Bpmn;
    let mut top = Area {
        id: None,
        lanes: Vec::new(),
        objects: Vec::new(),
    };
    let mut reader = Reader {
        context,
        named: HashMap::new(),
        containers: Vec::new(),
        pairs: Vec::new(),
    };
    reader.block(nodes, &mut top, 0);
    let (pairs, containers) = (reader.pairs, reader.containers);
    let diagram = &mut context.diagram;
    let objects: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| shape_of(e).is_some() && !containers.contains(&e.id))
        .map(|e| e.id)
        .collect();
    for id in &objects {
        let into = pairs.iter().any(|(_, to)| to == id);
        let out = pairs.iter().any(|(from, _)| from == id);
        let Some(element) = diagram.get_mut(*id).filter(|e| shape_of(e) == Some(EVENT)) else {
            continue;
        };
        let shape = match (into, out) {
            (false, _) => "bpmn_start",
            (true, false) => "bpmn_end",
            (true, true) => continue,
        };
        if let Some(def) = shapes::def(shape) {
            element.kind = cardinal_core::ElementKind::Shape {
                shape: def.id.into(),
            };
        }
    }
    let direction = flow_direction(&diagram.extra).unwrap_or(FlowDirection::Right);
    cardinal_layout::bpmn::lay_out(diagram, &top, &pairs, direction, Point::new(40.0, 40.0));
}

/// Writes the pools and lanes of a BPMN diagram as nested blocks, its flow objects with their `type`, and the
/// connections after them.
pub(super) fn write(diagram: &Diagram, out: &mut String) {
    let nodes: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| shape_of(e).is_some())
        .collect();
    let named = names(nodes.iter().copied());
    members(&nodes, &named, None, 0, out);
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

fn members(
    nodes: &[&Element],
    named: &HashMap<ElementId, (String, Option<String>)>,
    owner: Option<ElementId>,
    depth: usize,
    out: &mut String,
) {
    let pad = "  ".repeat(depth);
    for element in nodes.iter().filter(|e| e.owner == owner) {
        let Some((name, label)) = named.get(&element.id) else {
            continue;
        };
        let mut first = Vec::new();
        if let Some(label) = label {
            first.push(("label".to_string(), label.clone()));
        }
        let group = shapes::holds_others(element);
        if !group {
            let kind = type_of(shape_of(element).unwrap_or(TASK));
            first.insert(0, ("type".to_string(), kind.to_string()));
        }
        let props = bracket(&props_of(element, first, element.style.border));
        let name = quote_name(name);
        if !group {
            out.push_str(&format!("{pad}{name}{props}\n"));
            continue;
        }
        out.push_str(&format!("{pad}{name}{props} {{\n"));
        members(nodes, named, Some(element.id), depth + 1, out);
        out.push_str(&format!("{pad}}}\n"));
    }
}
