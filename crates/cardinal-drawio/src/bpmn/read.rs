use std::collections::HashMap;

use cardinal_core::bpmn::{set_extra, Gateway, Trigger};
use cardinal_core::edit::{connect_shapes, create_shape};
use cardinal_core::extra::{BPMN_GATEWAY, BPMN_TASK, BPMN_TRIGGER};
use cardinal_core::shapes::{self, Bpmn, Glyph};
use cardinal_core::{Diagram, DiagramKind, ElementId, Point, Rect};

use super::{local, GATEWAYS, NODES, TASKS, TRIGGERS};
use crate::xml::Node;
use crate::Error;

/// The variant a BPMN tag sets: the extra key and the variant's name.
type Variant = (&'static str, &'static str);

/// The kind and variant BPMN tag `text` (without namespace prefix) reads as, or `None` for tags drawn as nothing.
fn kind_of(text: &str) -> Option<(Bpmn, Option<Variant>)> {
    let has = |tags: &[&str]| tags.contains(&text);
    if let Some((task, _)) = TASKS.iter().find(|(_, tags)| has(tags)) {
        return Some((Bpmn::Task, Some((BPMN_TASK, task.name()))));
    }
    if let Some((gateway, _)) = GATEWAYS.iter().find(|(_, tags)| has(tags)) {
        let name = [gateway.name(), ""][(*gateway == Gateway::default()) as usize];
        return Some((Bpmn::Gateway, Some((BPMN_GATEWAY, name))));
    }
    NODES
        .iter()
        .find(|(_, tags)| has(tags))
        .map(|(k, _)| (*k, None))
}

/// The trigger named by the event definition among the children of `node`, if any.
fn trigger_of(node: &Node) -> Trigger {
    node.children
        .iter()
        .find_map(|c| {
            TRIGGERS
                .iter()
                .find(|(_, tag)| *tag == local(&c.name))
                .map(|(t, _)| *t)
        })
        .unwrap_or_default()
}

/// Every element under `node` that has an id, by id.
fn index<'a>(node: &'a Node, out: &mut HashMap<&'a str, &'a Node>) {
    if let Some(id) = node.attr("id") {
        out.insert(id, node);
    }
    for child in &node.children {
        index(child, out);
    }
}

/// Every element under `node` whose local name is `name`, in document order.
fn all<'a>(node: &'a Node, name: &str, out: &mut Vec<&'a Node>) {
    if local(&node.name) == name {
        out.push(node);
    }
    for child in &node.children {
        all(child, name, out);
    }
}

/// The text of the first child of `node` named `name`, trimmed.
fn child_text<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    node.children
        .iter()
        .find(|c| local(&c.name) == name)
        .map(|c| c.text.trim())
}

/// Reads BPMN 2.0 XML into a BPMN diagram named `name`, placing every element its drawing (BPMNDI) shows: pools,
/// lanes, events with their trigger, typed tasks, subprocesses, gateways and data, then the sequence and message
/// flows and data associations between them. Elements without a drawn shape are left out.
pub fn read_bpmn(xml: &str, name: &str) -> Result<Diagram, Error> {
    let root = crate::xml::parse(xml)?;
    if local(&root.name) != "definitions" {
        return Err(Error::Xml(format!(
            "not a BPMN document (root element <{}>)",
            root.name
        )));
    }
    let mut by_id = HashMap::new();
    index(&root, &mut by_id);
    let mut drawn = Vec::new();
    all(&root, "BPMNShape", &mut drawn);
    if drawn.is_empty() {
        return Err(Error::Xml(
            "the BPMN document has no drawing (BPMNDI)".into(),
        ));
    }
    let mut diagram = Diagram::new(DiagramKind::Bpmn, name);
    let mut placed: HashMap<String, ElementId> = HashMap::new();
    let rank = |t: &str| {
        ["participant", "lane"]
            .iter()
            .position(|x| *x == t)
            .unwrap_or(2)
    };
    let mut shapes_in_order: Vec<(&Node, &Node)> = drawn
        .iter()
        .filter_map(|s| Some((*s, *by_id.get(s.attr("bpmnElement")?)?)))
        .collect();
    shapes_in_order.sort_by_key(|(_, el)| rank(local(&el.name)));
    for (shape, el) in shapes_in_order {
        let Some((kind, variant)) = kind_of(local(&el.name)) else {
            continue;
        };
        let glyph = Glyph::Bpmn(kind);
        let Some(def) = shapes::SHAPES.iter().find(|d| d.glyph == glyph) else {
            continue;
        };
        let Some(node) = shape.children.iter().find(|c| local(&c.name) == "Bounds") else {
            continue;
        };
        let rect = Rect::new(
            node.num("x"),
            node.num("y"),
            node.num("width"),
            node.num("height"),
        );
        let element_id = create_shape(
            &mut diagram,
            def,
            Point::new(rect.center().x, rect.center().y),
        );
        if let Some(element) = diagram.get_mut(element_id) {
            element.bounds = rect;
            element.text = el.attr("name").unwrap_or("").to_string();
            element.container = glyph.is_container();
            if let Some((key, name)) = variant {
                set_extra(element, key, name, "");
            }
            set_extra(element, BPMN_TRIGGER, trigger_of(el).name(), "");
        }
        placed.insert(el.attr("id").unwrap_or("").to_string(), element_id);
    }
    let lanes: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| e.container)
        .map(|e| e.id)
        .collect();
    diagram.adopt(&lanes);
    let nodes: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| !e.container)
        .map(|e| e.id)
        .collect();
    diagram.adopt(&nodes);

    let mut flows: Vec<(String, String, String)> = Vec::new();
    for kind in ["sequenceFlow", "messageFlow", "association"] {
        let mut found = Vec::new();
        all(&root, kind, &mut found);
        for flow in found {
            let (Some(source), Some(target)) = (flow.attr("sourceRef"), flow.attr("targetRef"))
            else {
                continue;
            };
            flows.push((
                source.into(),
                target.into(),
                flow.attr("name").unwrap_or("").into(),
            ));
        }
    }
    for (kind, inward) in [
        ("dataInputAssociation", true),
        ("dataOutputAssociation", false),
    ] {
        let mut found = Vec::new();
        all(&root, kind, &mut found);
        for association in found {
            let owner = by_id
                .values()
                .find(|n| n.children.iter().any(|c| std::ptr::eq(c, association)))
                .and_then(|n| n.attr("id"));
            let other = child_text(association, ["targetRef", "sourceRef"][inward as usize]);
            let (Some(owner), Some(other)) = (owner, other) else {
                continue;
            };
            let (source, target) = [(owner, other), (other, owner)][inward as usize];
            flows.push((source.into(), target.into(), String::new()));
        }
    }
    for (source, target, text) in flows {
        let (Some(from), Some(to)) = (placed.get(&source), placed.get(&target)) else {
            continue;
        };
        let line = connect_shapes(&mut diagram, *from, *to)
            .ok()
            .and_then(|l| l.last().copied());
        if let Some(element) = line.and_then(|l| diagram.get_mut(l)) {
            element.text = text;
        }
    }
    Ok(diagram)
}
