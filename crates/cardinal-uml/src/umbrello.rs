//! The diagrams Umbrello keeps in the `XMI.extension` of its XMI 1.x models: `<diagram type="1">` with
//! `<widgets>` (each at `x`, `y`, `width`, `height`, pointing at its model element by `xmi.id`), `<associations>`
//! joining two widgets by `widgetaid`/`widgetbid` and, on sequence diagrams, `<messages>`. Diagram types are
//! numbers: 2 use case, 3 sequence, 5 state, 6 activity, others class-like.

use std::collections::HashMap;

use cardinal_core::{DiagramKind, Point, Rect};
use cardinal_readers::xml::XmlNode;

use crate::model::{draw, EdgeView, Model, NodeView};
use crate::{build, xmi1, Page};

/// The diagrams Umbrello keeps in the `XMI.extension` of its models.
pub fn pages(doc: &XmlNode, model: &Model, warnings: &mut Vec<String>) -> Vec<Page> {
    let mut diagrams = Vec::new();
    xmi1::descendants(doc, "diagram", &mut diagrams);
    diagrams
        .into_iter()
        .filter(|d| d.child("widgets").is_some())
        .map(|dg| page(dg, model, warnings))
        .collect()
}

fn page(dg: &XmlNode, model: &Model, warnings: &mut Vec<String>) -> Page {
    let name = dg.attr("name").unwrap_or("").to_string();
    let kind = match dg.attr("type").unwrap_or("1") {
        "2" => DiagramKind::UseCase,
        "3" => DiagramKind::Sequence,
        "5" => DiagramKind::State,
        "6" => DiagramKind::Activity,
        _ => DiagramKind::Class,
    };
    let num = |n: &XmlNode, k: &str| n.attr(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    let mut nodes = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let defaults = ["#ffffff", "#000000", "#ffff00", "#ff0000"];
    if let Some(ws) = dg.child("widgets") {
        for widget in &ws.children {
            let rect = Rect::new(
                num(widget, "x"),
                num(widget, "y"),
                num(widget, "width"),
                num(widget, "height"),
            );
            let id = widget.attr("xmi.id").map(str::to_string);
            let mut node_view = NodeView {
                model: id.filter(|i| model.get(i).is_some()),
                rect,
                fill: (widget.attr("usefillcolor") == Some("1"))
                    .then(|| build::color(widget.attr("fillcolor").unwrap_or(""), &defaults))
                    .flatten(),
                border: build::color(widget.attr("linecolor").unwrap_or(""), &defaults),
                ..NodeView::default()
            };
            match widget.name.as_str() {
                "notewidget" => {
                    node_view.model = None;
                    node_view.shape = Some(build::note_shape(kind));
                    node_view.text = widget.attr("text").unwrap_or("").to_string();
                }
                "floatingtext" => {
                    // Labels of lines and messages are drawn with the lines.
                    if widget.attr("role").is_some_and(|r| r != "700") {
                        continue;
                    }
                    node_view.model = None;
                    node_view.shape = Some("free_text");
                    node_view.text = widget.attr("text").unwrap_or("").to_string();
                }
                "boxwidget" => {
                    node_view.model = None;
                    node_view.shape = Some("free_container");
                    // Umbrello's box is a frame drawn behind other widgets.
                    node_view.fill = None;
                }
                "objectwidget" if kind == DiagramKind::Sequence => {
                    node_view.shape = Some("uml_lifeline");
                    node_view.text = widget.attr("instancename").unwrap_or("").to_string();
                }
                "statewidget" => {
                    node_view.shape = Some(match widget.attr("statetype").unwrap_or("0") {
                        "1" => "uml_initial_state",
                        "2" => "uml_final_state",
                        "3" | "4" => "uml_fork_join",
                        "5" => "uml_initial_state",
                        "8" => "uml_choice",
                        _ => "uml_state",
                    });
                    if node_view.model.is_none() {
                        node_view.text = widget.attr("statename").unwrap_or("").to_string();
                    }
                }
                "activitywidget" => {
                    node_view.shape = Some(match widget.attr("activitytype").unwrap_or("1") {
                        "0" => "activity_initial",
                        "2" | "3" => "activity_final",
                        "4" => "activity_decision",
                        _ => "activity_action",
                    });
                    if node_view.model.is_none() {
                        node_view.text = widget.attr("activityname").unwrap_or("").to_string();
                    }
                }
                "forkjoin" => {
                    node_view.shape = Some(if kind == DiagramKind::Activity {
                        "activity_fork_join"
                    } else {
                        "uml_fork_join"
                    })
                }
                "combinedFragmentwidget" => {
                    node_view.shape = Some("uml_fragment");
                    node_view.text = widget
                        .attr("combinedFragmentname")
                        .or_else(|| widget.attr("CombinedFragmentname"))
                        .unwrap_or("")
                        .to_string();
                }
                _ => {}
            }
            if node_view.model.is_none() && node_view.shape.is_none() {
                node_view.shape = Some("free_rectangle");
                node_view.text = widget
                    .attr("text")
                    .or_else(|| widget.attr("name"))
                    .unwrap_or("")
                    .to_string();
            }
            for key in ["xmi.id", "localid"] {
                if let Some(id) = widget.attr(key) {
                    index.entry(id.to_string()).or_insert(nodes.len());
                }
            }
            nodes.push(node_view);
        }
    }
    let mut edges = Vec::new();
    let ends = |w: &XmlNode| {
        (
            w.attr("widgetaid").and_then(|i| index.get(i)).copied(),
            w.attr("widgetbid").and_then(|i| index.get(i)).copied(),
        )
    };
    if let Some(assocs) = dg.child("associations") {
        for widget in &assocs.children {
            let (from, to) = ends(widget);
            let mut points = Vec::new();
            if let Some(lp) = widget.child("linepath") {
                for point in &lp.children {
                    let x = point
                        .attr("startx")
                        .or_else(|| point.attr("endx"))
                        .or_else(|| point.attr("x"));
                    let y = point
                        .attr("starty")
                        .or_else(|| point.attr("endy"))
                        .or_else(|| point.attr("y"));
                    if let (Some(x), Some(y)) = (
                        x.and_then(|v| v.parse().ok()),
                        y.and_then(|v| v.parse().ok()),
                    ) {
                        points.push(Point::new(x, y));
                    }
                }
            }
            let element = widget
                .attr("xmi.id")
                .filter(|i| model.get(i).is_some())
                .map(str::to_string);
            let note = [from, to]
                .iter()
                .flatten()
                .any(|&i| nodes[i].shape.is_some_and(|s| s.ends_with("_note")));
            edges.push(EdgeView {
                model: element,
                from,
                to,
                points,
                color: build::color(widget.attr("linecolor").unwrap_or(""), &defaults),
                dashed: note,
                ..EdgeView::default()
            });
        }
    }
    if let Some(msgs) = dg.child("messages") {
        for widget in &msgs.children {
            let (from, to) = ends(widget);
            let y = num(widget, "y");
            let x = |i: Option<usize>| i.map(|i| nodes[i].rect.center().x).unwrap_or(0.0);
            // The operation called, by id, or the message text itself.
            let op = widget.attr("operation").unwrap_or("");
            let text = model
                .order
                .iter()
                .filter_map(|id| model.get(id))
                .flat_map(|e| e.operations.iter())
                .find(|o| o.id == op)
                .map(|o| format!("{}()", o.name))
                .unwrap_or_else(|| op.to_string());
            let sort = match widget.attr("sequencemessagetype").unwrap_or("1000") {
                "1001" => "asynchCall",
                "1002" => "createMessage",
                _ => "synchCall",
            };
            edges.push(EdgeView {
                from,
                to,
                points: vec![Point::new(x(from), y), Point::new(x(to), y)],
                sort: Some(sort),
                text,
                ..EdgeView::default()
            });
        }
    }
    Page {
        name: name.clone(),
        diagram: draw(model, kind, &name, &nodes, &edges, warnings),
    }
}
