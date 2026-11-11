use std::collections::{BTreeMap, HashMap};

use cardinal_core::{Bends, ElementId, Line, LineEnd, LinePath, Marker, Point, Rect};

use super::cells::{Cell, Cells, Role};
use super::label;
use crate::keys;
use crate::style::StyleMap;

/// Arrow, marker and stroke settings of an edge style, as Cardinal models them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Decor {
    pub a_arrow: bool,
    pub a_marker: Marker,
    pub b_arrow: bool,
    pub b_marker: Marker,
    pub open_arrow: bool,
    pub dashed: bool,
    pub width: f32,
}

/// One end decoration: arrowhead, marker, whether the arrowhead is open, and whether the name was understood.
struct End {
    arrow: bool,
    marker: Marker,
    open: bool,
    known: bool,
}

fn end(name: &str, fill: bool) -> End {
    let arrow = |open: bool| End {
        arrow: true,
        marker: Marker::None,
        open,
        known: true,
    };
    let mark = |marker: Marker| End {
        arrow: false,
        marker,
        open: false,
        known: true,
    };
    match name {
        "none" | "" => mark(Marker::None),
        "block" | "blockThin" if !fill => mark(Marker::Triangle),
        "diamond" | "diamondThin" if fill => mark(Marker::FilledDiamond),
        "diamond" | "diamondThin" => mark(Marker::Diamond),
        "open" | "openThin" | "openAsync" | "async" => arrow(true),
        "classic" | "classicThin" | "block" | "blockThin" => arrow(!fill),
        "ERone" => mark(Marker::One),
        "ERmandOne" => mark(Marker::MandatoryOne),
        "ERmany" => mark(Marker::Many),
        "ERoneToMany" => mark(Marker::OneOrMany),
        "ERzeroToMany" => mark(Marker::ZeroOrMany),
        "ERzeroToOne" => mark(Marker::ZeroOrOne),
        n if n.starts_with("ER") => End {
            known: false,
            ..mark(Marker::None)
        },
        _ => End {
            known: false,
            ..arrow(!fill)
        },
    }
}

/// Decodes the Cardinal-modelled parts of an edge style, plus arrow names it could only approximate.
pub(crate) fn decor(s: &StyleMap) -> (Decor, Vec<String>) {
    let b_name = s.get("endArrow").unwrap_or("classic");
    let a_name = s.get("startArrow").unwrap_or("none");
    let fill = |k: &str| s.get(k) != Some("0");
    let b = end(b_name, fill("endFill"));
    let a = end(a_name, fill("startFill"));
    let unknown = [(&a, a_name), (&b, b_name)]
        .iter()
        .filter(|(e, _)| !e.known)
        .map(|(_, n)| n.to_string())
        .collect();
    let open_arrow = [&b, &a].iter().find(|e| e.arrow).is_some_and(|e| e.open);
    let decor = Decor {
        a_arrow: a.arrow,
        a_marker: a.marker,
        b_arrow: b.arrow,
        b_marker: b.marker,
        open_arrow,
        dashed: s.flag("dashed"),
        width: s.num("strokeWidth").unwrap_or(1.0),
    };
    (decor, unknown)
}

/// How an edge style says the edge runs: its path, its bends and whether it hops over the edges below it.
pub(crate) fn shape(s: &StyleMap) -> (LinePath, Bends, bool) {
    let orthogonal = matches!(
        s.get("edgeStyle"),
        Some(
            "orthogonalEdgeStyle"
                | "elbowEdgeStyle"
                | "entityRelationEdgeStyle"
                | "isometricEdgeStyle"
        )
    );
    let path = [LinePath::Straight, LinePath::Orthogonal][orthogonal as usize];
    let bends = if s.flag("curved") {
        Bends::Curved
    } else {
        [Bends::Sharp, Bends::Rounded][s.flag("rounded") as usize]
    };
    let jumps = s.get("jumpStyle").is_some_and(|j| j != "none");
    (path, bends, jumps)
}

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
        let x = c.geometry.as_ref().map_or(0.0, |g| g.num("x"));
        let slot = match x {
            x if x <= -0.5 => 'a',
            x if x >= 0.5 => 'b',
            _ => 'm',
        };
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
    let s = c.style_map();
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
    let (d, _) = decor(&s);
    let (path, bends, jumps) = shape(&s);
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
        b: LineEnd {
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
