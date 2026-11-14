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

/// The kind and variant BPMN tag `t` (without namespace prefix) reads as, or `None` for tags drawn as nothing.
fn kind_of(t: &str) -> Option<(Bpmn, Option<Variant>)> {
    let has = |tags: &[&str]| tags.contains(&t);
    if let Some((task, _)) = TASKS.iter().find(|(_, tags)| has(tags)) {
        return Some((Bpmn::Task, Some((BPMN_TASK, task.name()))));
    }
    if let Some((g, _)) = GATEWAYS.iter().find(|(_, tags)| has(tags)) {
        let name = [g.name(), ""][(*g == Gateway::default()) as usize];
        return Some((Bpmn::Gateway, Some((BPMN_GATEWAY, name))));
    }
    NODES
        .iter()
        .find(|(_, tags)| has(tags))
        .map(|(k, _)| (*k, None))
}

/// The trigger named by the event definition among the children of `n`, if any.
fn trigger_of(n: &Node) -> Trigger {
    n.children
        .iter()
        .find_map(|c| {
            TRIGGERS
                .iter()
                .find(|(_, tag)| *tag == local(&c.name))
                .map(|(t, _)| *t)
        })
        .unwrap_or_default()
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
        let Some((kind, variant)) = kind_of(local(&el.name)) else {
            continue;
        };
        let glyph = Glyph::Bpmn(kind);
        let Some(def) = shapes::SHAPES.iter().find(|d| d.glyph == glyph) else {
            continue;
        };
        let Some(b) = shape.children.iter().find(|c| local(&c.name) == "Bounds") else {
            continue;
        };
        let r = Rect::new(b.num("x"), b.num("y"), b.num("width"), b.num("height"));
        let e = create_shape(&mut d, def, Point::new(r.center().x, r.center().y));
        if let Some(x) = d.get_mut(e) {
            x.bounds = r;
            x.text = el.attr("name").unwrap_or("").to_string();
            x.container = glyph.is_container();
            if let Some((key, name)) = variant {
                set_extra(x, key, name, "");
            }
            set_extra(x, BPMN_TRIGGER, trigger_of(el).name(), "");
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
