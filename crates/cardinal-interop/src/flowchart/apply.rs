use std::collections::{HashMap, HashSet};

use cardinal_core::extra::{set_or_remove, FlowDirection};
use cardinal_core::shapes::Glyph;
use cardinal_core::{
    edit, Diagram, Element, ElementId, ElementKind, Font, Line, LineEnd, Marker, Point, Rect,
};

use super::read::{self, Click, Flow, Node};
use super::style::{self, keys, Look, Props};
use super::{
    container_shape, default_shape, edges, form_of, holder_of, holders, is_holder, mermaid_ids,
    place, Edge,
};
use crate::dsl::ParseError;
use crate::util::plain_quote;

/// Merges Mermaid flowchart text into a copy of `existing`, keeping what the text cannot say.
///
/// Nodes are matched to elements by [`super::mermaid_ids`]. A matched element keeps its bounds and
/// takes the node's label, and its shape when the bracket form changed. What the writer can say about
/// a node or a line (colors, outline width and dash, link, Mermaid classes and the properties the model
/// cannot hold) follows the text; other style, such as fonts and gradients, is kept. New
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
    let mut diagram = existing.clone();
    if let Some(text) = flow
        .title
        .as_ref()
        .filter(|t| **t != plain_quote(&diagram.name))
    {
        diagram.name = text.clone();
    }
    settings(&mut diagram, &flow);
    let old: HashMap<ElementId, String> = mermaid_ids(existing).into_iter().collect();
    let by_name: HashMap<&str, ElementId> = old.iter().map(|(e, s)| (s.as_str(), *e)).collect();
    let origin = place::origin(existing);
    let mut el: HashMap<String, ElementId> = HashMap::new();
    let mut fresh = HashSet::new();
    for node in &flow.nodes {
        let id = if let Some(&id) = by_name.get(node.id.as_str()) {
            update(&mut diagram, id, node);
            id
        } else {
            let id = create(&mut diagram, node);
            fresh.insert(id);
            id
        };
        if let Some(element) = diagram.get_mut(id) {
            dress(element, node, &flow.class_defs);
        }
        el.insert(node.id.clone(), id);
    }
    membership(&mut diagram, &flow, &el, &fresh);
    let pairs = connect(&mut diagram, existing, &old, &flow, &el);
    let named: HashSet<&str> = flow.nodes.iter().map(|n| n.id.as_str()).collect();
    let gone: Vec<ElementId> = old
        .iter()
        .filter(|(_, s)| !named.contains(s.as_str()))
        .map(|(e, _)| *e)
        .collect();
    edit::delete(&mut diagram, &gone);
    place::arrange(
        &mut diagram,
        &fresh,
        &pairs,
        place::mermaid_direction(&flow.direction).unwrap_or(FlowDirection::Right),
        origin,
    );
    Ok(diagram)
}

/// Keeps what the text says about the whole flowchart and the model cannot: an RL or BT direction, the class
/// definitions and the default link style.
fn settings(diagram: &mut Diagram, flow: &Flow) {
    let direction = match flow.direction.as_str() {
        reversed @ ("RL" | "BT") => reversed.to_string(),
        _ => String::new(),
    };
    set_or_remove(&mut diagram.extra, keys::DIRECTION, direction);
    let defs: Vec<String> = flow
        .class_defs
        .iter()
        .map(|(name, props)| format!("{name} {}", style::text(props)))
        .collect();
    set_or_remove(&mut diagram.extra, keys::CLASS_DEFS, defs.join("\n"));
    set_or_remove(
        &mut diagram.extra,
        keys::LINK_DEFAULT,
        style::text(&flow.link_default),
    );
}

/// The properties `classes` get from `defs`, those of the `default` class first.
pub(super) fn class_props(defs: &[(String, Props)], classes: &[String]) -> Props {
    let mut props = Props::new();
    let names = classes
        .iter()
        .map(String::as_str)
        .filter(|c| *c != "default");
    for name in std::iter::once("default").chain(names) {
        for (_, def) in defs.iter().filter(|(n, _)| n == name) {
            props.extend(def.iter().cloned());
        }
    }
    props
}

/// Gives a node's element the look of its classes and `style` statements, its classes and its `click`.
fn dress(element: &mut Element, node: &Node, defs: &[(String, Props)]) {
    let mut props = class_props(defs, &node.classes);
    props.extend(node.style.iter().cloned());
    Look::of(&props, false).store_node(element);
    set_or_remove(&mut element.extra, keys::CLASS, node.classes.join(" "));
    let (link, tooltip, target, callback) = match &node.click {
        Some(Click::Link {
            url,
            tooltip,
            target,
        }) => (url.clone(), tooltip.clone(), target.clone(), String::new()),
        Some(Click::Callback(raw)) => (String::new(), String::new(), String::new(), raw.clone()),
        None => Default::default(),
    };
    element.link = link;
    set_or_remove(&mut element.extra, keys::TOOLTIP, tooltip);
    set_or_remove(&mut element.extra, keys::TARGET, target);
    set_or_remove(&mut element.extra, keys::CALLBACK, callback);
}

/// Gives a line the look of its link: `linkStyle` properties, thickness and circle or cross ends.
///
/// `reversed` is whether the line's end `b` is the link's start node.
fn dress_line(element: &mut Element, edge: &read::Edge, reversed: bool) {
    Look::of(&edge.style, true).store_link(element, edge.thick);
    let mark = |head: bool, c: char| match c {
        'o' | 'x' if head => c.to_string(),
        _ => String::new(),
    };
    let (start, end) = (
        mark(edge.tail, edge.tail_mark),
        mark(edge.head, edge.head_mark),
    );
    let (a, b) = if reversed { (end, start) } else { (start, end) };
    set_or_remove(&mut element.extra, keys::END_A, a);
    set_or_remove(&mut element.extra, keys::END_B, b);
}

/// Gives a matched element the node's label and, when its bracket form changed, a shape of that form.
fn update(diagram: &mut Diagram, id: ElementId, node: &Node) {
    let kind = diagram.kind;
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    if element.text != node.label {
        element.set_text(node.label.clone());
    }
    if is_holder(element) {
        return;
    }
    if node.subgraph {
        element.container = true;
        return;
    }
    if form_of(element) != node.form {
        element.kind = ElementKind::Shape {
            shape: default_shape(kind, node.form).id.to_string(),
        };
    }
}

/// Adds the element for a node with no match; [`place::arrange`] positions it later.
fn create(diagram: &mut Diagram, node: &Node) -> ElementId {
    let def = if node.subgraph {
        container_shape(diagram.kind)
    } else {
        default_shape(diagram.kind, node.form)
    };
    let id = edit::create_shape(diagram, def, Point::default());
    if let Some(element) = diagram.get_mut(id) {
        element.text = node.label.clone();
        element.container = node.subgraph;
    }
    fit_circle(diagram, id, def);
    id
}

/// Grows a circle (`((text))`) around the center it was created at until its text fits the inscribed square.
fn fit_circle(diagram: &mut Diagram, id: ElementId, def: &cardinal_core::shapes::ShapeDef) {
    let is_circle = matches!(def.glyph, Glyph::Ellipse | Glyph::Dot) && def.size.0 == def.size.1;
    let Some(element) = diagram.get_mut(id).filter(|_| is_circle) else {
        return;
    };
    let (w, h) = edit::text_size(&element.text, Font::default().size);
    let diameter = w.hypot(h).ceil();
    if diameter <= element.bounds.w {
        return;
    }
    let center = element.bounds.center();
    element.bounds = Rect::new(
        (center.x - diameter / 2.0).round(),
        (center.y - diameter / 2.0).round(),
        diameter,
        diameter,
    );
}

/// Puts every node in the container of its subgraph, or in none at the top level.
///
/// An element already held through a group keeps the group: the link into the container is what moves.
fn membership(
    diagram: &mut Diagram,
    flow: &Flow,
    el: &HashMap<String, ElementId>,
    fresh: &HashSet<ElementId>,
) {
    let holders = holders(diagram);
    for node in &flow.nodes {
        let id = el[&node.id];
        let want = node
            .parent
            .as_ref()
            .and_then(|p| el.get(p))
            .copied()
            .filter(|w| holders.contains(w));
        if !fresh.contains(&id) && holder_of(diagram, id, &holders) == want {
            continue;
        }
        let link = link_of(diagram, id, &holders);
        if want.is_some_and(|w| diagram.owner_path(w).contains(&link)) {
            continue;
        }
        if let Some(element) = diagram.get_mut(link) {
            element.owner = want;
        }
    }
}

/// The element on the owner chain of `id` whose owner is a written container, or the top of the chain.
fn link_of(diagram: &Diagram, id: ElementId, holders: &HashSet<ElementId>) -> ElementId {
    let path = diagram.owner_path(id);
    match path.iter().skip(1).position(|p| holders.contains(p)) {
        Some(i) => path[i],
        None => *path.last().unwrap_or(&id),
    }
}

/// Matches the text's edges to the existing lines, updating, drawing and deleting lines as needed.
///
/// Returns the element pairs of every edge, for laying out new nodes.
fn connect(
    diagram: &mut Diagram,
    existing: &Diagram,
    old: &HashMap<ElementId, String>,
    flow: &Flow,
    el: &HashMap<String, ElementId>,
) -> Vec<(ElementId, ElementId)> {
    let mut pool: Vec<Option<Edge>> = edges(existing, old).into_iter().map(Some).collect();
    let mut pairs = Vec::new();
    for edge in &flow.edges {
        let (Some(&from), Some(&to)) = (el.get(&edge.from), el.get(&edge.to)) else {
            continue;
        };
        pairs.push((from, to));
        let slot = pool
            .iter_mut()
            .find(|w| w.as_ref().is_some_and(|w| w.from == from && w.to == to));
        match slot.and_then(Option::take) {
            Some(existing_edge) => restyle(diagram, &existing_edge, edge),
            None => draw(diagram, from, to, edge),
        }
    }
    let stale: Vec<ElementId> = pool.into_iter().flatten().map(|w| w.line).collect();
    edit::delete(diagram, &stale);
    pairs
}

/// Brings a matched line in line with its edge, touching only what differs.
fn restyle(diagram: &mut Diagram, matched: &Edge, edge: &read::Edge) {
    let Some(element) = diagram.get_mut(matched.line) else {
        return;
    };
    if element.text != edge.label {
        element.set_text(edge.label.clone());
    }
    let Some(Line {
        a: first,
        line_end: second,
        dashed,
        ..
    }) = element.line_mut()
    else {
        return;
    };
    *dashed = edge.dashed;
    let (from, to) = if matched.reversed {
        (second, first)
    } else {
        (first, second)
    };
    set_head(from, matched.tail, edge.tail);
    set_head(to, matched.head, edge.head);
    dress_line(element, edge, matched.reversed);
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
fn draw(diagram: &mut Diagram, from: ElementId, to: ElementId, edge: &read::Edge) {
    let id = edit::add_line(diagram, from, to, true);
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    element.text = edge.label.clone();
    if let Some(line) = element.line_mut() {
        line.dashed = edge.dashed;
        line.a.arrow = edge.tail;
        line.line_end.arrow = edge.head;
        line.open_arrow = !(edge.head || edge.tail);
    }
    dress_line(element, edge, false);
}
