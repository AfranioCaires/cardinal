//! Overlap removal without a full re-layout.
//!
//! [`tidy_with`] visits nodes in reading order and pushes any node that overlaps an earlier one right or down to the nearest free grid position, so a hand-drawn diagram keeps its overall shape.

use std::collections::HashSet;

use cardinal_core::geom::Rect;
use cardinal_core::layout;
use cardinal_core::model::*;

use crate::*;

/// Removes overlaps with the default [`LayoutOptions`]. See [`tidy_with`].
pub fn tidy(d: &mut Diagram, selection: &[ElementId]) {
    tidy_with(d, selection, &LayoutOptions::default());
}

/// Separates overlapping nodes, moving as few as possible.
///
/// When `selection` is empty every node may move. Otherwise only the selected nodes move and the others act as fixed obstacles. A node is displaced along the axis in which it is farthest from the obstacle, and snapped up to the grid.
pub fn tidy_with(d: &mut Diagram, selection: &[ElementId], opts: &LayoutOptions) {
    let margin = (opts.h_gap / 2.0).max(opts.grid);
    let sel: HashSet<ElementId> = selection.iter().copied().collect();
    let all: Vec<(ElementId, Rect)> = d
        .elements
        .iter()
        .filter(|e| is_node(e))
        .map(|e| (e.id, layout::drawn_bounds(e)))
        .collect();
    let movable = |id: &ElementId| sel.is_empty() || sel.contains(id);
    let mut placed: Vec<Rect> = all
        .iter()
        .filter(|(id, _)| !movable(id))
        .map(|x| x.1)
        .collect();
    let mut order: Vec<(ElementId, Rect)> =
        all.iter().filter(|(id, _)| movable(id)).copied().collect();
    order.sort_by(|a, b| {
        a.1.y
            .total_cmp(&b.1.y)
            .then(a.1.x.total_cmp(&b.1.x))
            .then(a.0.cmp(&b.0))
    });
    let up = |v: f32| {
        if opts.grid > 0.0 {
            (v / opts.grid).ceil() * opts.grid
        } else {
            v.ceil()
        }
    };
    let mut moves: Vec<(ElementId, f32, f32)> = Vec::new();
    for (id, orig) in order {
        let mut r = Rect::new(
            snap(orig.x, opts.grid),
            snap(orig.y, opts.grid),
            orig.w,
            orig.h,
        );
        for _ in 0..10_000 {
            let Some(o) = placed
                .iter()
                .find(|o| o.inflate(margin / 2.0).intersects(&r.inflate(margin / 2.0)))
            else {
                break;
            };
            let (oc, rc) = (o.center(), orig.center());
            let rx = (rc.x - oc.x) / (o.w + r.w).max(1.0);
            let ry = (rc.y - oc.y) / (o.h + r.h).max(1.0);
            if rx > ry {
                r.x = up(o.right() + margin);
            } else {
                r.y = up(o.bottom() + margin);
            }
        }
        placed.push(r);
        if r.x != orig.x || r.y != orig.y {
            moves.push((id, r.x - orig.x, r.y - orig.y));
        }
    }
    for (id, dx, dy) in moves {
        layout::move_elements(d, &[id], dx, dy);
    }
}
