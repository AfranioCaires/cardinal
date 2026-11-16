//! ArgoUML projects (`.zargo`).
//!
//! A `.zargo` is a ZIP archive with the project index (`.argo`), the model as XMI 1.x (`.xmi`) and one
//! PGML file per diagram. PGML is GEF's drawing format: each top-level `<group>` is a figure whose
//! `description` names its Java class and bounds (`...FigClass[x, y, w, h]...`) and whose `href` is the id of
//! its model element. Edge figures name the figures they join in their `<private>` text
//! (`sourceFigNode="Fig0"`) and hold their path as a `<path>`.

use std::collections::HashMap;

use cardinal_core::{DiagramKind, Point, Rect};
use cardinal_readers::text::decode_text;
use cardinal_readers::xml::{self, XmlNode};
use cardinal_readers::zip;

use cardinal_i18n::tr;

use crate::build::{self, color};
use crate::model::{self, draw, EdgeView, Model, NodeView};
use crate::xmi1;
use crate::{Error, Import, Page};

/// Whether `bytes` is an ArgoUML project archive.
pub fn looks_like(bytes: &[u8]) -> bool {
    zip::is_zip(bytes)
        && zip::entries(bytes)
            .iter()
            .any(|e| e.name.ends_with(".argo"))
}

/// Reads an ArgoUML project: one page per diagram.
pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let entries = zip::entries(bytes);
    let get = |pred: &dyn Fn(&str) -> bool| {
        entries
            .iter()
            .filter(|e| pred(&e.name))
            .filter_map(|e| zip::extract(bytes, e).map(|b| (e.name.clone(), decode_text(&b))))
            .collect::<Vec<_>>()
    };
    let xmi = get(&|n| n.ends_with(".xmi"));
    let (_, xmi_text) = xmi.first().ok_or_else(|| Error::Missing(".xmi".into()))?;
    let doc = xml::parse(xmi_text)?;
    let model = xmi1::read_model(&doc);
    let mut warnings = Vec::new();
    // The index lists the diagrams in the order the user sees them.
    let mut order = Vec::new();
    for (name, text) in get(&|n| n.ends_with(".argo")).iter().take(1) {
        match xml::parse(text) {
            Ok(argo) => collect_members(&argo, &mut order),
            Err(error) => {
                warnings.push(tr!("uml.warn.unreadable_part", part = name, error = error))
            }
        }
    }
    let mut pgml = get(&|n| n.ends_with(".pgml"));
    pgml.sort_by_key(|(n, _)| order.iter().position(|o| o == n).unwrap_or(usize::MAX));
    let mut pages = Vec::new();
    for (name, text) in pgml {
        let doc = match xml::parse(&text) {
            Ok(doc) => doc,
            Err(error) => {
                warnings.push(tr!("uml.warn.unreadable_part", part = name, error = error));
                continue;
            }
        };
        if let Some(root) = doc.child("pgml") {
            pages.push(page(root, &model, &mut warnings));
        }
    }
    model::finish(&model, pages, warnings)
}

fn collect_members(node: &XmlNode, out: &mut Vec<String>) {
    if node.name == "member" && node.attr("type") == Some("pgml") {
        if let Some(name) = node.attr("name") {
            out.push(name.to_string());
        }
    }
    for child in &node.children {
        collect_members(child, out);
    }
}

/// The Java class and bounds in a figure description: `org...FigClass[48, 32, 712, 496]...`.
fn figure(desc: &str) -> (&str, Option<Rect>) {
    let head = desc.split(['[', '|']).next().unwrap_or(desc);
    let class = head.rsplit('.').next().unwrap_or(head);
    let class = class.rsplit('$').next().unwrap_or(class);
    let rect = desc.find('[').and_then(|i| {
        let inner = &desc[i + 1..desc[i..].find(']')? + i];
        let values: Vec<f32> = inner
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        (values.len() == 4).then(|| Rect::new(values[0], values[1], values[2], values[3]))
    });
    (class, rect)
}

/// `key="value"` from the `<private>` text of an edge figure.
fn private(group: &XmlNode, key: &str) -> Option<String> {
    let node = group.child("private")?;
    let text = &node.text;
    let i = text.find(&format!("{key}=\""))? + key.len() + 2;
    let j = text[i..].find('"')? + i;
    Some(text[i..j].to_string())
}

fn path_points(node: &XmlNode) -> Vec<Point> {
    let mut out = Vec::new();
    let path = node.children.iter().find(|c| c.name == "path");
    for point in path.map(|p| p.children.as_slice()).unwrap_or(&[]) {
        if let (Some(x), Some(y)) = (
            point.attr("x").and_then(|v| v.parse().ok()),
            point.attr("y").and_then(|v| v.parse().ok()),
        ) {
            out.push(Point::new(x, y));
        }
    }
    out
}

fn page(root: &XmlNode, model: &Model, warnings: &mut Vec<String>) -> Page {
    let name = root.attr("name").unwrap_or("").to_string();
    // The description starts with the Java class of the diagram, such as `...UMLUseCaseDiagram`.
    let class = root
        .attr("description")
        .unwrap_or("")
        .split('|')
        .next()
        .unwrap_or("");
    let kind = build::kind_from_name(class).unwrap_or(DiagramKind::Class);
    let mut nodes = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut edges_raw = Vec::new();
    for group in &root.children {
        let desc = group.attr("description").unwrap_or("");
        let (class, rect) = figure(desc);
        let is_edge = group.name == "group"
            && (class.starts_with("FigEdge")
                || private(group, "sourceFigNode").is_some()
                || class.contains("Association") && private(group, "destFigNode").is_some()
                || matches!(
                    class,
                    "FigGeneralization"
                        | "FigDependency"
                        | "FigAbstraction"
                        | "FigUsage"
                        | "FigInclude"
                        | "FigExtend"
                        | "FigTransition"
                        | "FigMessage"
                        | "FigLink"
                        | "FigPermission"
                ));
        if is_edge {
            edges_raw.push(group);
            continue;
        }
        let element = group
            .attr("href")
            .filter(|h| model.get(h).is_some())
            .map(str::to_string);
        let rect = match (group.name.as_str(), rect) {
            (_, Some(bounds)) => bounds,
            ("text", _) | ("rectangle", _) => {
                let number = |k: &str| {
                    group
                        .attr(k)
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0)
                };
                Rect::new(number("x"), number("y"), number("width"), number("height"))
            }
            _ => continue,
        };
        let mut node_view = NodeView {
            model: element,
            rect,
            fill: (group.attr("fill") != Some("0"))
                .then(|| color(group.attr("fillcolor").unwrap_or(""), &["white", "#ffffff"]))
                .flatten(),
            border: color(
                group.attr("strokecolor").unwrap_or(""),
                &["black", "#000000"],
            ),
            ..NodeView::default()
        };
        match class {
            "FigComment" | "FigNote" => {
                node_view.shape = Some(build::note_shape(kind));
                if node_view.model.is_none() {
                    node_view.text = group.text.trim().to_string();
                }
            }
            "FigClassifierRole" if kind == DiagramKind::Sequence => {
                node_view.shape = Some("uml_lifeline")
            }
            "FigText" | "FigTextEditor" => {
                node_view.model = None;
                node_view.shape = Some("free_text");
                node_view.text = group.text.trim().to_string();
            }
            "FigRect" | "FigRRect" => {
                node_view.model = None;
                node_view.shape = Some("free_rectangle");
            }
            "FigCircle" => {
                node_view.model = None;
                node_view.shape = Some("free_circle");
            }
            _ if node_view.model.is_none() => continue,
            _ => {}
        }
        if group.name == "text" {
            node_view.model = None;
            node_view.shape = Some("free_text");
            node_view.text = group.text.trim().to_string();
        }
        if let Some(text) = group.attr("name") {
            index.insert(text.to_string(), nodes.len());
        }
        nodes.push(node_view);
    }
    let mut edges = Vec::new();
    for group in edges_raw {
        let (class, _) = figure(group.attr("description").unwrap_or(""));
        let from = private(group, "sourceFigNode")
            .or_else(|| private(group, "sourcePortFig"))
            .and_then(|f| index.get(&f).copied());
        let to = private(group, "destFigNode")
            .or_else(|| private(group, "destPortFig"))
            .and_then(|f| index.get(&f).copied());
        let element = group
            .attr("href")
            .filter(|h| model.get(h).is_some())
            .map(str::to_string);
        edges.push(EdgeView {
            dashed: element.is_none() || class.contains("Note") || class.contains("Comment"),
            model: element,
            from,
            to,
            points: path_points(group),
            color: color(
                group.attr("strokecolor").unwrap_or(""),
                &["black", "#000000"],
            ),
            ..EdgeView::default()
        });
    }
    Page {
        name: name.clone(),
        diagram: draw(model, kind, &name, &nodes, &edges, warnings),
    }
}
