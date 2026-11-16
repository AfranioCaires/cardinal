//! Astah SysML and Astah System Safety projects (`.axmz`).
//!
//! An `.axmz` is a ZIP archive of Eclipse-style XMI files: the UML/SysML model (`sysml-model.auml`, read by
//! [`crate::xmi2`]), its diagrams (`sysml-model.axmi`: presentations with a `location`, a size and a `model`
//! reference into the model file), and for safety analyses the GSN and STAMP models (`model.gsn`,
//! `model.stamp`) with their diagrams (`*.gsnnotation`, `*.stampnotation`: shapes with `bounds` and edges with
//! `waypoint`s, each pointing at its model element).

use std::collections::HashMap;

use cardinal_core::{DiagramKind, Point, Rect};
use cardinal_readers::text::decode_text;
use cardinal_readers::xml::{self, XmlNode};
use cardinal_readers::zip;

use cardinal_i18n::tr;

use crate::model::{self, draw, EdgeView, Model, NodeView};
use crate::{build, xmi2, Error, Import, Page};

/// The parts of an archive read as XML: the model, its diagrams and the safety notations.
fn is_xml_part(name: &str) -> bool {
    [".auml", ".axmi", ".gsn", ".stamp", "notation"]
        .iter()
        .any(|s| name.ends_with(s))
}

/// Whether `bytes` is an Astah `.axmz` archive.
pub fn looks_like(bytes: &[u8]) -> bool {
    zip::is_zip(bytes)
        && zip::entries(bytes)
            .iter()
            .any(|e| e.name.ends_with(".auml") || e.name.ends_with("project.axmp"))
}

pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let mut warnings = Vec::new();
    let mut files: Vec<(String, XmlNode)> = Vec::new();
    // Every XML entry is read for the names of elements; only the parts drawn from are reported when unreadable.
    for entry in zip::entries(bytes) {
        let doc = zip::extract(bytes, &entry)
            .ok_or(None)
            .and_then(|b| xml::parse(&decode_text(&b)).map_err(Some));
        match doc {
            Ok(doc) => files.push((entry.name, doc)),
            Err(_) if !is_xml_part(&entry.name) => {}
            Err(None) => warnings.push(tr!(
                "uml.warn.unreadable_part",
                part = entry.name,
                error = tr!("uml.error.unreadable")
            )),
            Err(Some(err)) => warnings.push(tr!(
                "uml.warn.unreadable_part",
                part = entry.name,
                error = err
            )),
        }
    }
    fn file<'a>(
        files: &'a [(String, XmlNode)],
        suffix: &'a str,
    ) -> impl Iterator<Item = &'a XmlNode> {
        files
            .iter()
            .filter(move |(n, _)| n.ends_with(suffix))
            .map(|(_, d)| d)
    }
    let model_doc = file(&files, ".auml")
        .next()
        .ok_or_else(|| Error::Missing(".auml".into()))?;
    let model = xmi2::read_model(model_doc);
    // Names of everything with an id, for parts and other elements the UML model keeps inside others.
    let mut names = HashMap::new();
    let mut flows = HashMap::new();
    for (_, node) in &files {
        collect_names(node, &mut names, &mut flows);
    }
    let mut pages = Vec::new();
    for document in file(&files, ".axmi") {
        for dg in roots(document).filter(|n| n.name.ends_with("Diagram")) {
            pages.push(sysml_page(dg, &model, &names, &flows, &mut warnings));
        }
        let tables = roots(document)
            .filter(|n| n.name.ends_with("Table") || n.name.ends_with("Matrix"))
            .count();
        if tables > 0 {
            warnings.push(tr!("uml.warn.table_views", count = tables));
        }
    }
    for document in file(&files, "notation") {
        for dg in roots(document).filter(|n| n.children.iter().any(|c| c.name == "ownedElement")) {
            pages.push(notation_page(dg, &names, &mut warnings));
        }
    }
    model::finish(&model, pages, warnings)
}

/// The top-level elements of an XMI file (under `xmi:XMI`, or the root itself).
fn roots(node: &XmlNode) -> impl Iterator<Item = &XmlNode> {
    let top = node.children.iter().find(|c| !c.name.starts_with('?'));
    let list: Vec<&XmlNode> = match top {
        Some(root) if root.name == "xmi:XMI" => root.children.iter().collect(),
        Some(root) => vec![root],
        None => Vec::new(),
    };
    list.into_iter()
}

/// What an element with an id is called: `G1\nstatement` for GSN, the name, or the text of its label.
#[derive(Clone, Default)]
struct Named {
    kind: String,
    text: String,
    type_ref: Option<String>,
}

/// The source and target of the information flow each connector realizes, by connector id.
type Flows = HashMap<String, (String, String)>;

fn collect_names(node: &XmlNode, out: &mut HashMap<String, Named>, flows: &mut Flows) {
    if let (Some(connectors), Some(source), Some(target)) = (
        node.attr("realizingConnector"),
        node.attr("informationSource"),
        node.attr("informationTarget"),
    ) {
        for connector in connectors.split_whitespace() {
            flows.insert(
                connector.to_string(),
                (source.to_string(), target.to_string()),
            );
        }
    }
    if let Some(id) = node.attr("xmi:id") {
        let kind = node
            .attr("xmi:type")
            .unwrap_or(&node.name)
            .rsplit(':')
            .next()
            .unwrap_or("")
            .to_string();
        let text = match (node.attr("identifier"), node.attr("content")) {
            (Some(identifier), Some(content)) if !content.is_empty() => {
                format!("{identifier}\n{content}")
            }
            (Some(i), _) => i.to_string(),
            _ => node.attr("name").unwrap_or("").to_string(),
        };
        out.insert(
            id.to_string(),
            Named {
                kind,
                text,
                type_ref: node.attr("type").map(str::to_string),
            },
        );
    }
    for child in &node.children {
        collect_names(child, out, flows);
    }
}

/// The id after `#` in an `href`.
fn href(parent: &XmlNode, child: &str) -> Option<String> {
    let node = parent.children.iter().find(|c| c.name == child)?;
    let text = node.attr("href")?;
    Some(text.rsplit('#').next().unwrap_or(text).to_string())
}

fn f(node: &XmlNode, text: &str) -> f32 {
    node.attr(text).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

fn fill_of(presentation: &XmlNode) -> Option<cardinal_core::Color> {
    let style = presentation.child("localStyle")?;
    let node = style
        .children
        .iter()
        .find(|e| e.attr("key") == Some("fill.color"))?;
    build::color(node.attr("value")?, &build::ASTAH_DEFAULT_FILLS)
}

/// A SysML or UML diagram of `sysml-model.axmi`.
fn sysml_page(
    dg: &XmlNode,
    model: &Model,
    names: &HashMap<String, Named>,
    flows: &Flows,
    warnings: &mut Vec<String>,
) -> Page {
    let name = dg.attr("name").unwrap_or("").to_string();
    let kind = build::kind_from_name(&dg.name).unwrap_or(DiagramKind::Class);
    let mut nodes = Vec::new();
    let mut index = HashMap::new();
    let mut edges_raw = Vec::new();
    // The model element each node presentation shows, to orient item flows.
    let mut shown = Vec::new();
    for presentation in dg.children.iter().filter(|c| c.name == "presentations") {
        let ty = presentation
            .attr("xmi:type")
            .unwrap_or("")
            .rsplit(':')
            .next()
            .unwrap_or("");
        if presentation.attr("sourcePresentation").is_some() {
            edges_raw.push(presentation);
            continue;
        }
        let Some((x, y)) = presentation
            .attr("location")
            .and_then(|l| l.split_once(','))
        else {
            continue;
        };
        if ty == "FramePresentation" {
            continue;
        }
        let rect = Rect::new(
            x.trim().parse().unwrap_or(0.0),
            y.trim().parse().unwrap_or(0.0),
            f(presentation, "width"),
            f(presentation, "height"),
        );
        let element_id = href(presentation, "model");
        let mut node_view = NodeView {
            rect,
            fill: fill_of(presentation),
            ..NodeView::default()
        };
        match element_id.clone() {
            // The block an internal block diagram shows the inside of: a frame around its parts.
            Some(id) if presentation.attr("subElements").is_some() => {
                node_view.text = names.get(&id).map(|n| n.text.clone()).unwrap_or_default();
                node_view.shape = Some("free_container");
            }
            Some(id) if model.get(&id).is_some() => node_view.model = Some(id),
            Some(id) => {
                // Parts, ports and other elements the model keeps inside a block: `name : Type`.
                let named = names.get(&id).cloned().unwrap_or_default();
                let type_name = named
                    .type_ref
                    .as_ref()
                    .and_then(|t| names.get(t))
                    .map(|t| t.text.clone())
                    .unwrap_or_default();
                node_view.text = if type_name.is_empty() {
                    named.text
                } else {
                    format!("{} : {type_name}", named.text)
                };
                node_view.shape = Some(if ty.contains("Port") {
                    "free_rectangle"
                } else {
                    "uml_class"
                });
            }
            None => {
                // Plain rectangles group parts; as containers they sit behind them instead of covering them.
                node_view.shape = Some(match ty {
                    "NotePresentation" => build::note_shape(kind),
                    "RectPresentation" => "free_container",
                    _ => "free_rectangle",
                });
                node_view.text = presentation
                    .attr("body")
                    .or_else(|| presentation.attr("text"))
                    .unwrap_or("")
                    .to_string();
            }
        }
        if let Some(id) = presentation.attr("xmi:id") {
            index.insert(id.to_string(), nodes.len());
        }
        shown.push(element_id);
        nodes.push(node_view);
    }
    // Item flows: the connector they travel on is drawn, pointing from the flow's source to its target.
    let ends: Vec<Option<bool>> = edges_raw
        .iter()
        .map(|presentation| {
            let (_, target) = flows.get(&href(presentation, "model")?)?;
            let to = presentation
                .attr("targetPresentation")
                .and_then(|s| index.get(s))?;
            Some(shown[*to].as_deref() == Some(target.as_str()))
        })
        .collect();
    let edges = edges_raw
        .into_iter()
        .map(|presentation| {
            let points = presentation
                .children
                .iter()
                .filter(|c| c.name == "points")
                .filter_map(|c| {
                    let (x, text) = c.text.split_once(',')?;
                    Some(Point::new(
                        x.trim().parse().ok()?,
                        text.trim().parse().ok()?,
                    ))
                })
                .collect();
            EdgeView {
                model: href(presentation, "model").filter(|i| model.get(i).is_some()),
                from: presentation
                    .attr("sourcePresentation")
                    .and_then(|s| index.get(s).copied()),
                to: presentation
                    .attr("targetPresentation")
                    .and_then(|s| index.get(s).copied()),
                points,
                dashed: href(presentation, "model").is_none(),
                ..EdgeView::default()
            }
        })
        .collect::<Vec<_>>();
    let mut diagram = draw(model, kind, &name, &nodes, &edges, warnings);
    let lines: Vec<cardinal_core::ElementId> = diagram
        .elements
        .iter()
        .filter(|e| e.line().is_some())
        .map(|e| e.id)
        .collect();
    for (id, forward) in lines.into_iter().zip(ends) {
        let (Some(forward), Some(element)) = (forward, diagram.get_mut(id)) else {
            continue;
        };
        if let cardinal_core::ElementKind::Line(line) = &mut element.kind {
            line.dashed = false;
            line.open_arrow = false;
            line.a.arrow = !forward;
            line.line_end.arrow = forward;
        }
    }
    Page { name, diagram }
}

/// A GSN or STAMP diagram: shapes with `bounds`, edges with `waypoint`s.
fn notation_page(dg: &XmlNode, names: &HashMap<String, Named>, warnings: &mut Vec<String>) -> Page {
    let name = dg.attr("name").unwrap_or("").to_string();
    let empty = Model::default();
    let mut nodes = Vec::new();
    let mut index = HashMap::new();
    let mut edges = Vec::new();
    let label = |n: &XmlNode| {
        n.children
            .iter()
            .filter(|c| c.name == "ownedElement")
            .filter_map(|c| c.attr("text"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let shapes: Vec<&XmlNode> = dg
        .children
        .iter()
        .filter(|c| c.name == "ownedElement")
        .collect();
    for element in &shapes {
        if element.attr("source").is_some() {
            continue;
        }
        let Some(node) = element.child("bounds") else {
            continue;
        };
        let model = href(element, "modelElement")
            .and_then(|i| names.get(&i).cloned())
            .unwrap_or_default();
        let mut text = if model.text.is_empty() {
            label(element)
        } else {
            model.text.clone()
        };
        // GSN notation; goals, strategies and the STAMP control structure are plain rectangles.
        let shape = match model.kind.as_str() {
            "Solution" | "Away_Solution" => "free_circle",
            "Context" | "Away_Context" => "free_rounded_rectangle",
            "Assumption" | "Justification" => {
                text = format!("{text}\n{}", &model.kind[..1]);
                "free_circle"
            }
            _ => "free_rectangle",
        };
        if let Some(id) = element.attr("xmi:id") {
            index.insert(id.to_string(), nodes.len());
        }
        nodes.push(NodeView {
            rect: Rect::new(
                f(node, "x"),
                f(node, "y"),
                f(node, "width"),
                f(node, "height"),
            ),
            text,
            shape: Some(shape),
            ..NodeView::default()
        });
    }
    for edge in shapes.iter().filter(|s| s.attr("source").is_some()) {
        let model = href(edge, "modelElement")
            .and_then(|i| names.get(&i).cloned())
            .unwrap_or_default();
        let points: Vec<Point> = edge
            .children
            .iter()
            .filter(|c| c.name == "waypoint")
            .map(|w| Point::new(f(w, "x"), f(w, "y")))
            .collect();
        edges.push((
            EdgeView {
                from: edge.attr("source").and_then(|s| index.get(s).copied()),
                to: edge.attr("target").and_then(|s| index.get(s).copied()),
                points,
                ..EdgeView::default()
            },
            model.kind,
            label(edge),
        ));
    }
    let mut diagram = draw(
        &empty,
        DiagramKind::Free,
        &name,
        &nodes,
        &edges.iter().map(|x| x.0.clone()).collect::<Vec<_>>(),
        warnings,
    );
    // GSN: `SupportedBy` has a filled arrowhead, `InContextOf` a hollow one; STAMP links are plain arrows.
    let lines: Vec<cardinal_core::ElementId> = diagram
        .elements
        .iter()
        .filter(|e| e.line().is_some())
        .map(|e| e.id)
        .collect();
    for (id, (_, kind, text)) in lines.into_iter().zip(edges) {
        if let Some(element) = diagram.get_mut(id) {
            element.text = text;
            if let cardinal_core::ElementKind::Line(line) = &mut element.kind {
                line.dashed = false;
                line.line_end.arrow = true;
                line.open_arrow = kind == "InContextOf";
            }
        }
    }
    Page { name, diagram }
}
