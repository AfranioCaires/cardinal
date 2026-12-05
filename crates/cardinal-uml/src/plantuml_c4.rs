//! C4-PlantUML: `Person(...)`, `System(...)`, `Container(...)`, `Component(...)`, the `*_Boundary(...) { }`
//! frames and `Rel(...)` lines, read into a native C4 diagram.
//!
//! Positions are not in the text, so each boundary's content is laid out on its own and the boundary is sized
//! around it; the boundaries are then laid out with their neighbors one level up.

use cardinal_core::c4::{from_macro, macro_name as macro_name_of, macro_slots, shape_id};
use cardinal_core::extra::{mermaid as keys, set_container_boundary, TECH};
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
/// [`MACROS`](cardinal_core::c4::MACROS) lists, it reads their variants: `_Ext`, `Db` and `Queue` ones, the
/// enterprise boundary and deployment nodes.
fn kind_of(name: &str) -> Option<(C4, bool)> {
    if let Some(found) = from_macro(name) {
        return Some(found);
    }
    let ext = name.contains("_Ext");
    let db = name.contains("Db");
    let kind = if name.ends_with("Boundary")
        || name.starts_with("Deployment_Node")
        || name.starts_with("Node")
    {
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

/// The arguments of a macro call as written, split at top-level commas and trimmed.
fn raw_args(text: &str) -> Vec<String> {
    let Some(open) = text.find('(') else {
        return Vec::new();
    };
    let close = text.rfind(')').unwrap_or(text.len()).max(open + 1);
    let inner = text.get(open + 1..close).unwrap_or("");
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut quote, mut depth) = (false, 0);
    for character in inner.chars() {
        match character {
            '"' => quote = !quote,
            '(' if !quote => depth += 1,
            ')' if !quote => depth -= 1,
            ',' if !quote && depth == 0 => {
                out.push(std::mem::take(&mut cur).trim().to_string());
                continue;
            }
            _ => {}
        }
        cur.push(character);
    }
    out.push(cur.trim().to_string());
    out
}

/// A positional argument's value: quotes taken off, `\n` made a line break.
fn value(raw: &str) -> String {
    raw.replace('"', "").replace("\\n", "\n").trim().to_string()
}

/// The positional arguments of a call, unquoted, and the rest (from the first named `$` one or past `held`
/// positional ones) as written, joined by commas.
fn split_args(raw: &[String], held: usize) -> (Vec<String>, String) {
    let named = raw
        .iter()
        .position(|a| a.starts_with('$'))
        .unwrap_or(raw.len());
    let cut = named.min(held);
    let positional = raw
        .get(..cut)
        .unwrap_or(&[])
        .iter()
        .map(|a| value(a))
        .collect();
    let rest = raw.get(cut..).unwrap_or(&[]).join(", ");
    (positional, rest)
}

struct Node {
    alias: String,
    kind: C4,
    /// Whether a boundary frames a container rather than a system.
    container: bool,
    /// The macro as written.
    call: String,
    text: String,
    tech: String,
    /// The arguments past those the model holds, as written.
    rest: String,
    /// The arguments of its `UpdateElementStyle`, after the alias.
    update: String,
    parent: Option<usize>,
    /// Laid out position, relative to the parent's content, then absolute.
    rect: Rect,
}

struct RelLine {
    from: usize,
    to: usize,
    text: String,
    both: bool,
    call: String,
    /// The source and target as written, before `_Back` turns them around.
    written: (String, String),
    index: String,
    rest: String,
    update: String,
}

/// A `Rel` call as written: source, target, label with the technology as a last `[...]` line, the macro, the
/// index of a `RelIndex` and the arguments past the technology.
struct RelCall {
    source: String,
    target: String,
    text: String,
    call: String,
    index: String,
    rest: String,
}

/// Reads a `Rel`, `BiRel`, `Rel_U`... or `RelIndex` call.
fn rel_call(call: &str, line: &str) -> Option<RelCall> {
    let mut raw = raw_args(line);
    let index = match call == "RelIndex" && !raw.is_empty() {
        true => value(&raw.remove(0)),
        false => String::new(),
    };
    let (held, rest) = split_args(&raw, 4);
    let (source, target) = (held.first()?.clone(), held.get(1)?.clone());
    let mut text = held.get(2).cloned().unwrap_or_default();
    if let Some(tech) = held.get(3).filter(|t| !t.is_empty()) {
        text = format!("{text}\n[{tech}]");
    }
    Some(RelCall {
        source,
        target,
        text,
        call: call.to_string(),
        index,
        rest,
    })
}

const PAD: f32 = 30.0;
/// Space under a boundary's content for its name and type line, which are drawn at the bottom.
const FOOT: f32 = 60.0;

pub(crate) fn read(lines: &[String], name: &str) -> Option<Diagram> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut rels: Vec<RelCall> = Vec::new();
    let mut element_styles: Vec<(String, String)> = Vec::new();
    let mut rel_styles: Vec<(String, String, String)> = Vec::new();
    let mut layout_config = String::new();
    for line in lines {
        let line = line.trim();
        if line.starts_with('}') {
            stack.pop();
            continue;
        }
        let call = macro_name(line);
        match call {
            "UpdateElementStyle" => {
                let mut raw = raw_args(line);
                if !raw.is_empty() {
                    let alias = value(&raw.remove(0));
                    element_styles.push((alias, raw.join(", ")));
                }
                continue;
            }
            "UpdateRelStyle" => {
                let raw = raw_args(line);
                if let (Some(source), Some(target)) = (raw.first(), raw.get(1)) {
                    let rest = raw.get(2..).unwrap_or(&[]).join(", ");
                    rel_styles.push((value(source), value(target), rest));
                }
                continue;
            }
            "UpdateLayoutConfig" => {
                layout_config = raw_args(line).join(", ");
                continue;
            }
            _ => {}
        }
        if call.starts_with("Rel") || call.starts_with("BiRel") {
            rels.extend(rel_call(call, line));
            continue;
        }
        let Some((kind, container)) = kind_of(call) else {
            continue;
        };
        let (tech_at, desc_at) = macro_slots(call);
        let held = 2 + tech_at.is_some() as usize + desc_at.is_some() as usize;
        let (arguments, rest) = split_args(&raw_args(line), held);
        let Some(alias) = arguments.first().cloned() else {
            continue;
        };
        let label = arguments
            .get(1)
            .cloned()
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| alias.clone());
        let slot = |at: Option<usize>| {
            at.and_then(|i| arguments.get(i))
                .cloned()
                .unwrap_or_default()
        };
        let (tech, desc) = (slot(tech_at), slot(desc_at));
        let text = if desc.is_empty() {
            label
        } else {
            format!("{label}\n{desc}")
        };
        nodes.push(Node {
            alias,
            kind,
            container,
            call: call.to_string(),
            text,
            tech,
            rest,
            update: String::new(),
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
    for (alias, update) in element_styles {
        if let Some(node) = nodes.iter_mut().find(|n| n.alias == alias) {
            node.update = update;
        }
    }
    let find = |a: &str| nodes.iter().position(|n| n.alias == a);
    let mut lines: Vec<RelLine> = rels
        .into_iter()
        .filter_map(|rel| {
            let (source, target) = (find(&rel.source)?, find(&rel.target)?);
            let (from, to) = if rel.call.contains("Back") {
                (target, source)
            } else {
                (source, target)
            };
            Some(RelLine {
                from,
                to,
                text: rel.text,
                both: rel.call.starts_with("BiRel"),
                call: rel.call,
                written: (rel.source, rel.target),
                index: rel.index,
                rest: rel.rest,
                update: String::new(),
            })
        })
        .collect();
    for (source, target, update) in rel_styles {
        if let Some(rel) = lines
            .iter_mut()
            .find(|r| r.written.0 == source && r.written.1 == target)
        {
            rel.update = update;
        }
    }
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
    keep(&mut diagram.extra, keys::LAYOUT_CONFIG, &layout_config);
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
        let owner = node.parent.and_then(|p| ids[p]);
        let Some(element) = diagram.get_mut(id) else {
            continue;
        };
        element.owner = owner;
        if node.kind == C4::Boundary {
            element.container = true;
            set_container_boundary(&mut element.extra, node.container);
        }
        keep(&mut element.extra, TECH, &node.tech);
        keep(&mut element.extra, keys::ID, &node.alias);
        if macro_name_of(node.kind, node.container) != node.call {
            keep(&mut element.extra, keys::MACRO, &node.call);
        }
        keep(&mut element.extra, keys::ARGS, &node.rest);
        keep(&mut element.extra, keys::UPDATE, &node.update);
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
        let id = diagram.add(ElementKind::Line(line), Rect::default(), rel.text.clone());
        if let Some(element) = diagram.get_mut(id) {
            if !["Rel", "BiRel"].contains(&rel.call.as_str()) {
                keep(&mut element.extra, keys::MACRO, &rel.call);
            }
            keep(&mut element.extra, keys::INDEX, &rel.index);
            keep(&mut element.extra, keys::ARGS, &rel.rest);
            keep(&mut element.extra, keys::UPDATE, &rel.update);
        }
    }
    Some(diagram)
}

/// Stores `text` under `key` unless it is empty.
fn keep(extra: &mut std::collections::BTreeMap<String, String>, key: &str, text: &str) {
    if !text.is_empty() {
        extra.insert(key.into(), text.into());
    }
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
