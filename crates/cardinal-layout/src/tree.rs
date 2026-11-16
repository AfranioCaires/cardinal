use std::collections::{HashMap, HashSet};

use cardinal_core::geom::Point;
use cardinal_core::model::*;

use crate::*;

/// Arranges the nodes of `diagram` as tidy trees that follow its lines from parent (end `a`) to child (end `b`).
///
/// Each level gets its own column, or its own row when the diagram's [`cardinal_core::extra::TREE_DIRECTION`] is `down`; children keep their current order
/// and sit side by side, and every parent is centered on its children. Nodes without a parent each start a tree,
/// placed one after another. The drawing keeps its top-left corner, and lines are reset afterwards.
pub(crate) fn layout_tree(diagram: &mut Diagram) {
    let horizontal = !cardinal_core::extra::tree_down(&diagram.extra);
    let nodes: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| is_node(e))
        .map(|e| e.id)
        .collect();
    let Some(origin) = nodes
        .iter()
        .filter_map(|id| diagram.get(*id))
        .map(|e| Point::new(e.bounds.x, e.bounds.y))
        .reduce(|a, b| Point::new(a.x.min(b.x), a.y.min(b.y)))
    else {
        return;
    };
    let tree = Tree::of(diagram, &nodes, horizontal);
    let gaps = Gaps {
        sibling: [H_GAP, H_GAP / 2.0][horizontal as usize],
        level: V_GAP,
    };
    let mut at: HashMap<ElementId, Point> = HashMap::new();
    tree.place(&gaps, &mut at);
    let min = at
        .values()
        .copied()
        .reduce(|a, b| Point::new(a.x.min(b.x), a.y.min(b.y)))
        .unwrap_or(origin);
    for (id, point) in at {
        let x = snap(origin.x, GRID) + snap(point.x - min.x, GRID);
        let y = snap(origin.y, GRID) + snap(point.y - min.y, GRID);
        place(diagram, id, Point::new(x, y));
    }
    reset_lines(diagram);
}

/// Spaces between trees' nodes.
struct Gaps {
    /// Between neighbors on the same level.
    sibling: f32,
    /// Between one level and the next.
    level: f32,
}

/// The parent and children of every node, and node sizes along the two axes of the layout.
struct Tree {
    roots: Vec<ElementId>,
    children: HashMap<ElementId, Vec<ElementId>>,
    /// Size across the levels (breadth) and along them (depth) of each node.
    size: HashMap<ElementId, (f32, f32)>,
    horizontal: bool,
}

impl Tree {
    /// The forest drawn by the lines between `nodes` of `diagram`. A node keeps the first parent found; lines that
    /// would close a cycle are ignored. Siblings and roots are ordered by where they are now along the breadth axis.
    fn of(diagram: &Diagram, nodes: &[ElementId], horizontal: bool) -> Tree {
        let set: HashSet<ElementId> = nodes.iter().copied().collect();
        let mut parent: HashMap<ElementId, ElementId> = HashMap::new();
        for line in diagram.elements.iter().filter_map(|e| e.line()) {
            let (Some(source), Some(target)) = (line.a.element, line.line_end.element) else {
                continue;
            };
            let known = set.contains(&source) && set.contains(&target) && source != target;
            if known && !parent.contains_key(&target) && !ancestor(&parent, target, source) {
                parent.insert(target, source);
            }
        }
        let key = |id: &ElementId| {
            let point = diagram
                .get(*id)
                .map(|e| e.bounds.center())
                .unwrap_or_default();
            ([point.x, point.y][horizontal as usize], *id)
        };
        let order = |v: &mut Vec<ElementId>| {
            v.sort_by(|a, b| {
                let (ka, kb) = (key(a), key(b));
                ka.0.total_cmp(&kb.0).then(ka.1.cmp(&kb.1))
            })
        };
        let mut children: HashMap<ElementId, Vec<ElementId>> = HashMap::new();
        for (child, element_id) in &parent {
            children.entry(*element_id).or_default().push(*child);
        }
        children.values_mut().for_each(order);
        let mut roots: Vec<ElementId> = nodes
            .iter()
            .copied()
            .filter(|id| !parent.contains_key(id))
            .collect();
        order(&mut roots);
        let size = nodes
            .iter()
            .map(|id| {
                let (w, h) = diagram.get(*id).map(node_size).unwrap_or((1.0, 1.0));
                (*id, [(w, h), (h, w)][horizontal as usize])
            })
            .collect();
        Tree {
            roots,
            children,
            size,
            horizontal,
        }
    }

    fn kids(&self, id: ElementId) -> &[ElementId] {
        self.children.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Breadth of the subtree under `id`.
    fn span(&self, id: ElementId, gaps: &Gaps, memo: &mut HashMap<ElementId, f32>) -> f32 {
        if let Some(breadth) = memo.get(&id) {
            return *breadth;
        }
        let kids = self.kids(id);
        let below: f32 = kids.iter().map(|k| self.span(*k, gaps, memo)).sum::<f32>()
            + gaps.sibling * kids.len().saturating_sub(1) as f32;
        let breadth = below.max(self.size[&id].0);
        memo.insert(id, breadth);
        breadth
    }

    /// The top-left corner of every node, in layout units with the first root's subtree starting at zero.
    fn place(&self, gaps: &Gaps, at: &mut HashMap<ElementId, Point>) {
        let mut memo = HashMap::new();
        let mut depth_of: HashMap<ElementId, usize> = HashMap::new();
        let mut levels: Vec<f32> = Vec::new();
        let mut stack: Vec<(ElementId, usize)> = self.roots.iter().map(|r| (*r, 0)).collect();
        while let Some((id, depth)) = stack.pop() {
            if depth_of.insert(id, depth).is_some() {
                continue;
            }
            if levels.len() <= depth {
                levels.resize(depth + 1, 0.0);
            }
            levels[depth] = levels[depth].max(self.size[&id].1);
            stack.extend(self.kids(id).iter().map(|k| (*k, depth + 1)));
        }
        let mut level_at = Vec::with_capacity(levels.len());
        let mut acc = 0.0;
        for height in &levels {
            level_at.push(acc);
            acc += height + gaps.level;
        }
        let mut centers: HashMap<ElementId, f32> = HashMap::new();
        let mut start = 0.0;
        for root in &self.roots {
            self.center(*root, start, gaps, &mut memo, &mut centers);
            start += self.span(*root, gaps, &mut memo) + gaps.sibling * 2.0;
        }
        for (id, center) in centers {
            let (breadth, _) = self.size[&id];
            let along = center - breadth / 2.0;
            let across = level_at[depth_of[&id]];
            let point =
                [Point::new(along, across), Point::new(across, along)][self.horizontal as usize];
            at.insert(id, point);
        }
    }

    /// Records the breadth-axis center of `id` and its subtree laid out from `start`, and returns it.
    fn center(
        &self,
        id: ElementId,
        start: f32,
        gaps: &Gaps,
        memo: &mut HashMap<ElementId, f32>,
        centers: &mut HashMap<ElementId, f32>,
    ) -> f32 {
        let span = self.span(id, gaps, memo);
        let kids = self.kids(id);
        let below: f32 = kids.iter().map(|k| self.span(*k, gaps, memo)).sum::<f32>()
            + gaps.sibling * kids.len().saturating_sub(1) as f32;
        let mut at = start + (span - below) / 2.0;
        let mut ends = (None, 0.0);
        for k in kids {
            let child_center = self.center(*k, at, gaps, memo, centers);
            ends = (ends.0.or(Some(child_center)), child_center);
            at += self.span(*k, gaps, memo) + gaps.sibling;
        }
        let center = ends
            .0
            .map_or(start + span / 2.0, |first| (first + ends.1) / 2.0);
        centers.insert(id, center);
        center
    }
}

/// Whether `candidate` is `node` or one of its ancestors under `parent`.
fn ancestor(parent: &HashMap<ElementId, ElementId>, candidate: ElementId, node: ElementId) -> bool {
    let mut at = Some(node);
    while let Some(current) = at {
        if current == candidate {
            return true;
        }
        at = parent.get(&current).copied();
    }
    false
}
