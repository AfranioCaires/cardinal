use cardinal_core::{Element, ElementKind, Line, Point};

use super::{fragments, styles, unique, Ctx};
use crate::keys;
use crate::read::label::{html_to_rich, html_to_text, rich_to_html, text_to_html};
use crate::style::{num, StyleMap};
use crate::xml::Node;

/// The cells for one element: a vertex, or an edge followed by its label cells.
pub(super) fn element(ctx: &mut Ctx<'_>, e: &Element) -> Vec<Node> {
    let id = ctx.ids[&e.id].clone();
    let parent = ctx.parent_of(e);
    let routed = ctx.d.kind == cardinal_core::DiagramKind::Logical;
    let style = styles::style_for(e, routed);
    match e.line() {
        Some(l) => edge(ctx, e, l, &id, &parent, &style),
        None => vec![vertex(ctx, e, &id, &parent, &style)],
    }
}

/// The label value to write: the preserved HTML when it still reads as `text` with the same stretches, the
/// stretches of `text` as HTML, or `text` itself.
fn value(e: &Element, text: &str, html: bool) -> String {
    let spans = e.rich.as_ref().map_or(&[][..], |r| r.spans_for(text));
    if let Some(raw) = e.extra.get(keys::VALUE_HTML) {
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

/// Text shown for kinds whose content is not just [`Element::text`].
fn display_text(e: &Element) -> String {
    match &e.kind {
        ElementKind::Table(t) => {
            let fields: Vec<String> = t
                .fields
                .iter()
                .map(|f| {
                    if f.data_type.is_empty() {
                        f.name.clone()
                    } else {
                        format!("{}: {}", f.name, f.data_type)
                    }
                })
                .collect();
            format!("{}\n--\n{}", e.text, fields.join("\n"))
        }
        ElementKind::Legend { items } => {
            let mut lines = vec![e.text.clone()];
            lines.extend(items.iter().map(|i| i.text.clone()));
            lines.join("\n")
        }
        _ => e.text.clone(),
    }
}

/// Cell attributes in draw.io order, then the preserved unmodeled ones.
fn cell(e: &Element, attrs: &[(&str, String)]) -> Node {
    let mut c = Node::new("mxCell");
    for (k, v) in attrs {
        c.set(k, v.as_str());
    }
    for (k, v) in prefixed(e, keys::CELL_ATTR) {
        c.set(k, v);
    }
    c
}

fn prefixed<'e>(e: &'e Element, prefix: &'e str) -> impl Iterator<Item = (&'e str, &'e str)> {
    e.extra
        .iter()
        .filter_map(move |(k, v)| Some((k.strip_prefix(prefix)?, v.as_str())))
}

/// Puts `id` and `value` on the cell, or on a `<UserObject>`/`<object>` wrapper when the element had one.
fn wrap(e: &Element, id: &str, value: String, mut c: Node) -> Node {
    // draw.io keeps links on a wrapper, so a linked element that had none gets one.
    let linked = Some("UserObject").filter(|_| !e.link.is_empty());
    let Some(tag) = e.extra.get(keys::WRAPPER).map(String::as_str).or(linked) else {
        let mut attrs = vec![("id".to_string(), id.to_string()), ("value".into(), value)];
        attrs.append(&mut c.attrs);
        c.attrs = attrs;
        return c;
    };
    let mut w = Node::new(tag).with("label", value);
    for (k, v) in prefixed(e, keys::WRAPPER_ATTR) {
        w.set(k, v);
    }
    if !e.link.is_empty() {
        w.set("link", e.link.as_str());
    }
    w.set("id", id);
    w.children.push(c);
    w
}

fn geometry(e: &Element) -> Node {
    let mut g = Node::new("mxGeometry");
    for (k, v) in prefixed(e, keys::GEOMETRY_ATTR) {
        g.set(k, v);
    }
    g.set("as", "geometry");
    g
}

fn point(name: Option<&str>, p: Point, o: Point) -> Node {
    let mut n = Node::new("mxPoint")
        .with("x", num(p.x - o.x))
        .with("y", num(p.y - o.y));
    if let Some(name) = name {
        n.set("as", name);
    }
    n
}

fn vertex(ctx: &Ctx<'_>, e: &Element, id: &str, parent: &str, style: &StyleMap) -> Node {
    let html = style.flag("html");
    let text = display_text(e);
    let mut c = cell(
        e,
        &[
            ("style", styles::text(e, style)),
            ("vertex", "1".into()),
            ("parent", parent.into()),
        ],
    );
    let b = e.bounds;
    let mut g = geometry(e);
    let relative_frame = ctx
        .frame_bounds(parent)
        .filter(|f| g.attr("relative") == Some("1") && f.w > 0.0 && f.h > 0.0);
    let (x, y) = match relative_frame {
        Some(f) => {
            let off = offset(e);
            g.children
                .push(point(Some("offset"), off, Point::default()));
            ((b.x - f.x - off.x) / f.w, (b.y - f.y - off.y) / f.h)
        }
        None => {
            g.unset("relative");
            let o = ctx.origin(parent);
            (b.x - o.x, b.y - o.y)
        }
    };
    let mut bounds = vec![("x", num(x)), ("y", num(y))];
    bounds.extend([("width", num(b.w)), ("height", num(b.h))]);
    let mut attrs: Vec<(String, String)> = bounds
        .into_iter()
        .filter(|(k, v)| v != "0" || k.starts_with('w') || k.starts_with('h'))
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    attrs.append(&mut g.attrs);
    g.attrs = attrs;
    g.children
        .extend(fragments(e.extra.get(keys::GEOMETRY_XML)));
    c.children.push(g);
    wrap(e, id, value(e, &text, html), c)
}

fn offset(e: &Element) -> Point {
    e.extra
        .get(keys::OFFSET)
        .and_then(|s| s.split_once(','))
        .and_then(|(x, y)| Some(Point::new(x.parse().ok()?, y.parse().ok()?)))
        .unwrap_or_default()
}

fn edge(
    ctx: &mut Ctx<'_>,
    e: &Element,
    l: &Line,
    id: &str,
    parent: &str,
    style: &StyleMap,
) -> Vec<Node> {
    let html = style.flag("html");
    let end_id = |el: Option<cardinal_core::ElementId>, key: &str| {
        el.and_then(|x| ctx.ids.get(&x).cloned()).or_else(|| {
            e.extra
                .get(key)
                .filter(|k| ctx.exists(k) && k.as_str() != id)
                .cloned()
        })
    };
    let source = end_id(l.a.element, keys::SOURCE);
    let target = end_id(l.b.element, keys::TARGET);
    let mut attrs = vec![
        ("style", styles::text(e, style)),
        ("edge", "1".to_string()),
        ("parent", parent.to_string()),
    ];
    attrs.extend(source.clone().map(|s| ("source", s)));
    attrs.extend(target.clone().map(|t| ("target", t)));
    let mut c = cell(e, &attrs);

    let o = ctx.origin(parent);
    let mut g = geometry(e);
    g.set("relative", "1");
    if let (None, Some(p)) = (&source, l.points.first()) {
        g.children.push(point(Some("sourcePoint"), *p, o));
    }
    if let (None, Some(p)) = (&target, l.points.last()) {
        g.children.push(point(Some("targetPoint"), *p, o));
    }
    if !l.smart && l.points.len() > 2 {
        let mut arr = Node::new("Array").with("as", "points");
        let inner = &l.points[1..l.points.len() - 1];
        arr.children
            .extend(inner.iter().map(|p| point(None, *p, o)));
        g.children.push(arr);
    }
    g.children
        .extend(fragments(e.extra.get(keys::GEOMETRY_XML)));
    c.children.push(g);

    let middle_cell = e.extra.contains_key(&format!("{}m", keys::LABEL_CELL));
    let own_text = if middle_cell {
        String::new()
    } else {
        value(e, &e.text, html)
    };
    let mut out = vec![wrap(e, id, own_text, c)];
    let mut slots = vec![('a', l.a.label.as_str()), ('b', l.b.label.as_str())];
    if middle_cell {
        slots.push(('m', e.text.as_str()));
    }
    for (slot, text) in slots.into_iter().filter(|(_, t)| !t.is_empty()) {
        out.push(label_cell(ctx, e, id, slot, text));
    }
    out
}

fn label_cell(ctx: &mut Ctx<'_>, e: &Element, edge_id: &str, slot: char, text: &str) -> Node {
    let fallback = format!("{edge_id}-label-{slot}");
    let raw = fragments(e.extra.get(&format!("{}{slot}", keys::LABEL_CELL)))
        .into_iter()
        .next();
    let Some(mut n) = raw else {
        let id = unique(&mut ctx.used, None, fallback);
        let x = match slot {
            'a' => "-0.8",
            'b' => "0.8",
            _ => "0",
        };
        let mut g = Node::new("mxGeometry")
            .with("x", x)
            .with("relative", "1")
            .with("as", "geometry");
        g.children.push(Node::new("mxPoint").with("as", "offset"));
        let mut c = Node::new("mxCell")
            .with("id", id)
            .with("value", text_to_html(text))
            .with(
                "style",
                "edgeLabel;html=1;align=center;verticalAlign=middle;resizable=0;points=[];",
            )
            .with("vertex", "1")
            .with("connectable", "0")
            .with("parent", edge_id);
        c.children.push(g);
        return c;
    };
    let wanted = super::cell_id(&n);
    let id = unique(&mut ctx.used, Some(wanted), fallback);
    let wrapped = n.name != "mxCell";
    let value_key = if wrapped { "label" } else { "value" };
    let inner = if wrapped {
        n.children.iter_mut().find(|c| c.name == "mxCell")
    } else {
        Some(&mut n)
    };
    let html = inner
        .as_ref()
        .is_some_and(|c| StyleMap::parse(c.attr("style").unwrap_or_default()).flag("html"));
    if let Some(c) = inner {
        c.set("parent", edge_id);
    }
    let old = n.attr(value_key).unwrap_or_default().to_string();
    let reads = if html { html_to_text(&old) } else { old };
    if reads != text {
        let new = if html {
            text_to_html(text)
        } else {
            text.to_string()
        };
        n.set(value_key, new);
    }
    n.set("id", id);
    n
}
