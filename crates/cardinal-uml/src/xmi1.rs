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
    let text = tag.rsplit(':').next().unwrap_or(tag);
    text.rsplit('.').next().unwrap_or(text)
}

fn xid(node: &XmlNode) -> Option<&str> {
    node.attr("xmi.id").or_else(|| node.attr("xmi:id"))
}

/// The child tag holding property `key` (`UML:ModelElement.name` for `name`).
fn prop_child<'a>(node: &'a XmlNode, key: &str) -> Option<&'a XmlNode> {
    node.children.iter().find(|c| {
        let text = c.name.rsplit(':').next().unwrap_or(&c.name);
        text.contains('.') && text.rsplit('.').next() == Some(key)
    })
}

/// A text property: the attribute, or the text of the property tag.
fn text(node: &XmlNode, key: &str) -> String {
    if let Some(text) = node.attr(key) {
        return text.to_string();
    }
    prop_child(node, key)
        .map(|c| c.text.trim().to_string())
        .unwrap_or_default()
}

/// The ids a reference property holds: the attribute (space separated), or the `xmi.idref` of the tags in
/// the property tag.
fn refs(node: &XmlNode, key: &str) -> Vec<String> {
    if let Some(text) = node.attr(key) {
        return text.split_whitespace().map(str::to_string).collect();
    }
    let Some(property) = prop_child(node, key) else {
        return Vec::new();
    };
    property
        .children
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

fn first_ref(node: &XmlNode, key: &str) -> Option<String> {
    refs(node, key).into_iter().next()
}

/// Every descendant tag with metaclass `kind`.
pub(crate) fn descendants<'a>(node: &'a XmlNode, kind: &str, out: &mut Vec<&'a XmlNode>) {
    for child in &node.children {
        if local(&child.name) == kind {
            out.push(child);
        }
        descendants(child, kind, out);
    }
}

fn find<'a>(node: &'a XmlNode, kind: &str) -> Option<&'a XmlNode> {
    let mut found = Vec::new();
    descendants(node, kind, &mut found);
    found.into_iter().next()
}

/// `0..*` from a multiplicity attribute or a `Multiplicity` with ranges.
fn multiplicity(node: &XmlNode) -> String {
    if let Some(value) = node.attr("multiplicity") {
        return value.to_string();
    }
    let Some(property) = prop_child(node, "multiplicity") else {
        return String::new();
    };
    let mut ranges = Vec::new();
    descendants(property, "MultiplicityRange", &mut ranges);
    build::multiplicity_ranges(
        ranges
            .iter()
            .map(|r| build::multiplicity(Some(&text(r, "lower")), Some(&text(r, "upper")))),
    )
}

/// The body of an expression property (`initialValue`, `guard`...).
fn expression(node: &XmlNode, key: &str) -> String {
    if let Some(value) = node.attr(key) {
        return value.to_string();
    }
    let Some(property) = prop_child(node, key) else {
        return String::new();
    };
    let mut out = String::new();
    fn body(node: &XmlNode, out: &mut String) {
        if out.is_empty() {
            if let Some(text) = node.attr("body") {
                *out = text.to_string();
            } else if local(&node.name) == "body" || node.name.ends_with(".body") {
                *out = node.text.trim().to_string();
            }
        }
        for child in &node.children {
            body(child, out);
        }
    }
    body(property, &mut out);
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
    let mut model = Model::default();
    let mut raw = HashMap::new();
    walk(doc, None, &mut model, &mut raw);
    // Second pass: stereotypes, triggers and message actions are references to other elements.
    let name_of = |id: &str| {
        raw.get(id)
            .map(|r: &Raw| r.name.clone())
            .unwrap_or_default()
    };
    for element in model.elems.values_mut() {
        element.stereotypes = element
            .stereotypes
            .iter()
            .filter_map(|s| match raw.get(s.as_str()) {
                Some(r) if !r.name.is_empty() => Some(r.name.clone()),
                Some(_) => None,
                None if !s.contains(['-', ':', '.']) && s.len() < 40 => Some(s.clone()),
                None => None,
            })
            .collect();
        if let Some(trigger) = element.trigger.strip_prefix('#') {
            element.trigger = name_of(trigger);
        }
        if let Some(text) = element.sort.strip_prefix('#') {
            element.sort = match raw.get(text) {
                Some(action) if action.kind == "ReturnAction" => "reply".into(),
                Some(action) if action.kind == "CreateAction" => "createMessage".into(),
                Some(action) if action.kind == "DestroyAction" => "deleteMessage".into(),
                Some(action) if action.kind == "SendAction" || action.asynchronous => {
                    "asynchCall".into()
                }
                _ => "synchCall".into(),
            };
        }
    }
    model
}

fn walk(node: &XmlNode, owner: Option<&str>, model: &mut Model, raw: &mut HashMap<String, Raw>) {
    let mut here = owner.map(str::to_string);
    if let Some(id) = xid(node) {
        let kind = local(&node.name).to_string();
        let name = text(node, "name");
        raw.insert(
            id.to_string(),
            Raw {
                kind: kind.clone(),
                name: name.clone(),
                asynchronous: node.attr("isAsynchronous") == Some("true"),
            },
        );
        if NODES.contains(&kind.as_str()) {
            let el = element(node, id, &kind, name, owner);
            here = Some(id.to_string());
            model.add(el);
        }
    }
    for child in &node.children {
        walk(child, here.as_deref(), model, raw);
    }
}

fn feature_type(node: &XmlNode) -> (Option<String>, String) {
    let reference = first_ref(node, "type");
    // Umbrello and some exporters write the type name instead of an id.
    match reference {
        Some(type_name) if type_name.contains(' ') || type_name.len() < 3 => (None, type_name),
        other => (other, String::new()),
    }
}

fn element(node: &XmlNode, id: &str, kind: &str, name: String, owner: Option<&str>) -> El {
    let mut el = El {
        id: id.to_string(),
        kind: match kind {
            "ActivityGraph" => "Activity".into(),
            "Primitive" => "PrimitiveType".into(),
            "Subsystem" | "Model" => "Package".into(),
            "Exception" => "Signal".into(),
            other => other.to_string(),
        },
        name,
        owner: owner.map(str::to_string),
        is_abstract: node.attr("isAbstract") == Some("true"),
        stereotypes: refs(node, "stereotype"),
        ..El::default()
    };
    el.doc = node.attr("comment").map(str::to_string).unwrap_or_default();
    let mut tags = Vec::new();
    descendants(node, "TaggedValue", &mut tags);
    for tagged in tags {
        let tag = tagged.attr("tag").map(str::to_string).unwrap_or_else(|| {
            find(tagged, "TagDefinition")
                .map(|d| text(d, "name"))
                .unwrap_or_default()
        });
        if tag == "documentation" {
            let value = tagged
                .attr("value")
                .map(str::to_string)
                .unwrap_or_else(|| text(tagged, "dataValue"));
            if !value.is_empty() {
                el.doc = value;
            }
        }
    }
    if let Some(features) = prop_child(node, "feature") {
        for feature in &features.children {
            match local(&feature.name) {
                "Attribute" => {
                    let (type_ref, type_name) = feature_type(feature);
                    el.attributes.push(Feature {
                        id: xid(feature).unwrap_or("").to_string(),
                        visibility: feature.attr("visibility").unwrap_or("").to_string(),
                        name: text(feature, "name"),
                        type_ref,
                        type_name,
                        multiplicity: multiplicity(feature),
                        default: expression(feature, "initialValue"),
                        is_static: feature.attr("ownerScope") == Some("classifier")
                            || feature.attr("isStatic") == Some("true"),
                        ..Feature::default()
                    })
                }
                "Operation" | "Method" | "Reception" => {
                    let mut params = Vec::new();
                    if let Some(ps) = prop_child(feature, "parameter") {
                        for param in ps.children.iter().filter(|p| local(&p.name) == "Parameter") {
                            let (type_ref, type_name) = feature_type(param);
                            params.push(Param {
                                direction: param.attr("kind").unwrap_or("in").to_string(),
                                name: text(param, "name"),
                                type_ref,
                                type_name,
                            });
                        }
                    }
                    // Umbrello writes the return type as an attribute of the operation.
                    if let Some(return_type) = feature.attr("type") {
                        if !params.iter().any(|p| p.direction == "return") {
                            params.push(Param {
                                direction: "return".into(),
                                type_ref: Some(return_type.to_string()),
                                ..Param::default()
                            });
                        }
                    }
                    el.operations.push(Feature {
                        id: xid(feature).unwrap_or("").to_string(),
                        visibility: feature.attr("visibility").unwrap_or("").to_string(),
                        name: text(feature, "name"),
                        is_static: feature.attr("ownerScope") == Some("classifier"),
                        is_abstract: feature.attr("isAbstract") == Some("true"),
                        params,
                        ..Feature::default()
                    })
                }
                _ => {}
            }
        }
    }
    let mut lits = Vec::new();
    descendants(node, "EnumerationLiteral", &mut lits);
    el.literals = lits.iter().map(|l| text(l, "name")).collect();
    match kind {
        "Association" | "AssociationClass" | "AssociationRole" => {
            let mut ends = Vec::new();
            descendants(node, "AssociationEnd", &mut ends);
            descendants(node, "AssociationEndRole", &mut ends);
            el.ends = ends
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
            descendants(node, "LinkEnd", &mut ends);
            el.ends = ends
                .iter()
                .map(|c| End {
                    participant: first_ref(c, "instance"),
                    ..End::default()
                })
                .collect();
        }
        "Generalization" => {
            el.source = first_ref(node, "child").or_else(|| first_ref(node, "subtype"));
            el.target = first_ref(node, "parent").or_else(|| first_ref(node, "supertype"));
        }
        "Dependency" | "Abstraction" | "Usage" | "Permission" => {
            el.source = first_ref(node, "client");
            el.target = first_ref(node, "supplier");
        }
        "Include" => {
            el.source = first_ref(node, "base");
            el.target = first_ref(node, "addition");
        }
        "Extend" => {
            el.source = first_ref(node, "extension");
            el.target = first_ref(node, "base");
        }
        "Transition" => {
            el.source = first_ref(node, "source");
            el.target = first_ref(node, "target");
            el.guard = expression(node, "guard");
            if el.guard.is_empty() {
                if let Some(guard) = find(node, "Guard") {
                    el.guard = expression(guard, "expression");
                    if el.guard.is_empty() {
                        el.guard = text(guard, "name");
                    }
                }
            }
            if let Some(trigger) = first_ref(node, "trigger") {
                el.trigger = format!("#{trigger}");
            }
            if let Some(eff) = prop_child(node, "effect") {
                let mut effect = String::new();
                for child in &eff.children {
                    effect = text(child, "name");
                    if effect.is_empty() {
                        effect = expression(child, "script");
                    }
                }
                el.effect = effect;
            }
        }
        "Message" => {
            el.source = first_ref(node, "sender");
            el.target = first_ref(node, "receiver");
            if let Some(action) = first_ref(node, "action") {
                el.sort = format!("#{action}");
            } else if let Some(action) = prop_child(node, "action").and_then(|c| c.children.first())
            {
                el.sort = match local(&action.name) {
                    "ReturnAction" => "reply".into(),
                    "CreateAction" => "createMessage".into(),
                    "SendAction" => "asynchCall".into(),
                    _ if action.attr("isAsynchronous") == Some("true") => "asynchCall".into(),
                    _ => "synchCall".into(),
                };
            }
        }
        "ClassifierRole" => {
            el.classifier = first_ref(node, "base");
        }
        "Object" | "NodeInstance" | "ComponentInstance" => {
            el.classifier = first_ref(node, "classifier");
        }
        "Pseudostate" => {
            el.sort = node.attr("kind").unwrap_or("initial").to_string();
            if el.sort == "branch" {
                el.sort = "choice".into();
            }
        }
        "Comment" => {
            el.doc = node
                .attr("body")
                .map(str::to_string)
                .unwrap_or_else(|| text(node, "body"));
            if el.doc.is_empty() {
                el.doc = el.name.clone();
            }
            el.annotated = refs(node, "annotatedElement");
        }
        _ => {}
    }
    el
}
