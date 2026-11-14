//! Visual Studio modeling projects (`.uml`, Visual Studio 2010 to 2015).
//!
//! A modeling project keeps its model in `ModelStore` XML files: a root `modelStoreModel` or `package`, and
//! elements (`class`, `Interface`, `enumeration`, `useCase`...) with a GUID `Id`. Relations sit under the element
//! they start from (`generalsInternal`, `targetEnds`, `suppliersInternal`) and point at the other end through a
//! moniker (`classMoniker Id="..." LastKnownName="Order"`). Element positions live in separate diagram files
//! (`.classdiagram`...), so the model is laid out automatically. Elements of other files of the project that this
//! one refers to are drawn by their last known name.

use std::collections::HashMap;

use cardinal_legacy::xml::{self, XmlNode};

use crate::model::{auto_pages, El, End, Feature, Model, Param};
use crate::{Error, Import};

/// Whether `bytes` is a Visual Studio model file.
pub fn looks_like(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(3000)]);
    head.contains("schemas.microsoft.com/dsltools/ModelStore")
}

pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let text = xml::decode_text(bytes);
    let doc = xml::parse(&text).map_err(|e| Error::Xml(e.to_string()))?;
    let mut m = Model::default();
    let mut monikers = HashMap::new();
    walk(&doc, None, &mut m, &mut monikers);
    // Classes of other files of the project, known here only by name.
    for (id, (kind, name)) in monikers {
        if m.get(&id).is_none()
            && matches!(
                kind.as_str(),
                "Class" | "Interface" | "Enumeration" | "UseCase" | "Actor" | "Component"
            )
        {
            let used = m.elems.values().any(|e| {
                e.target.as_deref() == Some(&id)
                    || e.ends.iter().any(|x| x.participant.as_deref() == Some(&id))
            });
            if used {
                m.add(El {
                    id,
                    kind,
                    name,
                    ..El::default()
                });
            }
        }
    }
    // Role names that repeat the class name are what VS fills in by default; they are not shown.
    let names: HashMap<String, String> = m
        .elems
        .iter()
        .map(|(k, e)| (k.clone(), e.name.clone()))
        .collect();
    for e in m.elems.values_mut() {
        for end in e.ends.iter_mut() {
            if end.participant.as_ref().and_then(|p| names.get(p)) == Some(&end.name) {
                end.name.clear();
            }
        }
    }
    let pages = auto_pages(&m);
    if pages.is_empty() {
        return Err(Error::Empty);
    }
    Ok(Import {
        pages,
        warnings: vec![
            "Visual Studio keeps diagram layouts in separate files; the model was laid out automatically".into(),
        ],
    })
}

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

/// The first moniker under `n`: its id and last known name.
fn moniker(n: &XmlNode) -> Option<(String, String)> {
    for c in &n.children {
        if c.name.ends_with("Moniker") {
            if let Some(id) = c.attr("Id") {
                return Some((
                    id.to_string(),
                    c.attr("LastKnownName").unwrap_or("").to_string(),
                ));
            }
        }
        if let Some(r) = moniker(c) {
            return Some(r);
        }
    }
    None
}

fn record_monikers(n: &XmlNode, out: &mut HashMap<String, (String, String)>) {
    for c in &n.children {
        if let (Some(id), Some(name)) = (c.attr("Id"), c.attr("LastKnownName")) {
            let kind = match c.name.as_str() {
                "classMoniker" => "Class",
                "interfaceMoniker" => "Interface",
                "enumerationMoniker" => "Enumeration",
                "useCaseMoniker" => "UseCase",
                "actorMoniker" => "Actor",
                "componentMoniker" => "Component",
                _ => "Type",
            };
            out.entry(id.to_string())
                .or_insert((kind.to_string(), name.to_string()));
        }
        record_monikers(c, out);
    }
}

fn vis(n: &XmlNode) -> String {
    n.attr("visibility")
        .unwrap_or("Public")
        .to_ascii_lowercase()
}

/// `lower..upper` from `lowerValueInternal`/`upperValueInternal`.
fn multiplicity(n: &XmlNode) -> String {
    let v = |k: &str| {
        n.child(k)
            .and_then(|c| c.children.first())
            .and_then(|l| l.attr("value"))
            .map(str::to_string)
    };
    match (v("lowerValueInternal"), v("upperValueInternal")) {
        (Some(l), Some(u)) if l == u => u,
        (Some(l), Some(u)) => format!("{l}..{u}"),
        (None, Some(u)) => u,
        (Some(l), None) => l,
        _ => String::new(),
    }
}

fn type_of(n: &XmlNode) -> (Option<String>, String) {
    match n.child("type_NamedElement").and_then(moniker) {
        Some((id, name)) => (Some(id), name),
        None => (None, String::new()),
    }
}

/// The elements under `n` with tag `tag`, at any depth below the wrapper tags VS puts around them.
fn all<'a>(n: &'a XmlNode, tag: &str, out: &mut Vec<&'a XmlNode>) {
    for c in &n.children {
        if c.name == tag {
            out.push(c);
        } else if kind_of(&c.name).is_none() {
            all(c, tag, out);
        }
    }
}

fn walk(
    n: &XmlNode,
    owner: Option<&str>,
    m: &mut Model,
    monikers: &mut HashMap<String, (String, String)>,
) {
    record_monikers(n, monikers);
    walk_inner(n, owner, m);
}

fn walk_inner(n: &XmlNode, owner: Option<&str>, m: &mut Model) {
    let mut here = owner.map(str::to_string);
    if let (Some(kind), Some(id)) = (kind_of(&n.name), n.attr("Id")) {
        let mut e = El {
            id: id.to_string(),
            kind: kind.to_string(),
            name: n
                .attr("name")
                .unwrap_or("")
                .replace("<<", "«")
                .replace(">>", "»"),
            owner: owner.map(str::to_string),
            is_abstract: n.attr("isAbstract") == Some("true"),
            ..El::default()
        };
        let mut st = Vec::new();
        all(n, "stereotypeInstance", &mut st);
        e.stereotypes = st
            .iter()
            .filter_map(|s| s.attr("name"))
            .map(str::to_string)
            .collect();
        let mut props = Vec::new();
        all(n, "property", &mut props);
        for p in props {
            let (type_ref, type_name) = type_of(p);
            e.attributes.push(Feature {
                id: p.attr("Id").unwrap_or("").to_string(),
                visibility: vis(p),
                name: p.attr("name").unwrap_or("").to_string(),
                type_ref,
                type_name,
                multiplicity: multiplicity(p),
                is_static: p.attr("isStatic") == Some("true"),
                ..Feature::default()
            });
        }
        let mut ops = Vec::new();
        all(n, "operation", &mut ops);
        for o in ops {
            let mut ps = Vec::new();
            all(o, "parameter", &mut ps);
            e.operations.push(Feature {
                id: o.attr("Id").unwrap_or("").to_string(),
                visibility: vis(o),
                name: o.attr("name").unwrap_or("").to_string(),
                is_static: o.attr("isStatic") == Some("true"),
                is_abstract: o.attr("isAbstract") == Some("true"),
                params: ps
                    .iter()
                    .map(|p| {
                        let (type_ref, type_name) = type_of(p);
                        Param {
                            direction: p.attr("direction").unwrap_or("In").to_ascii_lowercase(),
                            name: p.attr("name").unwrap_or("").to_string(),
                            type_ref,
                            type_name,
                        }
                    })
                    .collect(),
                ..Feature::default()
            });
        }
        let mut lits = Vec::new();
        all(n, "enumerationLiteral", &mut lits);
        e.literals = lits
            .iter()
            .filter_map(|l| l.attr("name"))
            .map(str::to_string)
            .collect();
        let target = moniker(n).map(|x| x.0);
        match kind {
            "Generalization" | "Dependency" | "InterfaceRealization" | "Include" | "Extend" => {
                e.source = owner.map(str::to_string);
                e.target = target;
            }
            "Association" => {
                let mut ends = Vec::new();
                all(n, "memberEnd", &mut ends);
                let parts = [owner.map(str::to_string), target];
                e.ends = ends
                    .iter()
                    .zip(parts)
                    .map(|(x, p)| End {
                        participant: p,
                        name: x.attr("name").unwrap_or("").to_string(),
                        multiplicity: multiplicity(x),
                        aggregation: x.attr("aggregation").unwrap_or("None").to_ascii_lowercase(),
                        navigable: Some(x.attr("isNavigableOwned") != Some("false")),
                        visibility: String::new(),
                    })
                    .collect();
            }
            "Comment" => {
                e.doc = n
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
        m.add(e);
        if is_relation {
            return;
        }
    }
    for c in &n.children {
        if matches!(
            c.name.as_str(),
            "ownedAttributesInternal" | "ownedOperationsInternal" | "ownedOperations"
        ) {
            continue;
        }
        walk_inner(c, here.as_deref(), m);
    }
}
