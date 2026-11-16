//! C4-PlantUML: `Person(...)`, `System(...)`, `Container(...)`, `Component(...)`, the `*_Boundary(...) { }`
//! frames and `Rel(...)` lines, read into a native C4 diagram.
//!
//! Positions are not in the text, so each boundary's content is laid out on its own and the boundary is sized
//! around it; the boundaries are then laid out with their neighbors one level up.

use cardinal_core::c4::{from_macro, shape_id};
use cardinal_core::extra::{set_container_boundary, TECH};
use cardinal_core::shapes::C4;
use cardinal_core::{Diagram, DiagramKind, ElementId, ElementKind, Line, Rect};

/// Whether the lines use the C4-PlantUML macros.
pub(crate) fn looks_like(lines: &[String]) -> bool {
    lines.iter().any(|l| {
        let name = macro_name(l);
        kind_of(name).is_some() || name.starts_with("Rel") && l.contains('(')
    })
}

fn macro_name(line: &str) -> &str {
    let text = line.trim();
    match text.find('(') {
        Some(i)
            if text[..i]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_') =>
        {
            &text[..i]
        }
        _ => "",
    }
}

/// The element kind a C4 macro draws, and for a boundary whether it frames a container. Besides the macros
/// [`MACROS`](cardinal_core::c4::MACROS) lists, it reads their variants: `_Ext` and `Db` ones, deployment nodes.
fn kind_of(name: &str) -> Option<(C4, bool)> {
    if let Some(found) = from_macro(name) {
        return Some(found);
    }
    let ext = name.contains("_Ext");
    let db = name.contains("Db");
    let kind =
        if name.ends_with("Boundary") || name.starts_with("Deployment_Node") || name == "Node" {
            return Some((C4::Boundary, name.starts_with("Container")));
        } else if name.starts_with("Person") {
            C4::Person
        } else if name.starts_with("System") {
            if db {
                C4::Database
            } else if ext {
                C4::External
            } else {
                C4::System
            }
        } else if name.starts_with("Container") {
            [C4::Container, C4::Database][db as usize]
        } else if name.starts_with("Component") {
            [C4::Component, C4::Database][db as usize]
        } else {
            return None;
        };
    Some((kind, false))
}

/// The arguments of a macro call: split at top-level commas, unquoted, without the `$name=` ones.
fn args(text: &str) -> Vec<String> {
    let Some(open) = text.find('(') else {
        return Vec::new();
    };
    let close = text.rfind(')').unwrap_or(text.len());
    let inner = &text[open + 1..close.max(open + 1)];
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut quote, mut depth) = (false, 0);
    for character in inner.chars() {
        match character {
            '"' => quote = !quote,
            '(' if !quote => {
                depth += 1;
                cur.push(character);
            }
            ')' if !quote => {
                depth -= 1;
                cur.push(character);
            }
            ',' if !quote && depth == 0 => out.push(std::mem::take(&mut cur)),
            _ => cur.push(character),
        }
    }
    out.push(cur);
    out.into_iter()
        .map(|a| a.trim().to_string())
        .filter(|a| !a.starts_with('$'))
        .map(|a| a.replace("\\n", "\n"))
        .collect()
}

struct Node {
    alias: String,
    kind: C4,
    /// Whether a boundary frames a container rather than a system.
    container: bool,
    text: String,
    tech: String,
    parent: Option<usize>,
    /// Laid out position, relative to the parent's content, then absolute.
    rect: Rect,
}

struct RelLine {
    from: usize,
    to: usize,
    text: String,
    both: bool,
}

const PAD: f32 = 30.0;
/// Space under a boundary's content for its name and type line, which are drawn at the bottom.
const FOOT: f32 = 60.0;

pub(crate) fn read(lines: &[String], name: &str) -> Option<Diagram> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut rels: Vec<(String, String, String, bool, bool)> = Vec::new();
    for line in lines {
        let line = line.trim();
        if line.starts_with('}') {
            stack.pop();
            continue;
        }
        let call = macro_name(line);
        if call.starts_with("Rel") || call.starts_with("BiRel") {
            let arguments = args(line);
            if arguments.len() >= 2 {
                let mut label = arguments.get(2).cloned().unwrap_or_default();
                if let Some(tech) = arguments.get(3).filter(|t| !t.is_empty()) {
                    label = format!("{label}\n[{tech}]");
                }
                rels.push((
                    arguments[0].clone(),
                    arguments[1].clone(),
                    label,
                    call.contains("Back"),
                    call.starts_with("BiRel"),
                ));
            }
            continue;
        }
        let Some((kind, container)) = kind_of(call) else {
            continue;
        };
        let arguments = args(line);
        let Some(alias) = arguments.first().cloned() else {
            continue;
        };
        let label = arguments.get(1).cloned().unwrap_or_else(|| alias.clone());
        // Containers and components take a technology before the description.
        let with_tech = matches!(kind, C4::Container | C4::Component | C4::Database)
            && !call.starts_with("System");
        let (tech, desc) = if with_tech {
            (
                arguments.get(2).cloned().unwrap_or_default(),
                arguments.get(3).cloned().unwrap_or_default(),
            )
        } else if kind == C4::Boundary {
            (String::new(), String::new())
        } else {
            (String::new(), arguments.get(2).cloned().unwrap_or_default())
        };
        let text = if desc.is_empty() {
            label
        } else {
            format!("{label}\n{desc}")
        };
        nodes.push(Node {
            alias,
            kind,
            container,
            text,
            tech,
            parent: stack.last().copied(),
            rect: Rect::default(),
        });
        if line.trim_end().ends_with('{') {
            stack.push(nodes.len() - 1);
        }
    }
    if nodes.is_empty() {
        return None;
    }
    let find = |a: &str| nodes.iter().position(|n| n.alias == a);
    let lines: Vec<RelLine> = rels
        .iter()
        .filter_map(|(source, target, text, back, both)| {
            let (source, target) = (find(source)?, find(target)?);
            let (from, to) = if *back {
                (target, source)
            } else {
                (source, target)
            };
            Some(RelLine {
                from,
                to,
                text: text.clone(),
                both: *both,
            })
        })
        .collect();
    for node in nodes.iter_mut() {
        let longest = node
            .text
            .lines()
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(0) as f32;
        let rows = node.text.lines().count().max(1) as f32;
        let w = (longest * 7.0 + 40.0).clamp(160.0, 300.0);
        let wraps = (longest * 7.0 + 40.0) / 300.0;
        let h = 70.0
            + rows * 18.0
            + wraps.floor() * 18.0
            + if node.kind == C4::Person { 40.0 } else { 0.0 };
        node.rect = Rect::new(0.0, 0.0, w, h);
    }
    layout(&mut nodes, &lines, None);
    place(&mut nodes, None, 40.0, 40.0);

    let mut diagram = Diagram::new(DiagramKind::C4, name);
    let mut ids: Vec<Option<ElementId>> = vec![None; nodes.len()];
    // Outer boundaries first so they sit behind what they hold.
    let depth = |i: usize| {
        let mut count = 0;
        let mut at = nodes[i].parent;
        while let Some(parent) = at {
            count += 1;
            at = nodes[parent].parent;
        }
        count
    };
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by_key(|&i| (nodes[i].kind != C4::Boundary, depth(i)));
    for i in order {
        let node = &nodes[i];
        let id = diagram.add(
            ElementKind::Shape {
                shape: shape_id(node.kind).into(),
            },
            node.rect,
            node.text.clone(),
        );
        let Some(element) = diagram.get_mut(id) else {
            continue;
        };
        if node.kind == C4::Boundary {
            element.container = true;
            set_container_boundary(&mut element.extra, node.container);
        }
        if !node.tech.is_empty() {
            element.extra.insert(TECH.into(), node.tech.clone());
        }
        ids[i] = Some(id);
    }
    for rel in &lines {
        let mut line = Line::default();
        line.a.element = ids[rel.from];
        line.line_end.element = ids[rel.to];
        line.line_end.arrow = true;
        line.a.arrow = rel.both;
        line.smart = true;
        line.dashed = true;
        diagram.add(ElementKind::Line(line), Rect::default(), rel.text.clone());
    }
    Some(diagram)
}

/// The child of `parent` that holds node `i` (or `i` itself).
fn top_under(nodes: &[Node], parent: Option<usize>, i: usize) -> Option<usize> {
    let mut at = i;
    loop {
        if nodes[at].parent == parent {
            return Some(at);
        }
        at = nodes[at].parent?;
    }
}

/// Lays out the children of `parent` (the top level for `None`), sizing each boundary around its own content.
fn layout(nodes: &mut [Node], lines: &[RelLine], parent: Option<usize>) {
    let kids: Vec<usize> = (0..nodes.len())
        .filter(|&i| nodes[i].parent == parent)
        .collect();
    for &child in &kids {
        if nodes[child].kind == C4::Boundary {
            layout(nodes, lines, Some(child));
        }
    }
    let index = |i: usize| kids.iter().position(|&k| k == i);
    let mut edges = Vec::new();
    for rel in lines {
        let (Some(source), Some(target)) = (
            top_under(nodes, parent, rel.from),
            top_under(nodes, parent, rel.to),
        ) else {
            continue;
        };
        if let (Some(source), Some(target)) = (index(source), index(target)) {
            if source != target && !edges.contains(&(source, target)) {
                edges.push((source, target));
            }
        }
    }
    let sizes: Vec<(f32, f32)> = kids
        .iter()
        .map(|&k| (nodes[k].rect.w, nodes[k].rect.h))
        .collect();
    let pos = cardinal_layout::sugiyama::layout(
        &sizes,
        &edges,
        &cardinal_layout::sugiyama::Params {
            h_gap: 60.0,
            v_gap: 90.0,
            comp_gap: 60.0,
            align_top: true,
            horizontal: false,
        },
    );
    for (&child, point) in kids.iter().zip(&pos) {
        nodes[child].rect.x = point.x;
        nodes[child].rect.y = point.y;
    }
    if let Some(boundary) = parent {
        let (mut w, mut h) = (220.0f32, 80.0f32);
        for &child in &kids {
            w = w.max(nodes[child].rect.right() + 2.0 * PAD);
            h = h.max(nodes[child].rect.bottom() + PAD + FOOT);
        }
        nodes[boundary].rect.w = w;
        nodes[boundary].rect.h = h;
    }
}

/// Turns positions relative to each boundary into absolute ones.
fn place(nodes: &mut [Node], parent: Option<usize>, x: f32, y: f32) {
    let kids: Vec<usize> = (0..nodes.len())
        .filter(|&i| nodes[i].parent == parent)
        .collect();
    for child in kids {
        nodes[child].rect.x += x;
        nodes[child].rect.y += y;
        if nodes[child].kind == C4::Boundary {
            let (bx, by) = (nodes[child].rect.x + PAD, nodes[child].rect.y + PAD);
            place(nodes, Some(child), bx, by);
        }
    }
}
