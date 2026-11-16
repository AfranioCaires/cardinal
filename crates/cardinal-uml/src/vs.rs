//! Visual Studio modeling projects (`.uml`, Visual Studio 2010 to 2015).
//!
//! A modeling project keeps its model in `ModelStore` XML files: a root `modelStoreModel` or `package`, and
//! elements (`class`, `Interface`, `enumeration`, `useCase`...) with a GUID `Id`. Relations sit under the element
//! they start from (`generalsInternal`, `targetEnds`, `suppliersInternal`) and point at the other end through a
//! moniker (`classMoniker Id="..." LastKnownName="Order"`). Element positions live in separate diagram files
//! (`.classdiagram`...), so the model is laid out automatically. Elements of other files of the project that this
//! one refers to are drawn by their last known name.

use std::collections::HashMap;

use cardinal_readers::text::decode_text;
use cardinal_readers::xml::{self, XmlNode};

use cardinal_i18n::tr;

use crate::model::{self, El, End, Feature, Model, Param};
use crate::{build, Error, Import};

/// Whether `bytes` is a Visual Studio model file.
pub fn looks_like(bytes: &[u8]) -> bool {
    let head = cardinal_readers::text::head(bytes, 3000);
    head.contains("schemas.microsoft.com/dsltools/ModelStore")
}

pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let text = decode_text(bytes);
    let doc = xml::parse(&text)?;
    let mut model = Model::default();
    let mut monikers = Vec::new();
    walk(&doc, None, &mut model, &mut monikers);
    // Classes of other files of the project, known here only by name, in file order.
    for (id, kind, name) in monikers {
        if model.get(&id).is_none()
            && matches!(
                kind.as_str(),
                "Class" | "Interface" | "Enumeration" | "UseCase" | "Actor" | "Component"
            )
        {
            let used = model.elems.values().any(|e| {
                e.target.as_deref() == Some(&id)
                    || e.ends.iter().any(|x| x.participant.as_deref() == Some(&id))
            });
            if used {
                model.add(El {
                    id,
                    kind,
                    name,
                    ..El::default()
                });
            }
        }
    }
    // Role names that repeat the class name are what VS fills in by default; they are not shown.
    let names: HashMap<String, String> = model
        .elems
        .iter()
        .map(|(k, e)| (k.clone(), e.name.clone()))
        .collect();
    for element in model.elems.values_mut() {
        for end in element.ends.iter_mut() {
            if end.participant.as_ref().and_then(|p| names.get(p)) == Some(&end.name) {
                end.name.clear();
            }
        }
    }
    model::finish(
        &model,
        Vec::new(),
        vec![tr!("uml.warn.vs_layouts").to_string()],
    )
}

/// The UML metaclass of a model store element, whose tag is the metaclass in camel case.
fn kind_of(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "class" => "Class",
        "Interface" | "interface" => "Interface",
        "enumeration" => "Enumeration",
        "package" => "Package",
        "useCase" => "UseCase",
        "actor" => "Actor",
        "component" => "Component",
        "comment" => "Comment",
        "generalization" => "Generalization",
        "association" => "Association",
        "dependency" => "Dependency",
        "interfaceRealization" => "InterfaceRealization",
        "include" => "Include",
        "extend" => "Extend",
        _ => return None,
    })
}

/// The first moniker under `node`: its id and last known name.
fn moniker(node: &XmlNode) -> Option<(String, String)> {
    for child in &node.children {
        if child.name.ends_with("Moniker") {
            if let Some(id) = child.attr("Id") {
                return Some((
                    id.to_string(),
                    child.attr("LastKnownName").unwrap_or("").to_string(),
                ));
            }
        }
        if let Some(found) = moniker(child) {
            return Some(found);
        }
    }
    None
}

fn record_monikers(node: &XmlNode, out: &mut Vec<(String, String, String)>) {
    for child in &node.children {
        if let (Some(id), Some(name)) = (child.attr("Id"), child.attr("LastKnownName")) {
            let kind = match child.name.as_str() {
                "classMoniker" => "Class",
                "interfaceMoniker" => "Interface",
                "enumerationMoniker" => "Enumeration",
                "useCaseMoniker" => "UseCase",
                "actorMoniker" => "Actor",
                "componentMoniker" => "Component",
                _ => "Type",
            };
            if !out.iter().any(|(known, _, _)| known == id) {
                out.push((id.to_string(), kind.to_string(), name.to_string()));
            }
        }
        record_monikers(child, out);
    }
}

fn vis(node: &XmlNode) -> String {
    node.attr("visibility").unwrap_or("Public").to_string()
}

/// `lower..upper` from `lowerValueInternal`/`upperValueInternal`.
fn multiplicity(node: &XmlNode) -> String {
    let bound = |k: &str| {
        node.child(k)
            .and_then(|c| c.children.first())
            .and_then(|l| l.attr("value"))
    };
    build::multiplicity(bound("lowerValueInternal"), bound("upperValueInternal"))
}

fn type_of(node: &XmlNode) -> (Option<String>, String) {
    match node.child("type_NamedElement").and_then(moniker) {
        Some((id, name)) => (Some(id), name),
        None => (None, String::new()),
    }
}

/// The elements under `node` with tag `tag`, at any depth below the wrapper tags VS puts around them.
fn all<'a>(node: &'a XmlNode, tag: &str, out: &mut Vec<&'a XmlNode>) {
    for child in &node.children {
        if child.name == tag {
            out.push(child);
        } else if kind_of(&child.name).is_none() {
            all(child, tag, out);
        }
    }
}

fn walk(
    node: &XmlNode,
    owner: Option<&str>,
    model: &mut Model,
    monikers: &mut Vec<(String, String, String)>,
) {
    record_monikers(node, monikers);
    walk_inner(node, owner, model);
}

fn walk_inner(node: &XmlNode, owner: Option<&str>, model: &mut Model) {
    let mut here = owner.map(str::to_string);
    if let (Some(kind), Some(id)) = (kind_of(&node.name), node.attr("Id")) {
        let mut el = El {
            id: id.to_string(),
            kind: kind.to_string(),
            name: node
                .attr("name")
                .unwrap_or("")
                .replace("<<", "«")
                .replace(">>", "»"),
            owner: owner.map(str::to_string),
            is_abstract: node.attr("isAbstract") == Some("true"),
            ..El::default()
        };
        let mut st = Vec::new();
        all(node, "stereotypeInstance", &mut st);
        el.stereotypes = st
            .iter()
            .filter_map(|s| s.attr("name"))
            .map(str::to_string)
            .collect();
        let mut props = Vec::new();
        all(node, "property", &mut props);
        for property in props {
            let (type_ref, type_name) = type_of(property);
            el.attributes.push(Feature {
                id: property.attr("Id").unwrap_or("").to_string(),
                visibility: vis(property),
                name: property.attr("name").unwrap_or("").to_string(),
                type_ref,
                type_name,
                multiplicity: multiplicity(property),
                is_static: property.attr("isStatic") == Some("true"),
                ..Feature::default()
            });
        }
        let mut ops = Vec::new();
        all(node, "operation", &mut ops);
        for operation in ops {
            let mut ps = Vec::new();
            all(operation, "parameter", &mut ps);
            el.operations.push(Feature {
                id: operation.attr("Id").unwrap_or("").to_string(),
                visibility: vis(operation),
                name: operation.attr("name").unwrap_or("").to_string(),
                is_static: operation.attr("isStatic") == Some("true"),
                is_abstract: operation.attr("isAbstract") == Some("true"),
                params: ps
                    .iter()
                    .map(|parameter| {
                        let (type_ref, type_name) = type_of(parameter);
                        Param {
                            direction: parameter
                                .attr("direction")
                                .unwrap_or("In")
                                .to_ascii_lowercase(),
                            name: parameter.attr("name").unwrap_or("").to_string(),
                            type_ref,
                            type_name,
                        }
                    })
                    .collect(),
                ..Feature::default()
            });
        }
        let mut lits = Vec::new();
        all(node, "enumerationLiteral", &mut lits);
        el.literals = lits
            .iter()
            .filter_map(|l| l.attr("name"))
            .map(str::to_string)
            .collect();
        let target = moniker(node).map(|x| x.0);
        match kind {
            "Generalization" | "Dependency" | "InterfaceRealization" | "Include" | "Extend" => {
                el.source = owner.map(str::to_string);
                el.target = target;
            }
            "Association" => {
                let mut ends = Vec::new();
                all(node, "memberEnd", &mut ends);
                let parts = [owner.map(str::to_string), target];
                el.ends = ends
                    .iter()
                    .zip(parts)
                    .map(|(x, p)| End {
                        participant: p,
                        name: x.attr("name").unwrap_or("").to_string(),
                        multiplicity: multiplicity(x),
                        aggregation: x.attr("aggregation").unwrap_or("None").to_ascii_lowercase(),
                        navigable: Some(x.attr("isNavigableOwned") != Some("false")),
                    })
                    .collect();
            }
            "Comment" => {
                el.doc = node
                    .child("body")
                    .map(|b| b.text.trim().to_string())
                    .unwrap_or_default();
            }
            _ => {}
        }
        // Features belong to their class; only nested elements are walked further.
        let is_relation = crate::model::is_relation(kind);
        here = if is_relation {
            owner.map(str::to_string)
        } else {
            Some(id.to_string())
        };
        model.add(el);
        if is_relation {
            return;
        }
    }
    for child in &node.children {
        if matches!(
            child.name.as_str(),
            "ownedAttributesInternal" | "ownedOperationsInternal" | "ownedOperations"
        ) {
            continue;
        }
        walk_inner(child, here.as_deref(), model);
    }
}
