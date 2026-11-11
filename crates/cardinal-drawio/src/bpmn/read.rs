use std::collections::HashMap;

use cardinal_core::bpmn::set_extra;
use cardinal_core::edit::{connect_shapes, create_shape};
use cardinal_core::extra::{BPMN_GATEWAY, BPMN_TASK, BPMN_TRIGGER};
use cardinal_core::{shapes, Diagram, DiagramKind, ElementId, Point, Rect};

use super::local;
use crate::xml::Node;
use crate::Error;

/// The Cardinal shape and extras for BPMN tag `t` (without namespace prefix), or `None` for tags drawn as nothing.
fn shape_for(t: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let task = |kind| Some(("bpmn_task", BPMN_TASK, kind));
    match t {
        "participant" => Some(("bpmn_pool", "", "")),
        "lane" => Some(("bpmn_lane", "", "")),
        "startEvent" => Some(("bpmn_start", "", "")),
        "endEvent" => Some(("bpmn_end", "", "")),
        "intermediateCatchEvent" | "intermediateThrowEvent" | "boundaryEvent" => {
            Some(("bpmn_intermediate", "", ""))
        }
        "task" => task(""),
        "userTask" => task("user"),
        "serviceTask" | "businessRuleTask" => task("service"),
        "manualTask" => task("manual"),
        "scriptTask" => task("script"),
        "sendTask" => task("send"),
        "receiveTask" => task("receive"),
        "subProcess" | "callActivity" | "transaction" | "adHocSubProcess" => {
            Some(("bpmn_subprocess", "", ""))
        }
        "exclusiveGateway" | "eventBasedGateway" | "complexGateway" => {
            Some(("bpmn_gateway", "", ""))
        }
        "parallelGateway" => Some(("bpmn_gateway", BPMN_GATEWAY, "parallel")),
        "inclusiveGateway" => Some(("bpmn_gateway", BPMN_GATEWAY, "inclusive")),
        "dataObjectReference" | "dataStoreReference" => Some(("bpmn_data_object", "", "")),
        _ => None,
    }
}

/// The trigger named by the event definition among the children of `n`, if any.
fn trigger_of(n: &Node) -> &'static str {
    n.children
        .iter()
        .find_map(|c| match local(&c.name) {
            "messageEventDefinition" => Some("message"),
            "timerEventDefinition" => Some("timer"),
            "errorEventDefinition" => Some("error"),
            _ => None,
        })
        .unwrap_or("")
}

/// Every element under `n` that has an id, by id.
fn index<'a>(n: &'a Node, out: &mut HashMap<&'a str, &'a Node>) {
    if let Some(id) = n.attr("id") {
        out.insert(id, n);
    }
    for c in &n.children {
        index(c, out);
    }
}

/// Every element under `n` whose local name is `name`, in document order.
fn all<'a>(n: &'a Node, name: &str, out: &mut Vec<&'a Node>) {
    if local(&n.name) == name {
        out.push(n);
    }
    for c in &n.children {
        all(c, name, out);
    }
}

/// The text of the first child of `n` named `name`, trimmed.
fn child_text<'a>(n: &'a Node, name: &str) -> Option<&'a str> {
    n.children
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
    let mut d = Diagram::new(DiagramKind::Bpmn, name);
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
        let Some((id, key, value)) = shape_for(local(&el.name)) else {
            continue;
        };
        let Some(def) = shapes::def(id) else { continue };
        let Some(b) = shape.children.iter().find(|c| local(&c.name) == "Bounds") else {
            continue;
        };
        let r = Rect::new(b.num("x"), b.num("y"), b.num("width"), b.num("height"));
        let e = create_shape(&mut d, def, Point::new(r.center().x, r.center().y));
        if let Some(x) = d.get_mut(e) {
            x.bounds = r;
            x.text = el.attr("name").unwrap_or("").to_string();
            x.container = matches!(id, "bpmn_pool" | "bpmn_lane");
            set_extra(x, key, value, "");
            set_extra(x, BPMN_TRIGGER, trigger_of(el), "");
        }
        placed.insert(el.attr("id").unwrap_or("").to_string(), e);
    }
    let lanes: Vec<ElementId> = d
        .elements
        .iter()
        .filter(|e| e.container)
        .map(|e| e.id)
        .collect();
    d.adopt(&lanes);
    let nodes: Vec<ElementId> = d
        .elements
        .iter()
        .filter(|e| !e.container)
        .map(|e| e.id)
        .collect();
    d.adopt(&nodes);

    let mut flows: Vec<(String, String, String)> = Vec::new();
    for kind in ["sequenceFlow", "messageFlow", "association"] {
        let mut found = Vec::new();
        all(&root, kind, &mut found);
        for f in found {
            let (Some(a), Some(b)) = (f.attr("sourceRef"), f.attr("targetRef")) else {
                continue;
            };
            flows.push((a.into(), b.into(), f.attr("name").unwrap_or("").into()));
        }
    }
    for (kind, inward) in [
        ("dataInputAssociation", true),
        ("dataOutputAssociation", false),
    ] {
        let mut found = Vec::new();
        all(&root, kind, &mut found);
        for f in found {
            let owner = by_id
                .values()
                .find(|n| n.children.iter().any(|c| std::ptr::eq(c, f)))
                .and_then(|n| n.attr("id"));
            let other = child_text(f, ["targetRef", "sourceRef"][inward as usize]);
            let (Some(owner), Some(other)) = (owner, other) else {
                continue;
            };
            let (a, b) = [(owner, other), (other, owner)][inward as usize];
            flows.push((a.into(), b.into(), String::new()));
        }
    }
    for (a, b, text) in flows {
        let (Some(a), Some(b)) = (placed.get(&a), placed.get(&b)) else {
            continue;
        };
        let line = connect_shapes(&mut d, *a, *b)
            .ok()
            .and_then(|l| l.last().copied());
        if let Some(l) = line.and_then(|l| d.get_mut(l)) {
            l.text = text;
        }
    }
    Ok(d)
}
