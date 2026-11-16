use std::collections::{BTreeMap, HashMap};

use cardinal_core::{ElementId, Line, LineEnd, Point, Rect};

use super::cells::{Cell, Cells, Role};
use crate::codec::edge::{decor, shape, slot_of};
use crate::codec::label;
use crate::keys;

/// The edge label cells folded into a line, by slot: `a` near the source, `b` near the target, `m` in the middle.
pub(crate) struct Labels {
    pub text: String,
    pub a: String,
    pub b: String,
    /// Raw XML of the label cell occupying each slot, for round-tripping.
    pub raw: BTreeMap<char, String>,
}

/// Folds the label cells `children` of an edge into its text and end labels.
pub(crate) fn labels(value: String, children: &[&Cell]) -> Labels {
    let mut out = Labels {
        text: value,
        a: String::new(),
        b: String::new(),
        raw: BTreeMap::new(),
    };
    for c in children {
        let text = label_text(c);
        let slot = slot_of(c.geometry.as_ref().map_or(0.0, |g| g.num("x")));
        let target = match slot {
            'a' => &mut out.a,
            'b' => &mut out.b,
            _ => &mut out.text,
        };
        // Only a label that has its slot to itself can be written back as the same cell.
        if target.is_empty() && !out.raw.contains_key(&slot) {
            out.raw.insert(slot, c.raw.to_xml());
        }
        if !target.is_empty() {
            target.push('\n');
        }
        target.push_str(&text);
    }
    out
}

/// Plain text of a cell label, decoding HTML when the style says `html=1`.
pub(crate) fn label_text(c: &Cell) -> String {
    if c.style_map().flag("html") {
        return label::html_to_text(&c.value);
    }
    c.value.clone()
}

/// Builds the [`Line`] of edge cell `c`, with absolute points.
pub(crate) fn line(
    cells: &Cells,
    c: &Cell,
    ids: &HashMap<String, ElementId>,
    bounds: &HashMap<String, Rect>,
    extra: &mut BTreeMap<String, String>,
) -> Line {
    let style_map = c.style_map();
    let origin = cells.origin(c.parent.as_deref());
    let abs = |p: Point| p.offset(origin.x, origin.y);
    let waypoints: Vec<Point> = c.waypoints().into_iter().map(abs).collect();
    let resolve = |end: &Option<String>, key: &str, extra: &mut BTreeMap<String, String>| {
        let id = end.as_deref()?;
        let mapped = ids.get(id).copied();
        if mapped.is_none() {
            extra.insert(key.to_string(), id.to_string());
        }
        mapped
    };
    let a_el = resolve(&c.source, keys::SOURCE, extra);
    let b_el = resolve(&c.target, keys::TARGET, extra);
    let center_of = |end: &Option<String>| {
        let id = end.as_deref()?;
        bounds.get(id).copied().or_else(|| {
            let cell = cells
                .get(id)
                .filter(|_| cells.role(id) == Some(Role::Group))?;
            Some(cells.bounds(cell))
        })
    };
    let fallback = |near: Option<Point>| near.unwrap_or_default();
    let start = match (a_el, c.geometry_point("sourcePoint")) {
        (None, Some(p)) => abs(p),
        _ => center_of(&c.source)
            .map(|r| r.center())
            .unwrap_or_else(|| fallback(waypoints.first().copied())),
    };
    let end_pt = match (b_el, c.geometry_point("targetPoint")) {
        (None, Some(p)) => abs(p),
        _ => center_of(&c.target)
            .map(|r| r.center())
            .unwrap_or_else(|| fallback(waypoints.last().copied())),
    };
    let (d, _) = decor(&style_map);
    let (path, bends, jumps) = shape(&style_map);
    let smart = waypoints.is_empty();
    let mut points = vec![start];
    points.extend(waypoints);
    points.push(end_pt);
    Line {
        a: LineEnd {
            element: a_el,
            arrow: d.a_arrow,
            marker: d.a_marker,
            label: String::new(),
        },
        line_end: LineEnd {
            element: b_el,
            arrow: d.b_arrow,
            marker: d.b_marker,
            label: String::new(),
        },
        points,
        dashed: d.dashed,
        width: d.width,
        open_arrow: d.open_arrow,
        smart,
        path,
        bends,
        jumps,
    }
}
