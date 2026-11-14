//! ArgoUML projects (`.zargo`).
//!
//! A `.zargo` is a ZIP archive with the project index (`.argo`), the model as XMI 1.x (`.xmi`) and one
//! PGML file per diagram. PGML is GEF's drawing format: each top-level `<group>` is a figure whose
//! `description` names its Java class and bounds (`...FigClass[x, y, w, h]...`) and whose `href` is the id of
//! its model element. Edge figures name the figures they join in their `<private>` text
//! (`sourceFigNode="Fig0"`) and hold their path as a `<path>`.

use std::collections::HashMap;

use cardinal_core::{DiagramKind, Point, Rect};
use cardinal_legacy::xml::{self, XmlNode};
use cardinal_legacy::zip;

use crate::build;
use crate::model::{draw, EdgeView, Model, NodeView};
use crate::xmi1::{self, color};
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
            .filter_map(|e| zip::extract(bytes, e).map(|b| (e.name.clone(), xml::decode_text(&b))))
            .collect::<Vec<_>>()
    };
    let xmi = get(&|n| n.ends_with(".xmi"));
    let (_, xmi_text) = xmi.first().ok_or(Error::Empty)?;
    let doc = xml::parse(xmi_text).map_err(|e| Error::Xml(e.to_string()))?;
    let model = xmi1::read_model(&doc);
    // The index lists the diagrams in the order the user sees them.
    let order: Vec<String> = get(&|n| n.ends_with(".argo"))
        .first()
        .and_then(|(_, t)| xml::parse(t).ok())
        .map(|argo| {
            let mut v = Vec::new();
            collect_members(&argo, &mut v);
            v
        })
        .unwrap_or_default();
    let mut pgml = get(&|n| n.ends_with(".pgml"));
    pgml.sort_by_key(|(n, _)| order.iter().position(|o| o == n).unwrap_or(usize::MAX));
    let mut warnings = Vec::new();
    let mut pages = Vec::new();
    for (_, text) in pgml {
        let Ok(doc) = xml::parse(&text) else {
            warnings.push("a diagram file could not be read".into());
            continue;
        };
        if let Some(root) = doc.child("pgml") {
            pages.push(page(root, &model, &mut warnings));
        }
    }
    if pages.is_empty() {
        pages = crate::model::auto_pages(&model);
    }
    if pages.is_empty() {
        return Err(Error::Empty);
    }
    Ok(Import { pages, warnings })
}

fn collect_members(n: &XmlNode, out: &mut Vec<String>) {
    if n.name == "member" && n.attr("type") == Some("pgml") {
        if let Some(name) = n.attr("name") {
            out.push(name.to_string());
        }
    }
    for c in &n.children {
        collect_members(c, out);
    }
}

/// The Java class and bounds in a figure description: `org...FigClass[48, 32, 712, 496]...`.
fn figure(desc: &str) -> (&str, Option<Rect>) {
    let head = desc.split(['[', '|']).next().unwrap_or(desc);
    let class = head.rsplit('.').next().unwrap_or(head);
    let class = class.rsplit('$').next().unwrap_or(class);
    let rect = desc.find('[').and_then(|i| {
        let inner = &desc[i + 1..desc[i..].find(']')? + i];
        let v: Vec<f32> = inner
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        (v.len() == 4).then(|| Rect::new(v[0], v[1], v[2], v[3]))
    });
    (class, rect)
}

fn kind_of(desc: &str) -> DiagramKind {
    let class = desc.split('|').next().unwrap_or(desc);
    if class.contains("UseCase") {
        DiagramKind::UseCase
    } else if class.contains("Sequence") {
        DiagramKind::Sequence
    } else if class.contains("State") {
        DiagramKind::State
    } else if class.contains("Activity") {
        DiagramKind::Activity
    } else {
        DiagramKind::Class
    }
}

/// `key="value"` from the `<private>` text of an edge figure.
fn private(n: &XmlNode, key: &str) -> Option<String> {
    let p = n.child("private")?;
    let t = &p.text;
    let i = t.find(&format!("{key}=\""))? + key.len() + 2;
    let j = t[i..].find('"')? + i;
    Some(t[i..j].to_string())
}

fn path_points(n: &XmlNode) -> Vec<Point> {
    let mut out = Vec::new();
    let path = n.children.iter().find(|c| c.name == "path");
    for p in path.map(|p| p.children.as_slice()).unwrap_or(&[]) {
        if let (Some(x), Some(y)) = (
            p.attr("x").and_then(|v| v.parse().ok()),
            p.attr("y").and_then(|v| v.parse().ok()),
        ) {
            out.push(Point::new(x, y));
        }
    }
    out
}

fn page(root: &XmlNode, m: &Model, warnings: &mut Vec<String>) -> Page {
    let name = root.attr("name").unwrap_or("").to_string();
    let kind = kind_of(root.attr("description").unwrap_or(""));
    let mut nodes = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut edges_raw = Vec::new();
    for g in &root.children {
        let desc = g.attr("description").unwrap_or("");
        let (class, rect) = figure(desc);
        let is_edge = g.name == "group"
            && (class.starts_with("FigEdge")
                || private(g, "sourceFigNode").is_some()
                || class.contains("Association") && private(g, "destFigNode").is_some()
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
            edges_raw.push(g);
            continue;
        }
        let model = g
            .attr("href")
            .filter(|h| m.get(h).is_some())
            .map(str::to_string);
        let rect = match (g.name.as_str(), rect) {
            (_, Some(r)) => r,
            ("text", _) | ("rectangle", _) => {
                let n = |k: &str| g.attr(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                Rect::new(n("x"), n("y"), n("width"), n("height"))
            }
            _ => continue,
        };
        let mut v = NodeView {
            model,
            rect,
            fill: (g.attr("fill") != Some("0"))
                .then(|| color(g.attr("fillcolor").unwrap_or(""), &["white", "#ffffff"]))
                .flatten(),
            border: color(g.attr("strokecolor").unwrap_or(""), &["black", "#000000"]),
            ..NodeView::default()
        };
        match class {
            "FigComment" | "FigNote" => {
                v.shape = Some(build::note_shape(kind));
                if v.model.is_none() {
                    v.text = g.text.trim().to_string();
                }
            }
            "FigClassifierRole" if kind == DiagramKind::Sequence => v.shape = Some("uml_lifeline"),
            "FigText" | "FigTextEditor" => {
                v.model = None;
                v.shape = Some("free_text");
                v.text = g.text.trim().to_string();
            }
            "FigRect" | "FigRRect" => {
                v.model = None;
                v.shape = Some("free_rectangle");
            }
            "FigCircle" => {
                v.model = None;
                v.shape = Some("free_circle");
            }
            _ if v.model.is_none() => continue,
            _ => {}
        }
        if g.name == "text" {
            v.model = None;
            v.shape = Some("free_text");
            v.text = g.text.trim().to_string();
        }
        if let Some(n) = g.attr("name") {
            index.insert(n.to_string(), nodes.len());
        }
        nodes.push(v);
    }
    let mut edges = Vec::new();
    for g in edges_raw {
        let (class, _) = figure(g.attr("description").unwrap_or(""));
        let from = private(g, "sourceFigNode")
            .or_else(|| private(g, "sourcePortFig"))
            .and_then(|f| index.get(&f).copied());
        let to = private(g, "destFigNode")
            .or_else(|| private(g, "destPortFig"))
            .and_then(|f| index.get(&f).copied());
        let model = g
            .attr("href")
            .filter(|h| m.get(h).is_some())
            .map(str::to_string);
        edges.push(EdgeView {
            dashed: model.is_none() || class.contains("Note") || class.contains("Comment"),
            model,
            from,
            to,
            points: path_points(g),
            color: color(g.attr("strokecolor").unwrap_or(""), &["black", "#000000"]),
            ..EdgeView::default()
        });
    }
    Page {
        name: name.clone(),
        diagram: draw(m, kind, &name, &nodes, &edges, warnings),
    }
}
