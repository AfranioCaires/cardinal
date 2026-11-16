use std::collections::HashMap;

use cardinal_core::bpmn::{flow_of, part_of, pool_of, trigger, Flow};
use cardinal_core::shapes::Bpmn;
use cardinal_core::{Diagram, Element, ElementId, Rect};

use super::{definition, flow_tag, tag, MODEL};
use crate::xml::Node;

/// A flow of the diagram: its XML id, its ends' XML ids, its text, what it stands for and its waypoints.
struct Edge<'a> {
    id: String,
    from: (ElementId, String),
    to: (ElementId, String),
    text: &'a str,
    flow: Flow,
    points: Vec<cardinal_core::Point>,
}

/// `diagram` as a BPMN 2.0 XML file with its drawing (BPMNDI), as bpmn.io and Camunda Modeler read it. Each pool
/// becomes a participant with its own process; without pools there is a single process. Lanes list the flow nodes they
/// hold, lines become sequence flows, message flows between pools, or data associations on the task.
pub fn write_bpmn(diagram: &Diagram) -> String {
    let parts: Vec<(&Element, Bpmn)> = diagram
        .elements
        .iter()
        .filter_map(|e| part_of(e).map(|k| (e, k)))
        .collect();
    let mut ids: HashMap<ElementId, String> = HashMap::new();
    for (i, (element, bpmn)) in parts.iter().enumerate() {
        let mut word = tag(element, *bpmn).to_string();
        word[..1].make_ascii_uppercase();
        ids.insert(element.id, format!("{word}_{}", i + 1));
    }
    let pools: Vec<&Element> = parts
        .iter()
        .filter(|(_, k)| *k == Bpmn::Pool)
        .map(|(e, _)| *e)
        .collect();
    let process_of = |id: ElementId| {
        pool_of(diagram, id)
            .and_then(|p| pools.iter().position(|q| q.id == p))
            .unwrap_or(0)
    };
    let edges: Vec<Edge> = diagram
        .elements
        .iter()
        .filter_map(|element| {
            let line = element.line()?;
            let (source, target) = (line.a.element?, line.line_end.element?);
            Some(Edge {
                id: format!("Flow_{}", element.id.0),
                from: (source, ids.get(&source)?.clone()),
                to: (target, ids.get(&target)?.clone()),
                text: element.text.trim(),
                flow: flow_of(diagram, line),
                points: cardinal_core::layout::route(diagram, element),
            })
        })
        .collect();

    let mut root = Node::new("bpmn:definitions")
        .with("xmlns:bpmn", MODEL)
        .with("xmlns:bpmndi", "http://www.omg.org/spec/BPMN/20100524/DI")
        .with("xmlns:dc", "http://www.omg.org/spec/DD/20100524/DC")
        .with("xmlns:di", "http://www.omg.org/spec/DD/20100524/DI")
        .with("id", "Definitions_1")
        .with("targetNamespace", "http://bpmn.io/schema/bpmn")
        .with("exporter", "Cardinal");
    let process_count = pools.len().max(1);
    if !pools.is_empty() {
        let mut collab = Node::new("bpmn:collaboration").with("id", "Collaboration_1");
        for (i, pool) in pools.iter().enumerate() {
            collab.children.push(
                Node::new("bpmn:participant")
                    .with("id", ids[&pool.id].clone())
                    .with("name", name(pool))
                    .with("processRef", format!("Process_{}", i + 1)),
            );
        }
        for edge in edges.iter().filter(|e| e.flow == Flow::Message) {
            collab.children.push(flow_node("bpmn:messageFlow", edge));
        }
        root.children.push(collab);
    }
    for i in 0..process_count {
        let mut process = Node::new("bpmn:process")
            .with("id", format!("Process_{}", i + 1))
            .with("isExecutable", "false");
        let lanes: Vec<&Element> = parts
            .iter()
            .filter(|(e, k)| *k == Bpmn::Lane && process_of(e.id) == i)
            .map(|(e, _)| *e)
            .collect();
        if !lanes.is_empty() {
            let mut set = Node::new("bpmn:laneSet").with("id", format!("LaneSet_{}", i + 1));
            for lane in lanes {
                let mut node = Node::new("bpmn:lane")
                    .with("id", ids[&lane.id].clone())
                    .with("name", name(lane));
                for (element, _) in parts.iter().filter(|(e, k)| {
                    flow_tag(e, *k).is_some()
                        && *k != Bpmn::DataObject
                        && diagram.owner_path(e.id).contains(&lane.id)
                }) {
                    let mut reference = Node::new("bpmn:flowNodeRef");
                    reference.text = ids[&element.id].clone();
                    node.children.push(reference);
                }
                set.children.push(node);
            }
            process.children.push(set);
        }
        for (element, bpmn) in parts.iter().filter(|(e, _)| process_of(e.id) == i) {
            let Some(text) = flow_tag(element, *bpmn) else {
                continue;
            };
            let id = ids[&element.id].clone();
            let mut node = Node::new(&format!("bpmn:{text}"))
                .with("id", id.clone())
                .with("name", name(element));
            if *bpmn == Bpmn::DataObject {
                node.set("dataObjectRef", format!("{id}_data"));
                process
                    .children
                    .push(Node::new("bpmn:dataObject").with("id", format!("{id}_data")));
            }
            if let Some(def) = cardinal_core::bpmn::is_event(element)
                .then(|| definition(trigger(element)))
                .flatten()
            {
                node.children
                    .push(Node::new(&format!("bpmn:{def}")).with("id", format!("{id}_def")));
            }
            for edge in edges.iter().filter(|x| x.flow == Flow::Data) {
                let (into_task, out_of_task) = (edge.to.0 == element.id, edge.from.0 == element.id);
                if !(into_task || out_of_task) || *bpmn == Bpmn::DataObject {
                    continue;
                }
                let (kind, end, other) = [
                    ("bpmn:dataInputAssociation", "bpmn:sourceRef", &edge.from.1),
                    ("bpmn:dataOutputAssociation", "bpmn:targetRef", &edge.to.1),
                ][out_of_task as usize];
                let mut assoc = Node::new(kind).with("id", edge.id.clone());
                let mut reference = Node::new(end);
                reference.text = other.clone();
                assoc.children.push(reference);
                node.children.push(assoc);
            }
            process.children.push(node);
        }
        for edge in edges
            .iter()
            .filter(|x| x.flow == Flow::Sequence && process_of(x.from.0) == i)
        {
            process.children.push(flow_node("bpmn:sequenceFlow", edge));
        }
        root.children.push(process);
    }
    let plane_of = ["Process_1", "Collaboration_1"][!pools.is_empty() as usize];
    let mut plane = Node::new("bpmndi:BPMNPlane")
        .with("id", "BPMNPlane_1")
        .with("bpmnElement", plane_of);
    for (element, bpmn) in &parts {
        let mut shape = Node::new("bpmndi:BPMNShape")
            .with("id", format!("{}_di", ids[&element.id]))
            .with("bpmnElement", ids[&element.id].clone());
        if matches!(bpmn, Bpmn::Pool | Bpmn::Lane) {
            shape.set("isHorizontal", "true");
        }
        shape.children.push(bounds(element.bounds));
        plane.children.push(shape);
    }
    for edge in &edges {
        let mut di = Node::new("bpmndi:BPMNEdge")
            .with("id", format!("{}_di", edge.id))
            .with("bpmnElement", edge.id.clone());
        for point in &edge.points {
            di.children.push(
                Node::new("di:waypoint")
                    .with("x", num(point.x))
                    .with("y", num(point.y)),
            );
        }
        plane.children.push(di);
    }
    let mut drawing = Node::new("bpmndi:BPMNDiagram")
        .with("id", "BPMNDiagram_1")
        .with("name", diagram.name.clone());
    drawing.children.push(plane);
    root.children.push(drawing);
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    root.write(&mut out, 0);
    out
}

/// The name of `element`: its text with lines joined by spaces.
fn name(element: &Element) -> String {
    element
        .text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A sequence or message flow element named `kind` for `edge`.
fn flow_node(kind: &str, edge: &Edge) -> Node {
    let mut node = Node::new(kind)
        .with("id", edge.id.clone())
        .with("sourceRef", edge.from.1.clone())
        .with("targetRef", edge.to.1.clone());
    if !edge.text.is_empty() {
        node.set("name", edge.text);
    }
    node
}

/// The `dc:Bounds` of `rect`.
fn bounds(rect: Rect) -> Node {
    Node::new("dc:Bounds")
        .with("x", num(rect.x))
        .with("y", num(rect.y))
        .with("width", num(rect.w))
        .with("height", num(rect.h))
}

/// `value` rounded to whole units.
fn num(value: f32) -> String {
    cardinal_core::codec::number(value, 0)
}
