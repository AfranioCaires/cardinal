use cardinal_core::{Element, Line, Point};

use super::{fragments, styles, unique, Ctx};
use crate::codec::edge::slot_x;
use crate::codec::label::{html_to_rich, html_to_text, rich_to_html, text_to_html};
use crate::codec::{self, value_key};
use crate::keys;
use crate::style::{num, StyleMap};
use crate::xml::Node;

/// The cells for one element: a vertex, or an edge followed by its label cells.
pub(super) fn element(ctx: &mut Ctx<'_>, element: &Element) -> Vec<Node> {
    let id = ctx.ids[&element.id].clone();
    let parent = ctx.parent_of(element);
    let routed = ctx.diagram.kind.spec().routing == cardinal_core::kinds::Routing::Tables;
    let style = styles::style_for(element, routed);
    match element.line() {
        Some(line) => edge(ctx, element, line, &id, &parent, &style),
        None => vec![vertex(ctx, element, &id, &parent, &style)],
    }
}

/// The label value to write: the preserved HTML when it still reads as `text` with the same stretches, the
/// stretches of `text` as HTML, or `text` itself.
fn value(element: &Element, text: &str, html: bool) -> String {
    let spans = element.rich.as_ref().map_or(&[][..], |r| r.spans_for(text));
    if let Some(raw) = element.extra.get(keys::VALUE_HTML) {
        let same_spans = spans.is_empty() || html_to_rich(raw).1 == spans;
        if html_to_text(raw) == text && same_spans {
            return raw.clone();
        }
    }
    if !spans.is_empty() {
        return rich_to_html(text, spans);
    }
    if html {
        return text_to_html(text);
    }
    text.to_string()
}

/// Cell attributes in draw.io order, then the preserved unmodeled ones.
fn cell(element: &Element, attrs: &[(&str, String)]) -> Node {
    let mut node = Node::new("mxCell");
    for (k, v) in attrs {
        node.set(k, v.as_str());
    }
    for (k, text) in prefixed(element, keys::CELL_ATTR) {
        node.set(k, text);
    }
    node
}

fn prefixed<'e>(element: &'e Element, prefix: &'e str) -> impl Iterator<Item = (&'e str, &'e str)> {
    element
        .extra
        .iter()
        .filter_map(move |(k, v)| Some((k.strip_prefix(prefix)?, v.as_str())))
}

/// Puts `id` and `value` on the cell, or on a `<UserObject>`/`<object>` wrapper when the element had one.
fn wrap(element: &Element, id: &str, value: String, mut cell_node: Node) -> Node {
    // draw.io keeps links on a wrapper, so a linked element that had none gets one.
    let linked = (!element.link.is_empty()).then_some("UserObject");
    let Some(tag) = element
        .extra
        .get(keys::WRAPPER)
        .map(String::as_str)
        .or(linked)
    else {
        let mut attrs = vec![("id".to_string(), id.to_string()), ("value".into(), value)];
        attrs.append(&mut cell_node.attrs);
        cell_node.attrs = attrs;
        return cell_node;
    };
    let mut node = Node::new(tag).with("label", value);
    for (k, text) in prefixed(element, keys::WRAPPER_ATTR) {
        node.set(k, text);
    }
    if !element.link.is_empty() {
        node.set("link", element.link.as_str());
    }
    node.set("id", id);
    node.children.push(cell_node);
    node
}

fn geometry(element: &Element) -> Node {
    let mut node = Node::new("mxGeometry");
    for (k, text) in prefixed(element, keys::GEOMETRY_ATTR) {
        node.set(k, text);
    }
    node.set("as", "geometry");
    node
}

fn point(name: Option<&str>, position: Point, origin: Point) -> Node {
    let mut node = Node::new("mxPoint")
        .with("x", num(position.x - origin.x))
        .with("y", num(position.y - origin.y));
    if let Some(name) = name {
        node.set("as", name);
    }
    node
}

fn vertex(ctx: &Ctx<'_>, element: &Element, id: &str, parent: &str, style: &StyleMap) -> Node {
    let html = style.flag("html");
    let text = cardinal_core::codec::flat_text(element, Some(cardinal_core::uml::SEPARATOR));
    let mut cell_node = cell(
        element,
        &[
            ("style", styles::text(element, style)),
            ("vertex", "1".into()),
            ("parent", parent.into()),
        ],
    );
    let rect = element.bounds;
    let mut node = geometry(element);
    let relative_frame = ctx
        .frame_bounds(parent)
        .filter(|f| node.attr("relative") == Some("1") && f.w > 0.0 && f.h > 0.0);
    let (x, y) = match relative_frame {
        Some(frame) => {
            let off = offset(element);
            node.children
                .push(point(Some("offset"), off, Point::default()));
            (
                (rect.x - frame.x - off.x) / frame.w,
                (rect.y - frame.y - off.y) / frame.h,
            )
        }
        None => {
            node.unset("relative");
            let origin = ctx.origin(parent);
            (rect.x - origin.x, rect.y - origin.y)
        }
    };
    let mut bounds = vec![("x", num(x)), ("y", num(y))];
    bounds.extend([("width", num(rect.w)), ("height", num(rect.h))]);
    let mut attrs: Vec<(String, String)> = bounds
        .into_iter()
        .filter(|(k, v)| v != "0" || k.starts_with('w') || k.starts_with('h'))
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    attrs.append(&mut node.attrs);
    node.attrs = attrs;
    node.children
        .extend(fragments(element.extra.get(keys::GEOMETRY_XML)));
    cell_node.children.push(node);
    wrap(element, id, value(element, &text, html), cell_node)
}

fn offset(element: &Element) -> Point {
    element
        .extra
        .get(keys::OFFSET)
        .and_then(|s| s.split_once(','))
        .and_then(|(x, y)| Some(Point::new(x.parse().ok()?, y.parse().ok()?)))
        .unwrap_or_default()
}

fn edge(
    ctx: &mut Ctx<'_>,
    element: &Element,
    line: &Line,
    id: &str,
    parent: &str,
    style: &StyleMap,
) -> Vec<Node> {
    let html = style.flag("html");
    let end_id = |el: Option<cardinal_core::ElementId>, key: &str| {
        el.and_then(|x| ctx.ids.get(&x).cloned()).or_else(|| {
            element
                .extra
                .get(key)
                .filter(|k| ctx.exists(k) && k.as_str() != id)
                .cloned()
        })
    };
    let source = end_id(line.a.element, keys::SOURCE);
    let target = end_id(line.line_end.element, keys::TARGET);
    let mut attrs = vec![
        ("style", styles::text(element, style)),
        ("edge", "1".to_string()),
        ("parent", parent.to_string()),
    ];
    attrs.extend(source.clone().map(|s| ("source", s)));
    attrs.extend(target.clone().map(|t| ("target", t)));
    let mut cell_node = cell(element, &attrs);

    let origin = ctx.origin(parent);
    let mut node = geometry(element);
    node.set("relative", "1");
    if let (None, Some(first)) = (&source, line.points.first()) {
        node.children
            .push(point(Some("sourcePoint"), *first, origin));
    }
    if let (None, Some(last)) = (&target, line.points.last()) {
        node.children
            .push(point(Some("targetPoint"), *last, origin));
    }
    if !line.smart && line.points.len() > 2 {
        let mut arr = Node::new("Array").with("as", "points");
        let inner = &line.points[1..line.points.len() - 1];
        arr.children
            .extend(inner.iter().map(|p| point(None, *p, origin)));
        node.children.push(arr);
    }
    node.children
        .extend(fragments(element.extra.get(keys::GEOMETRY_XML)));
    cell_node.children.push(node);

    let middle_cell = element
        .extra
        .contains_key(&format!("{}m", keys::LABEL_CELL));
    let own_text = if middle_cell {
        String::new()
    } else {
        value(element, &element.text, html)
    };
    let mut out = vec![wrap(element, id, own_text, cell_node)];
    let mut slots = vec![
        ('a', line.a.label.as_str()),
        ('b', line.line_end.label.as_str()),
    ];
    if middle_cell {
        slots.push(('m', element.text.as_str()));
    }
    for (slot, text) in slots.into_iter().filter(|(_, t)| !t.is_empty()) {
        out.push(label_cell(ctx, element, id, slot, text));
    }
    out
}

fn label_cell(ctx: &mut Ctx<'_>, element: &Element, edge_id: &str, slot: char, text: &str) -> Node {
    let fallback = format!("{edge_id}-label-{slot}");
    let raw = fragments(element.extra.get(&format!("{}{slot}", keys::LABEL_CELL)))
        .into_iter()
        .next();
    let Some(mut existing) = raw else {
        let id = unique(&mut ctx.used, None, fallback);
        let mut geometry_node = Node::new("mxGeometry")
            .with("x", num(slot_x(slot)))
            .with("relative", "1")
            .with("as", "geometry");
        geometry_node
            .children
            .push(Node::new("mxPoint").with("as", "offset"));
        let mut node = Node::new("mxCell")
            .with("id", id)
            .with("value", text_to_html(text))
            .with(
                "style",
                "edgeLabel;html=1;align=center;verticalAlign=middle;resizable=0;points=[];",
            )
            .with("vertex", "1")
            .with("connectable", "0")
            .with("parent", edge_id);
        node.children.push(geometry_node);
        return node;
    };
    let wanted = codec::cell_id(&existing).to_string();
    let id = unique(&mut ctx.used, Some(wanted), fallback);
    let value_key = value_key(&existing);
    let inner = match existing.name.as_str() {
        "mxCell" => Some(&mut existing),
        _ => existing.children.iter_mut().find(|c| c.name == "mxCell"),
    };
    let html = inner
        .as_ref()
        .is_some_and(|c| StyleMap::parse(c.attr("style").unwrap_or_default()).flag("html"));
    if let Some(node) = inner {
        node.set("parent", edge_id);
    }
    let old = existing.attr(value_key).unwrap_or_default().to_string();
    let reads = if html { html_to_text(&old) } else { old };
    if reads != text {
        let new = if html {
            text_to_html(text)
        } else {
            text.to_string()
        };
        existing.set(value_key, new);
    }
    existing.set("id", id);
    existing
}
