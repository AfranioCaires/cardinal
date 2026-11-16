//! What Enterprise Architect adds to the XMI 2 it exports: diagrams in its `xmi:Extension`
//! (`<diagram><elements><element geometry="Left=..;Top=..;Right=..;Bottom=.." subject="id"/>`), with tops
//! measured upwards as negative numbers, and library types named by language-prefixed ids (`EAJava_int`).

use std::collections::HashMap;

use cardinal_core::{DiagramKind, Rect};
use cardinal_readers::xml::XmlNode;

use crate::model::{draw, is_relation, EdgeView, El, Model, NodeView};
use crate::{build, xmi2, Page};

/// The name of a library type EA refers to by id, without the language prefix.
pub fn library_type(id: &str) -> &str {
    id.trim_start_matches("EAJava_")
        .trim_start_matches("EAnone_")
        .trim_start_matches("EAC++_")
        .trim_start_matches("EAC#_")
}

/// The diagrams of EA's extension.
pub fn pages(doc: &XmlNode, model: &Model, warnings: &mut Vec<String>) -> Vec<Page> {
    let mut diagrams = Vec::new();
    xmi2::find_tags(
        doc,
        &|n| n.name == "diagram" && n.child("elements").is_some(),
        &mut diagrams,
    );
    diagrams
        .into_iter()
        .map(|dg| page(dg, model, warnings))
        .collect()
}

/// `Left=10;Top=20;...` as a map.
fn geometry(text: &str) -> HashMap<&str, f32> {
    text.split(';')
        .filter_map(|kv| {
            let (k, text) = kv.split_once('=')?;
            Some((k.trim(), text.trim().parse().ok()?))
        })
        .collect()
}

/// One diagram: elements with `geometry` and the `subject` they show. Connectors are drawn between the
/// elements their relations join.
fn page(dg: &XmlNode, model: &Model, warnings: &mut Vec<String>) -> Page {
    let props = dg.child("properties");
    let name = props.and_then(|p| p.attr("name")).unwrap_or("").to_string();
    let kind = build::kind_from_name(props.and_then(|p| p.attr("type")).unwrap_or(""))
        .unwrap_or(DiagramKind::Class);
    let mut nodes = Vec::new();
    let mut by_model: HashMap<String, usize> = HashMap::new();
    let mut edge_ids = Vec::new();
    for el in dg
        .child("elements")
        .map(|e| e.children.as_slice())
        .unwrap_or(&[])
    {
        let Some(subject) = el.attr("subject") else {
            continue;
        };
        let sides = geometry(el.attr("geometry").unwrap_or(""));
        if let (Some(left), Some(top), Some(right), Some(bottom)) = (
            sides.get("Left"),
            sides.get("Top"),
            sides.get("Right"),
            sides.get("Bottom"),
        ) {
            if model.get(subject).is_some() {
                by_model.insert(subject.to_string(), nodes.len());
                nodes.push(NodeView {
                    model: Some(subject.to_string()),
                    rect: Rect::new(
                        *left,
                        top.abs().min(bottom.abs()),
                        right - left,
                        (bottom.abs() - top.abs()).abs(),
                    ),
                    ..NodeView::default()
                });
            }
        } else if model.get(subject).is_some() {
            edge_ids.push(subject.to_string());
        }
    }
    // EA lists only some connectors; every relation between two elements on the diagram is drawn.
    for element in model.order.iter().filter_map(|i| model.get(i)) {
        if is_relation(&element.kind) && !edge_ids.contains(&element.id) {
            let (source, target) = ends_of(element);
            if source.is_some_and(|a| by_model.contains_key(&a))
                && target.is_some_and(|b| by_model.contains_key(&b))
            {
                edge_ids.push(element.id.clone());
            }
        }
    }
    let edges = edge_ids
        .iter()
        .filter_map(|i| model.get(i))
        .map(|element| {
            let (source, target) = ends_of(element);
            EdgeView {
                model: Some(element.id.clone()),
                from: source.and_then(|a| by_model.get(&a).copied()),
                to: target.and_then(|b| by_model.get(&b).copied()),
                ..EdgeView::default()
            }
        })
        .collect::<Vec<_>>();
    Page {
        name: name.clone(),
        diagram: draw(model, kind, &name, &nodes, &edges, warnings),
    }
}

fn ends_of(el: &El) -> (Option<String>, Option<String>) {
    if el.ends.len() >= 2 {
        (
            el.ends[0].participant.clone(),
            el.ends[1].participant.clone(),
        )
    } else {
        (el.source.clone(), el.target.clone())
    }
}
