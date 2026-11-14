//! XMI 1.x (UML 1.3 and 1.4): ArgoUML, Umbrello, Poseidon and the XMI export of older tools.
//!
//! Elements are tags named after their metaclass (`UML:Class`) with an `xmi.id`. Properties are either
//! attributes (`name="Order"`, `visibility="private"`) or child tags named `Metaclass.property`
//! (`UML:ModelElement.name`, `UML:Generalization.parent`) holding text or references (`xmi.idref`).
//! Both spellings are read. Umbrello keeps its diagrams in an `XMI.extension` of the model, read by
//! [`crate::umbrello`].

use std::collections::HashMap;

use cardinal_readers::xml::XmlNode;

use crate::build;
use crate::model::{El, End, Feature, Model, Param};

/// The metaclass of a tag: `UML:Class` → `Class`, `Foundation.Core.Class` → `Class`.
pub(crate) fn local(tag: &str) -> &str {
    let t = tag.rsplit(':').next().unwrap_or(tag);
    t.rsplit('.').next().unwrap_or(t)
}

fn xid(n: &XmlNode) -> Option<&str> {
    n.attr("xmi.id").or_else(|| n.attr("xmi:id"))
}

/// The child tag holding property `key` (`UML:ModelElement.name` for `name`).
fn prop_child<'a>(n: &'a XmlNode, key: &str) -> Option<&'a XmlNode> {
    n.children.iter().find(|c| {
        let t = c.name.rsplit(':').next().unwrap_or(&c.name);
        t.contains('.') && t.rsplit('.').next() == Some(key)
    })
}

/// A text property: the attribute, or the text of the property tag.
fn text(n: &XmlNode, key: &str) -> String {
    if let Some(v) = n.attr(key) {
        return v.to_string();
    }
    prop_child(n, key)
        .map(|c| c.text.trim().to_string())
        .unwrap_or_default()
}

/// The ids a reference property holds: the attribute (space separated), or the `xmi.idref` of the tags in
/// the property tag.
fn refs(n: &XmlNode, key: &str) -> Vec<String> {
    if let Some(v) = n.attr(key) {
        return v.split_whitespace().map(str::to_string).collect();
    }
    let Some(c) = prop_child(n, key) else {
        return Vec::new();
    };
    c.children
        .iter()
        .filter_map(|r| {
            r.attr("xmi.idref")
                .or_else(|| r.attr("xmi:idref"))
                .map(str::to_string)
                .or_else(|| {
                    r.attr("href")
                        .and_then(|h| h.rsplit('#').next())
                        .map(str::to_string)
                })
        })
        .collect()
}

fn first_ref(n: &XmlNode, key: &str) -> Option<String> {
    refs(n, key).into_iter().next()
}

/// Every descendant tag with metaclass `kind`.
pub(crate) fn descendants<'a>(n: &'a XmlNode, kind: &str, out: &mut Vec<&'a XmlNode>) {
    for c in &n.children {
        if local(&c.name) == kind {
            out.push(c);
        }
        descendants(c, kind, out);
    }
}

fn find<'a>(n: &'a XmlNode, kind: &str) -> Option<&'a XmlNode> {
    let mut v = Vec::new();
    descendants(n, kind, &mut v);
    v.into_iter().next()
}

/// `0..*` from a multiplicity attribute or a `Multiplicity` with ranges.
fn multiplicity(n: &XmlNode) -> String {
    if let Some(m) = n.attr("multiplicity") {
        return m.to_string();
    }
    let Some(c) = prop_child(n, "multiplicity") else {
        return String::new();
    };
    let mut ranges = Vec::new();
    descendants(c, "MultiplicityRange", &mut ranges);
    build::multiplicity_ranges(
        ranges
            .iter()
            .map(|r| build::multiplicity(Some(&text(r, "lower")), Some(&text(r, "upper")))),
    )
}

/// The body of an expression property (`initialValue`, `guard`...).
fn expression(n: &XmlNode, key: &str) -> String {
    if let Some(v) = n.attr(key) {
        return v.to_string();
    }
    let Some(c) = prop_child(n, key) else {
        return String::new();
    };
    let mut out = String::new();
    fn body(n: &XmlNode, out: &mut String) {
        if out.is_empty() {
            if let Some(b) = n.attr("body") {
                *out = b.to_string();
            } else if local(&n.name) == "body" || n.name.ends_with(".body") {
                *out = n.text.trim().to_string();
            }
        }
        for c in &n.children {
            body(c, out);
        }
    }
    body(c, &mut out);
    out
}

const NODES: &[&str] = &[
    "Class",
    "Interface",
    "DataType",
    "Enumeration",
    "Primitive",
    "Actor",
    "UseCase",
    "Package",
    "Model",
    "Subsystem",
    "Component",
    "Node",
    "NodeInstance",
    "ComponentInstance",
    "Object",
    "Artifact",
    "Comment",
    "ClassifierRole",
    "Collaboration",
    "Interaction",
    "Message",
    "Association",
    "AssociationClass",
    "AssociationRole",
    "Generalization",
    "Dependency",
    "Abstraction",
    "Usage",
    "Permission",
    "Include",
    "Extend",
    "StateMachine",
    "ActivityGraph",
    "SimpleState",
    "CompositeState",
    "FinalState",
    "Pseudostate",
    "ActionState",
    "CallState",
    "SubactivityState",
    "ObjectFlowState",
    "Transition",
    "Partition",
    "Stereotype",
    "Link",
    "Signal",
    "Exception",
];

/// What the second pass needs about every element with an id.
struct Raw {
    kind: String,
    name: String,
    asynchronous: bool,
}

/// Reads the UML model in an XMI 1.x document.
pub fn read_model(doc: &XmlNode) -> Model {
    let mut m = Model::default();
    let mut raw = HashMap::new();
    walk(doc, None, &mut m, &mut raw);
    // Second pass: stereotypes, triggers and message actions are references to other elements.
    let name_of = |id: &str| {
        raw.get(id)
            .map(|r: &Raw| r.name.clone())
            .unwrap_or_default()
    };
    for e in m.elems.values_mut() {
        e.stereotypes = e
            .stereotypes
            .iter()
            .filter_map(|s| match raw.get(s.as_str()) {
                Some(r) if !r.name.is_empty() => Some(r.name.clone()),
                Some(_) => None,
                None if !s.contains(['-', ':', '.']) && s.len() < 40 => Some(s.clone()),
                None => None,
            })
            .collect();
        if let Some(t) = e.trigger.strip_prefix('#') {
            e.trigger = name_of(t);
        }
        if let Some(a) = e.sort.strip_prefix('#') {
            e.sort = match raw.get(a) {
                Some(r) if r.kind == "ReturnAction" => "reply".into(),
                Some(r) if r.kind == "CreateAction" => "createMessage".into(),
                Some(r) if r.kind == "DestroyAction" => "deleteMessage".into(),
                Some(r) if r.kind == "SendAction" || r.asynchronous => "asynchCall".into(),
                _ => "synchCall".into(),
            };
        }
    }
    m
}

fn walk(n: &XmlNode, owner: Option<&str>, m: &mut Model, raw: &mut HashMap<String, Raw>) {
    let mut here = owner.map(str::to_string);
    if let Some(id) = xid(n) {
        let kind = local(&n.name).to_string();
        let name = text(n, "name");
        raw.insert(
            id.to_string(),
            Raw {
                kind: kind.clone(),
                name: name.clone(),
                asynchronous: n.attr("isAsynchronous") == Some("true"),
            },
        );
        if NODES.contains(&kind.as_str()) {
            let e = element(n, id, &kind, name, owner);
            here = Some(id.to_string());
            m.add(e);
        }
    }
    for c in &n.children {
        walk(c, here.as_deref(), m, raw);
    }
}

fn feature_type(n: &XmlNode) -> (Option<String>, String) {
    let r = first_ref(n, "type");
    // Umbrello and some exporters write the type name instead of an id.
    match r {
        Some(t) if t.contains(' ') || t.len() < 3 => (None, t),
        other => (other, String::new()),
    }
}

fn element(n: &XmlNode, id: &str, kind: &str, name: String, owner: Option<&str>) -> El {
    let mut e = El {
        id: id.to_string(),
        kind: match kind {
            "ActivityGraph" => "Activity".into(),
            "Primitive" => "PrimitiveType".into(),
            "Subsystem" | "Model" => "Package".into(),
            "Exception" => "Signal".into(),
            k => k.to_string(),
        },
        name,
        owner: owner.map(str::to_string),
        is_abstract: n.attr("isAbstract") == Some("true"),
        stereotypes: refs(n, "stereotype"),
        ..El::default()
    };
    e.doc = n.attr("comment").map(str::to_string).unwrap_or_default();
    let mut tags = Vec::new();
    descendants(n, "TaggedValue", &mut tags);
    for t in tags {
        let tag = t.attr("tag").map(str::to_string).unwrap_or_else(|| {
            find(t, "TagDefinition")
                .map(|d| text(d, "name"))
                .unwrap_or_default()
        });
        if tag == "documentation" {
            let v = t
                .attr("value")
                .map(str::to_string)
                .unwrap_or_else(|| text(t, "dataValue"));
            if !v.is_empty() {
                e.doc = v;
            }
        }
    }
    if let Some(f) = prop_child(n, "feature") {
        for c in &f.children {
            match local(&c.name) {
                "Attribute" => {
                    let (type_ref, type_name) = feature_type(c);
                    e.attributes.push(Feature {
                        id: xid(c).unwrap_or("").to_string(),
                        visibility: c.attr("visibility").unwrap_or("").to_string(),
                        name: text(c, "name"),
                        type_ref,
                        type_name,
                        multiplicity: multiplicity(c),
                        default: expression(c, "initialValue"),
                        is_static: c.attr("ownerScope") == Some("classifier")
                            || c.attr("isStatic") == Some("true"),
                        ..Feature::default()
                    })
                }
                "Operation" | "Method" | "Reception" => {
                    let mut params = Vec::new();
                    if let Some(ps) = prop_child(c, "parameter") {
                        for p in ps.children.iter().filter(|p| local(&p.name) == "Parameter") {
                            let (type_ref, type_name) = feature_type(p);
                            params.push(Param {
                                direction: p.attr("kind").unwrap_or("in").to_string(),
                                name: text(p, "name"),
                                type_ref,
                                type_name,
                            });
                        }
                    }
                    // Umbrello writes the return type as an attribute of the operation.
                    if let Some(t) = c.attr("type") {
                        if !params.iter().any(|p| p.direction == "return") {
                            params.push(Param {
                                direction: "return".into(),
                                type_ref: Some(t.to_string()),
                                ..Param::default()
                            });
                        }
                    }
                    e.operations.push(Feature {
                        id: xid(c).unwrap_or("").to_string(),
                        visibility: c.attr("visibility").unwrap_or("").to_string(),
                        name: text(c, "name"),
                        is_static: c.attr("ownerScope") == Some("classifier"),
                        is_abstract: c.attr("isAbstract") == Some("true"),
                        params,
                        ..Feature::default()
                    })
                }
                _ => {}
            }
        }
    }
    let mut lits = Vec::new();
    descendants(n, "EnumerationLiteral", &mut lits);
    e.literals = lits.iter().map(|l| text(l, "name")).collect();
    match kind {
        "Association" | "AssociationClass" | "AssociationRole" => {
            let mut ends = Vec::new();
            descendants(n, "AssociationEnd", &mut ends);
            descendants(n, "AssociationEndRole", &mut ends);
            e.ends = ends
                .iter()
                .map(|c| End {
                    participant: first_ref(c, "participant").or_else(|| first_ref(c, "type")),
                    name: text(c, "name"),
                    multiplicity: multiplicity(c),
                    aggregation: match c.attr("aggregation").unwrap_or("none") {
                        "aggregate" => "shared".into(),
                        a => a.to_string(),
                    },
                    navigable: c.attr("isNavigable").map(|v| v == "true"),
                })
                .collect();
        }
        "Link" => {
            let mut ends = Vec::new();
            descendants(n, "LinkEnd", &mut ends);
            e.ends = ends
                .iter()
                .map(|c| End {
                    participant: first_ref(c, "instance"),
                    ..End::default()
                })
                .collect();
        }
        "Generalization" => {
            e.source = first_ref(n, "child").or_else(|| first_ref(n, "subtype"));
            e.target = first_ref(n, "parent").or_else(|| first_ref(n, "supertype"));
        }
        "Dependency" | "Abstraction" | "Usage" | "Permission" => {
            e.source = first_ref(n, "client");
            e.target = first_ref(n, "supplier");
        }
        "Include" => {
            e.source = first_ref(n, "base");
            e.target = first_ref(n, "addition");
        }
        "Extend" => {
            e.source = first_ref(n, "extension");
            e.target = first_ref(n, "base");
        }
        "Transition" => {
            e.source = first_ref(n, "source");
            e.target = first_ref(n, "target");
            e.guard = expression(n, "guard");
            if e.guard.is_empty() {
                if let Some(g) = find(n, "Guard") {
                    e.guard = expression(g, "expression");
                    if e.guard.is_empty() {
                        e.guard = text(g, "name");
                    }
                }
            }
            if let Some(t) = first_ref(n, "trigger") {
                e.trigger = format!("#{t}");
            }
            if let Some(eff) = prop_child(n, "effect") {
                let mut s = String::new();
                for c in &eff.children {
                    s = text(c, "name");
                    if s.is_empty() {
                        s = expression(c, "script");
                    }
                }
                e.effect = s;
            }
        }
        "Message" => {
            e.source = first_ref(n, "sender");
            e.target = first_ref(n, "receiver");
            if let Some(a) = first_ref(n, "action") {
                e.sort = format!("#{a}");
            } else if let Some(a) = prop_child(n, "action").and_then(|c| c.children.first()) {
                e.sort = match local(&a.name) {
                    "ReturnAction" => "reply".into(),
                    "CreateAction" => "createMessage".into(),
                    "SendAction" => "asynchCall".into(),
                    _ if a.attr("isAsynchronous") == Some("true") => "asynchCall".into(),
                    _ => "synchCall".into(),
                };
            }
        }
        "ClassifierRole" => {
            e.classifier = first_ref(n, "base");
        }
        "Object" | "NodeInstance" | "ComponentInstance" => {
            e.classifier = first_ref(n, "classifier");
        }
        "Pseudostate" => {
            e.sort = n.attr("kind").unwrap_or("initial").to_string();
            if e.sort == "branch" {
                e.sort = "choice".into();
            }
        }
        "Comment" => {
            e.doc = n
                .attr("body")
                .map(str::to_string)
                .unwrap_or_else(|| text(n, "body"));
            if e.doc.is_empty() {
                e.doc = e.name.clone();
            }
            e.annotated = refs(n, "annotatedElement");
        }
        _ => {}
    }
    e
}
