//! Options and geometry helpers shared by the layout algorithms.
//!
//! [`LayoutOptions`] carries the one setting callers choose; spacing and grid are fixed. The helpers decide which
//! elements are nodes, measure them, move them together with their children, pack boxes into rows and re-anchor
//! attached lines after nodes move ([`reset_lines`]); without that step links keep their old vertices.

use std::collections::{HashMap, HashSet};

use cardinal_core::geom::Point;
use cardinal_core::layout;
use cardinal_core::model::*;

use crate::sugiyama;

/// What callers choose about a layout. Every caller takes the default; the layer direction is only switched by tests.
#[derive(Clone, Debug)]
pub struct LayoutOptions {
    /// When true (the default), layers run left to right instead of top to bottom, which suits wide screens.
    pub(crate) horizontal: bool,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self { horizontal: true }
    }
}

/// Minimum horizontal space between neighboring nodes.
pub(crate) const H_GAP: f32 = 40.0;
/// Vertical space between layers.
pub(crate) const V_GAP: f32 = 70.0;
/// Positions are snapped to multiples of this value.
pub(crate) const GRID: f32 = 10.0;
/// Space left between the top-left corner of the diagram and the first node.
pub(crate) const MARGIN: f32 = 40.0;
/// Width over height of the rows that packed boxes wrap into, roughly a screen's.
pub(crate) const SCREEN_ASPECT: f32 = 1.6;

/// Rounds `v` to the nearest multiple of `grid`.
pub(crate) fn snap(v: f32, grid: f32) -> f32 {
    if grid > 0.0 {
        (v / grid).round() * grid
    } else {
        v.round()
    }
}

/// Parameters of the layered engine for a diagram layout, with components packed two gaps apart.
pub(crate) fn layered(align_top: bool, horizontal: bool) -> sugiyama::Params {
    sugiyama::Params {
        h_gap: H_GAP,
        v_gap: V_GAP,
        comp_gap: H_GAP * 2.0,
        align_top,
        horizontal,
        reversed: false,
    }
}

/// True for elements the layout positions: everything except lines and cardinality labels, and except children, which move with their parent.
pub fn is_node(element: &Element) -> bool {
    !element.kind.is_connector() && element.parent.is_none()
}

/// Width and height of the element as drawn, at least one unit each.
pub(crate) fn node_size(element: &Element) -> (f32, f32) {
    let bounds = layout::drawn_bounds(element);
    (bounds.w.max(1.0), bounds.h.max(1.0))
}

/// Moves the element so its top-left corner is at `at`, carrying every descendant (labels, attributes owned by `parent`) by the same offset.
pub(crate) fn place(diagram: &mut Diagram, id: ElementId, at: Point) {
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    let (dx, dy) = (at.x - element.bounds.x, at.y - element.bounds.y);
    element.bounds.x = at.x;
    element.bounds.y = at.y;
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    let carried = diagram.descendants(&[id]);
    for descendant in diagram
        .elements
        .iter_mut()
        .filter(|c| carried.contains(&c.id))
    {
        descendant.bounds = descendant.bounds.translate(dx, dy);
    }
}

/// Gives a table the size it was laid out with, which [`node_size`] may have measured larger than its stored bounds.
pub(crate) fn keep_table_size(diagram: &mut Diagram, id: ElementId, (w, h): (f32, f32)) {
    if let Some(element) = diagram.get_mut(id).filter(|e| e.table().is_some()) {
        element.bounds.w = w;
        element.bounds.h = h;
    }
}

/// Adds an edge for every line between two nodes of `index` that `covered` does not already link, either way round,
/// and marks the pair covered.
pub(crate) fn line_edges(
    diagram: &Diagram,
    index: &HashMap<ElementId, usize>,
    covered: &mut HashSet<(ElementId, ElementId)>,
    edges: &mut Vec<(usize, usize)>,
) {
    for element in &diagram.elements {
        let Some(line) = element.line() else { continue };
        let (Some(source), Some(target)) = (line.a.element, line.line_end.element) else {
            continue;
        };
        if covered.contains(&(source, target)) {
            continue;
        }
        if let (Some(&ia), Some(&ib)) = (index.get(&source), index.get(&target)) {
            edges.push((ia, ib));
            covered.insert((source, target));
            covered.insert((target, source));
        }
    }
}

/// Top-left corners for boxes of `sizes` laid out in `order` along rows no wider than `limit` (a box wider than
/// that gets a row of its own), with the given gaps between boxes and rows.
pub(crate) fn pack_rows(
    sizes: &[(f32, f32)],
    order: impl IntoIterator<Item = usize>,
    limit: f32,
    gap_x: f32,
    gap_y: f32,
) -> Vec<Point> {
    let mut out = vec![Point::new(0.0, 0.0); sizes.len()];
    let (mut x, mut y, mut row_h) = (0.0_f32, 0.0_f32, 0.0_f32);
    for i in order {
        let (w, h) = sizes[i];
        if x > 0.0 && x + w > limit {
            x = 0.0;
            y += row_h + gap_y;
            row_h = 0.0;
        }
        out[i] = Point::new(x, y);
        x += w + gap_x;
        row_h = row_h.max(h);
    }
    out
}

/// Replaces the vertices of every attached line with the two element anchors, and returns cardinality labels moved
/// by hand to automatic placement.
///
/// Two-point centre-to-centre lines: cardinal_core::layout::route clips them to the shapes when drawing.
pub(crate) fn reset_lines(diagram: &mut Diagram) {
    let anchors: HashMap<ElementId, Point> = diagram
        .elements
        .iter()
        .filter(|e| !e.kind.is_connector())
        .map(|e| (e.id, layout::anchor(e)))
        .collect();
    for element in diagram.elements.iter_mut() {
        match &mut element.kind {
            ElementKind::Line(line) => {
                if let (Some(source), Some(target)) = (
                    line.a.element.and_then(|x| anchors.get(&x)),
                    line.line_end.element.and_then(|x| anchors.get(&x)),
                ) {
                    line.points = vec![*source, *target];
                }
            }
            ElementKind::Cardinality(cardinality) => cardinality.manual = false,
            _ => {}
        }
    }
}
