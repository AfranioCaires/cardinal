//! Options and geometry helpers shared by the layout algorithms.
//!
//! [`LayoutOptions`] carries spacing and grid settings. The helpers decide which elements are nodes, measure
//! them, move them together with their children, and re-anchor attached lines after nodes move
//! ([`reset_lines`]); without that step links keep their old vertices.

use std::collections::{HashMap, HashSet};

use cardinal_core::geom::Point;
use cardinal_core::layout;
use cardinal_core::model::*;

/// Spacing and behavior shared by every layout function. Distances are in diagram units.
#[derive(Clone, Debug)]
pub struct LayoutOptions {
    /// Minimum horizontal space between neighboring nodes.
    pub h_gap: f32,
    /// Vertical space between layers.
    pub v_gap: f32,
    /// Positions are snapped to multiples of this value. Zero or less rounds to whole units instead.
    pub grid: f32,
    /// Space left between the top-left corner of the diagram and the first node.
    pub margin: f32,
    /// When true, cardinality labels the user dragged by hand return to automatic placement. When false they keep their offset from the midpoint of their line.
    pub reset_manual_labels: bool,
    /// When true, layers run left to right instead of top to bottom, which suits wide screens.
    pub horizontal: bool,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            h_gap: 40.0,
            v_gap: 70.0,
            grid: 10.0,
            margin: 40.0,
            reset_manual_labels: true,
            horizontal: true,
        }
    }
}

/// Rounds `v` to the nearest multiple of `grid`.
pub(crate) fn snap(v: f32, grid: f32) -> f32 {
    if grid > 0.0 {
        (v / grid).round() * grid
    } else {
        v.round()
    }
}

/// True for elements the layout positions: everything except lines and cardinality labels, and except children, which move with their parent.
pub(crate) fn is_node(e: &Element) -> bool {
    !matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_)) && e.parent.is_none()
}

/// Width and height of the element as drawn, at least one unit each.
pub(crate) fn node_size(e: &Element) -> (f32, f32) {
    let b = layout::drawn_bounds(e);
    (b.w.max(1.0), b.h.max(1.0))
}

/// Moves the element so its top-left corner is at `at`, carrying every descendant (labels, attributes owned by `parent`) by the same offset.
pub(crate) fn place(d: &mut Diagram, id: ElementId, at: Point) {
    let Some(e) = d.get_mut(id) else { return };
    let (dx, dy) = (at.x - e.bounds.x, at.y - e.bounds.y);
    e.bounds.x = at.x;
    e.bounds.y = at.y;
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    let mut moved: HashSet<ElementId> = HashSet::from([id]);
    loop {
        let kids: Vec<usize> = d
            .elements
            .iter()
            .enumerate()
            .filter(|(_, c)| c.parent.is_some_and(|p| moved.contains(&p)) && !moved.contains(&c.id))
            .map(|(i, _)| i)
            .collect();
        if kids.is_empty() {
            break;
        }
        for i in kids {
            let c = &mut d.elements[i];
            c.bounds = c.bounds.translate(dx, dy);
            moved.insert(c.id);
        }
    }
}

/// Replaces the vertices of every attached line with the two element anchors, and fixes up cardinality labels.
///
/// `old_mid` holds the line midpoints from before the layout. Manual labels either lose their manual flag or follow the midpoint, depending on [`LayoutOptions::reset_manual_labels`].
///
/// Two-point centre-to-centre lines: cardinal_core::layout::route clips them to the shapes when drawing.
pub(crate) fn reset_lines(
    d: &mut Diagram,
    opts: &LayoutOptions,
    old_mid: &HashMap<ElementId, Point>,
) {
    let anchors: HashMap<ElementId, Point> = d
        .elements
        .iter()
        .filter(|e| !e.kind.is_line() && !matches!(e.kind, ElementKind::Cardinality(_)))
        .map(|e| (e.id, layout::anchor(e)))
        .collect();
    let mut new_mid: HashMap<ElementId, Point> = HashMap::new();
    for e in d.elements.iter_mut() {
        let id = e.id;
        if let ElementKind::Line(l) = &mut e.kind {
            if let (Some(a), Some(b)) = (
                l.a.element.and_then(|x| anchors.get(&x)),
                l.b.element.and_then(|x| anchors.get(&x)),
            ) {
                l.points = vec![*a, *b];
                new_mid.insert(id, Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0));
            }
        }
    }
    for e in d.elements.iter_mut() {
        if let ElementKind::Cardinality(c) = &mut e.kind {
            if !c.manual {
                continue;
            }
            if opts.reset_manual_labels {
                c.manual = false;
                continue;
            }
            let Some(l) = c.line else {
                continue;
            };
            if let (Some(o), Some(n)) = (old_mid.get(&l), new_mid.get(&l)) {
                e.bounds = e.bounds.translate(n.x - o.x, n.y - o.y);
            }
        }
    }
}

/// Midpoint of each element's routed line, keyed by element id. Elements that do not route to a line are omitted.
pub(crate) fn line_mids(d: &Diagram) -> HashMap<ElementId, Point> {
    d.elements
        .iter()
        .filter_map(|e| {
            let pts = layout::route(d, e);
            if pts.len() < 2 {
                return None;
            }
            let (a, b) = (pts[0], pts[pts.len() - 1]);
            Some((e.id, Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)))
        })
        .collect()
}
