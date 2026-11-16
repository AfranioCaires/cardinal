use std::collections::HashMap;

use cardinal_core::extra::folded;
use cardinal_core::geom::Point;
use cardinal_core::mind;
use cardinal_core::model::*;

use crate::*;

/// Horizontal space between a topic and its children.
const LEVEL_GAP: f32 = 60.0;
/// Vertical space between neighboring branches.
const SIBLING_GAP: f32 = 14.0;

/// Lays out the mind maps of `diagram` around their central topics, which stay where they are, and colors their
/// branches.
///
/// Main branches keep the side of the central topic they are on, unless the diagram's [`cardinal_core::extra::MIND_LAYOUT`] is
/// `right`, which grows them all to the right. Children stack top to bottom in their current order, each
/// parent centered on its children, every level one gap further out. Folded branches are left alone.
pub(crate) fn layout_mind(diagram: &mut Diagram) {
    let mut parent = mind::parents(diagram);
    parent.retain(|c, _| diagram.get(*c).is_some_and(|e| !folded(&e.extra)));
    let only_right = cardinal_core::extra::mind_right(&diagram.extra);
    let roots: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| mind::is_topic(e) && !parent.contains_key(&e.id) && !folded(&e.extra))
        .map(|e| e.id)
        .collect();
    let size: HashMap<ElementId, (f32, f32)> = diagram
        .elements
        .iter()
        .filter(|e| mind::is_topic(e))
        .map(|e| (e.id, node_size(e)))
        .collect();
    let mut at: HashMap<ElementId, Point> = HashMap::new();
    for root in roots {
        let Some(rb) = diagram.get(root).map(|e| e.bounds) else {
            continue;
        };
        let rc = rb.center();
        let (right, left): (Vec<ElementId>, Vec<ElementId>) =
            mind::children(diagram, &parent, root)
                .into_iter()
                .partition(|c| {
                    only_right || diagram.get(*c).is_some_and(|e| e.bounds.center().x >= rc.x)
                });
        for (side, dir) in [(right, 1.0f32), (left, -1.0)] {
            let layout = Side {
                diagram,
                parent: &parent,
                size: &size,
                dir,
            };
            let mut memo = HashMap::new();
            let total: f32 = side.iter().map(|c| layout.span(*c, &mut memo)).sum::<f32>()
                + SIBLING_GAP * side.len().saturating_sub(1) as f32;
            let edge = rc.x + dir * rb.w / 2.0;
            let mut top = rc.y - total / 2.0;
            for child in side {
                layout.place(child, edge, top, &mut memo, &mut at);
                top += memo[&child] + SIBLING_GAP;
            }
        }
    }
    for (id, point) in at {
        place(
            diagram,
            id,
            Point::new(snap(point.x, GRID / 2.0), snap(point.y, GRID / 2.0)),
        );
    }
    mind::paint_branches(diagram);
    reset_lines(diagram);
}

/// One side of a central topic: its branches grow along `dir`, `1` to the right and `-1` to the left.
struct Side<'a> {
    diagram: &'a Diagram,
    parent: &'a HashMap<ElementId, ElementId>,
    size: &'a HashMap<ElementId, (f32, f32)>,
    dir: f32,
}

impl Side<'_> {
    /// Height of the branch under `id`.
    fn span(&self, id: ElementId, memo: &mut HashMap<ElementId, f32>) -> f32 {
        if let Some(height) = memo.get(&id) {
            return *height;
        }
        let kids = mind::children(self.diagram, self.parent, id);
        let below: f32 = kids.iter().map(|k| self.span(*k, memo)).sum::<f32>()
            + SIBLING_GAP * kids.len().saturating_sub(1) as f32;
        let height = below.max(self.size[&id].1);
        memo.insert(id, height);
        height
    }

    /// Records the top-left corner of `id` and its branch, which hangs from `edge` (the outer side of its parent)
    /// and starts at height `top`.
    fn place(
        &self,
        id: ElementId,
        edge: f32,
        top: f32,
        memo: &mut HashMap<ElementId, f32>,
        at: &mut HashMap<ElementId, Point>,
    ) {
        let (w, h) = self.size[&id];
        let span = self.span(id, memo);
        let x = [edge + LEVEL_GAP, edge - LEVEL_GAP - w][(self.dir < 0.0) as usize];
        at.insert(id, Point::new(x, top + (span - h) / 2.0));
        let kids = mind::children(self.diagram, self.parent, id);
        let below: f32 = kids.iter().map(|k| self.span(*k, memo)).sum::<f32>()
            + SIBLING_GAP * kids.len().saturating_sub(1) as f32;
        let outer = [x + w, x][(self.dir < 0.0) as usize];
        let mut y = top + (span - below) / 2.0;
        for k in kids {
            self.place(k, outer, y, memo, at);
            y += memo[&k] + SIBLING_GAP;
        }
    }
}
