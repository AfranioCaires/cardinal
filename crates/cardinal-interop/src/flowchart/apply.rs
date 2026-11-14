use std::collections::{HashMap, HashSet};

use cardinal_core::{edit, Diagram, ElementId, ElementKind, Line, LineEnd, Marker, Point};

use super::read::{self, Flow, Node};
use super::{
    container_shape, default_shape, edges, form_of, holder_of, holders, is_holder, mermaid_ids,
    place, Edge,
};
use crate::dsl::ParseError;
use crate::util::plain_quote;

/// Merges Mermaid flowchart text into a copy of `existing`, keeping what the text cannot say.
///
/// Nodes are matched to elements by [`super::mermaid_ids`]. A matched element keeps its bounds,
/// style and links and takes the node's label, and its shape when the bracket form changed. New
/// nodes become shapes of the diagram's kind, laid out below the current drawing; new subgraphs
/// become containers sized around their members. Shapes and text whose node is gone are deleted
/// with their lines. Edges are matched to lines by their two ends, in order: matched lines take
/// the edge's label, dash and arrowheads, missing ones are drawn and lines between nodes that no
/// longer have an edge are deleted. Subgraphs set which container holds each element. Elements
/// the writer does not emit, such as lines to other lines or groups, are left alone.
///
/// # Errors
///
/// Returns every syntax error in the text, with line and column.
pub(crate) fn apply_flowchart(text: &str, existing: &Diagram) -> Result<Diagram, Vec<ParseError>> {
    let flow = read::read(text)?;
    let mut d = existing.clone();
    if let Some(t) = flow.title.as_ref().filter(|t| **t != plain_quote(&d.name)) {
        d.name = t.clone();
    }
    let old: HashMap<ElementId, String> = mermaid_ids(existing).into_iter().collect();
    let by_name: HashMap<&str, ElementId> = old.iter().map(|(e, s)| (s.as_str(), *e)).collect();
    let origin = place::origin(existing);
    let mut el: HashMap<String, ElementId> = HashMap::new();
    let mut fresh = HashSet::new();
    for n in &flow.nodes {
        let id = match by_name.get(n.id.as_str()) {
            Some(id) => {
                update(&mut d, *id, n);
                *id
            }
            None => {
                let id = create(&mut d, n);
                fresh.insert(id);
                id
            }
        };
        el.insert(n.id.clone(), id);
    }
    membership(&mut d, &flow, &el, &fresh);
    let pairs = connect(&mut d, existing, &old, &flow, &el);
    let named: HashSet<&str> = flow.nodes.iter().map(|n| n.id.as_str()).collect();
    let gone: Vec<ElementId> = old
        .iter()
        .filter(|(_, s)| !named.contains(s.as_str()))
        .map(|(e, _)| *e)
        .collect();
    edit::delete(&mut d, &gone);
    place::arrange(&mut d, &fresh, &pairs, flow.vertical, origin);
    Ok(d)
}

/// Gives a matched element the node's label and, when its bracket form changed, a shape of that form.
fn update(d: &mut Diagram, id: ElementId, n: &Node) {
    let kind = d.kind;
    let Some(x) = d.get_mut(id) else { return };
    if x.text != n.label {
        x.set_text(n.label.clone());
    }
    if is_holder(x) {
        return;
    }
    if n.subgraph {
        x.container = true;
        return;
    }
    if form_of(x) != n.form {
        x.kind = ElementKind::Shape {
            shape: default_shape(kind, n.form).id.to_string(),
        };
    }
}

/// Adds the element for a node with no match; [`place::arrange`] positions it later.
fn create(d: &mut Diagram, n: &Node) -> ElementId {
    let def = if n.subgraph {
        container_shape(d.kind)
    } else {
        default_shape(d.kind, n.form)
    };
    let id = edit::create_shape(d, def, Point::default());
    if let Some(x) = d.get_mut(id) {
        x.text = n.label.clone();
        x.container = n.subgraph;
    }
    id
}

/// Puts every node in the container of its subgraph, or in none at the top level.
///
/// An element already held through a group keeps the group: the link into the container is what moves.
fn membership(
    d: &mut Diagram,
    flow: &Flow,
    el: &HashMap<String, ElementId>,
    fresh: &HashSet<ElementId>,
) {
    let holders = holders(d);
    for n in &flow.nodes {
        let id = el[&n.id];
        let want = n
            .parent
            .as_ref()
            .and_then(|p| el.get(p))
            .copied()
            .filter(|w| holders.contains(w));
        if !fresh.contains(&id) && holder_of(d, id, &holders) == want {
            continue;
        }
        let link = link_of(d, id, &holders);
        if want.is_some_and(|w| d.owner_path(w).contains(&link)) {
            continue;
        }
        if let Some(x) = d.get_mut(link) {
            x.owner = want;
        }
    }
}

/// The element on the owner chain of `id` whose owner is a written container, or the top of the chain.
fn link_of(d: &Diagram, id: ElementId, holders: &HashSet<ElementId>) -> ElementId {
    let path = d.owner_path(id);
    match path.iter().skip(1).position(|p| holders.contains(p)) {
        Some(i) => path[i],
        None => *path.last().unwrap_or(&id),
    }
}

/// Matches the text's edges to the existing lines, updating, drawing and deleting lines as needed.
///
/// Returns the element pairs of every edge, for laying out new nodes.
fn connect(
    d: &mut Diagram,
    existing: &Diagram,
    old: &HashMap<ElementId, String>,
    flow: &Flow,
    el: &HashMap<String, ElementId>,
) -> Vec<(ElementId, ElementId)> {
    let mut pool: Vec<Option<Edge>> = edges(existing, old).into_iter().map(Some).collect();
    let mut pairs = Vec::new();
    for e in &flow.edges {
        let (Some(&a), Some(&b)) = (el.get(&e.from), el.get(&e.to)) else {
            continue;
        };
        pairs.push((a, b));
        let slot = pool
            .iter_mut()
            .find(|w| w.as_ref().is_some_and(|w| w.from == a && w.to == b));
        match slot.and_then(Option::take) {
            Some(w) => restyle(d, &w, e),
            None => draw(d, a, b, e),
        }
    }
    let stale: Vec<ElementId> = pool.into_iter().flatten().map(|w| w.line).collect();
    edit::delete(d, &stale);
    pairs
}

/// Brings a matched line in line with its edge, touching only what differs.
fn restyle(d: &mut Diagram, w: &Edge, e: &read::Edge) {
    let Some(x) = d.get_mut(w.line) else { return };
    if x.text != e.label {
        x.set_text(e.label.clone());
    }
    let Some(Line { a, b, dashed, .. }) = x.line_mut() else {
        return;
    };
    *dashed = e.dashed;
    let (from, to) = if w.reversed { (b, a) } else { (a, b) };
    set_head(from, w.tail, e.tail);
    set_head(to, w.head, e.head);
}

/// Adds or removes the head at `end` when the written state `was` differs from `now`.
fn set_head(end: &mut LineEnd, was: bool, now: bool) {
    if was == now {
        return;
    }
    end.arrow = now;
    if !now {
        end.marker = Marker::None;
    }
}

/// Draws a new line for an edge with no matching line.
///
/// Uses [`edit::add_line`] rather than `connect_shapes`, which would put a bar between two WBS packages.
fn draw(d: &mut Diagram, a: ElementId, b: ElementId, e: &read::Edge) {
    let id = edit::add_line(d, a, b, true);
    let Some(x) = d.get_mut(id) else { return };
    x.text = e.label.clone();
    if let Some(l) = x.line_mut() {
        l.dashed = e.dashed;
        l.a.arrow = e.tail;
        l.b.arrow = e.head;
        l.open_arrow = !(e.head || e.tail);
    }
}
