use std::collections::HashMap;

use cardinal_core::extra::{eraser as keys, flow_direction, FlowDirection};
use cardinal_core::{shapes, Diagram, DiagramKind, Element, ElementId, Rect};

use super::lex::{self, Named, Node, Statement};
use super::{
    after_colon, bracket, connector, draw_connector, names, props_of, quote_name, Context, Look,
};
use crate::mermaid_kinds::{add, lines, shape_of};

/// Width of a column of flow objects.
const COLUMN: f32 = 170.0;
/// Height of a row of flow objects in a lane.
const ROW: f32 = 110.0;
/// Width of the title band on the left of a pool or a lane.
const BAND: f32 = 30.0;
/// Space between pools.
const GAP: f32 = 40.0;
const LEFT: f32 = 40.0;
const TOP: f32 = 40.0;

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

/// A pool or a lane, and the flow objects it holds directly.
struct Area {
    id: Option<ElementId>,
    lanes: Vec<Area>,
    objects: Vec<ElementId>,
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
fn visit(
    id: ElementId,
    pairs: &[(ElementId, ElementId)],
    done: &mut HashMap<ElementId, bool>,
    forward: &mut Vec<(ElementId, ElementId)>,
) {
    done.insert(id, false);
    for &(from, to) in pairs.iter().filter(|(from, _)| *from == id) {
        match done.get(&to) {
            Some(false) => {}
            Some(true) => forward.push((from, to)),
            None => {
                forward.push((from, to));
                visit(to, pairs, done, forward);
            }
        }
    }
    done.insert(id, true);
}

/// The column of every flow object: one past the furthest object flowing into it, the connections that loop back
/// left out.
fn columns(objects: &[ElementId], pairs: &[(ElementId, ElementId)]) -> HashMap<ElementId, usize> {
    let mut done = HashMap::new();
    let mut forward = Vec::new();
    let sources = objects
        .iter()
        .filter(|id| !pairs.iter().any(|(_, to)| to == *id));
    for &id in sources.chain(objects.iter()) {
        if !done.contains_key(&id) {
            visit(id, pairs, &mut done, &mut forward);
        }
    }
    let mut column: HashMap<ElementId, usize> = objects.iter().map(|id| (*id, 0)).collect();
    for _ in 0..objects.len() {
        let mut changed = false;
        for (from, to) in &forward {
            let next = column.get(from).map_or(0, |c| c + 1).min(objects.len());
            if column.get(to).is_some_and(|c| *c < next) {
                column.insert(*to, next);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    column
}

/// Lays the flow objects of `area` out in one band from `(x, y)`, in their columns; returns its height.
fn band(
    diagram: &mut Diagram,
    area: &Area,
    column: &HashMap<ElementId, usize>,
    (x, y): (f32, f32),
) -> f32 {
    let mut rows: HashMap<usize, usize> = HashMap::new();
    for id in &area.objects {
        let at = column.get(id).copied().unwrap_or(0);
        let row = rows.entry(at).or_default();
        if let Some(element) = diagram.get_mut(*id) {
            let (w, h) = (element.bounds.w, element.bounds.h);
            element.bounds = Rect::new(
                x + at as f32 * COLUMN + (COLUMN - w) / 2.0,
                y + *row as f32 * ROW + (ROW - h) / 2.0,
                w,
                h,
            );
        }
        *row += 1;
    }
    rows.values().copied().max().unwrap_or(1).max(1) as f32 * ROW
}

/// Lays a pool out at `(x, y)`, `width` wide: its lanes stacked, then the objects it holds outside lanes. Returns
/// its height.
fn pool(
    diagram: &mut Diagram,
    area: &Area,
    column: &HashMap<ElementId, usize>,
    (x, y): (f32, f32),
    width: f32,
) -> f32 {
    let mut height = 0.0;
    for lane in &area.lanes {
        let h = band(diagram, lane, column, (x + 2.0 * BAND, y + height));
        if let Some(element) = lane.id.and_then(|id| diagram.get_mut(id)) {
            element.bounds = Rect::new(x + BAND, y + height, width - BAND, h);
        }
        height += h;
    }
    if !area.objects.is_empty() || area.lanes.is_empty() {
        height += band(diagram, area, column, (x + BAND, y + height));
    }
    if let Some(element) = area.id.and_then(|id| diagram.get_mut(id)) {
        element.bounds = Rect::new(x, y, width, height);
    }
    height
}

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
    let mut column = columns(&objects, &pairs);
    let count = column.values().copied().max().unwrap_or(0) + 1;
    // Lanes are drawn across with their title band on the left, so only a flow along them can be shown: `down` and
    // `up` stay in the diagram's extra and are laid out left to right.
    if flow_direction(&diagram.extra) == Some(FlowDirection::Left) {
        for at in column.values_mut() {
            *at = count - 1 - *at;
        }
    }
    let width = 3.0 * BAND + count as f32 * COLUMN;
    let mut y = TOP;
    for area in &top.lanes {
        y += pool(diagram, area, &column, (LEFT, y), width) + GAP;
    }
    if !top.objects.is_empty() {
        band(diagram, &top, &column, (LEFT + 2.0 * BAND, y));
    }
    crate::flowchart::place::straighten(diagram, |_, _| true);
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
