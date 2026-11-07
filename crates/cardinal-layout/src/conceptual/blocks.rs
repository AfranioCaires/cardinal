//! Blocks: a core element plus the attributes laid out around it.
//!
//! [`attr_tree`] collects the attributes reachable from an owner (composite attributes nest), and [`make_block`] assigns them to a left or right column based on their current position, balancing the two sides. [`Block::extent`] is the bounding box of the whole block relative to the core's top-left corner, which is what the layered layout treats as the node size.

use std::collections::HashSet;

use cardinal_core::edit::attribute_width;
use cardinal_core::geom::Rect;

use super::*;
use crate::node_size;

pub(super) const ROW: f32 = 20.0;
pub(super) const ATTR_H: f32 = 14.0;
// Must equal the gap cardinal_core::edit uses when it places a new attribute.
pub(super) const SIDE_GAP: f32 = 28.0;
pub(super) const INDENT: f32 = 20.0;

/// An attribute and the attributes nested under it, with its drawn width.
pub(super) struct AttrNode {
    pub(super) id: ElementId,
    pub(super) w: f32,
    pub(super) children: Vec<AttrNode>,
}

impl AttrNode {
    fn rows(&self) -> usize {
        1 + self.children.iter().map(AttrNode::rows).sum::<usize>()
    }
}

/// Collects the attributes attached to `owner`, recursively, marking them and the owner in `claimed` so no attribute is placed by two blocks.
///
/// Siblings are ordered by their current position (top to bottom, then left to right), which preserves the order the user drew.
pub(super) fn attr_tree(
    d: &Diagram,
    owner: ElementId,
    claimed: &mut HashSet<ElementId>,
) -> Vec<AttrNode> {
    claimed.insert(owner);
    let mut found: Vec<&Element> = d
        .neighbors(owner)
        .into_iter()
        .filter_map(|n| d.get(n))
        .filter(|e| {
            matches!(e.kind, ElementKind::Attribute(_))
                && e.parent.is_none()
                && !claimed.contains(&e.id)
        })
        .collect();
    found.sort_by(|a, b| {
        a.bounds
            .y
            .total_cmp(&b.bounds.y)
            .then(a.bounds.x.total_cmp(&b.bounds.x))
            .then(a.id.cmp(&b.id))
    });
    found.dedup_by_key(|e| e.id);
    for e in &found {
        claimed.insert(e.id);
    }
    found
        .into_iter()
        .map(|e| {
            let w = e.bounds.w.max(attribute_width(&e.text));
            let children = attr_tree(d, e.id, claimed);
            AttrNode {
                id: e.id,
                w,
                children,
            }
        })
        .collect()
}

/// A core element with its laid-out attributes. All rectangles are relative to the core's top-left corner.
pub(super) struct Block {
    pub(super) core: ElementId,
    pub(super) core_size: (f32, f32),
    /// Attribute id, its rectangle, and the attribute direction code (0 for right-hand, 1 for left-hand).
    pub(super) attrs: Vec<(ElementId, Rect, u8)>,
    pub(super) extent: Rect,
}

/// Appends one column of attribute rectangles to `out`, vertically centered on the core. `right` selects the side; nested attributes are indented.
pub(super) fn place_column(
    nodes: &[&AttrNode],
    right: bool,
    core: (f32, f32),
    out: &mut Vec<(ElementId, Rect, u8)>,
) {
    let rows: usize = nodes.iter().map(|n| n.rows()).sum();
    if rows == 0 {
        return;
    }
    let mut first_last = (0usize, 0usize);
    let mut row = 0usize;
    for (i, n) in nodes.iter().enumerate() {
        match i {
            0 => first_last = (row, row),
            _ => first_last.1 = row,
        }
        row += n.rows();
    }
    let span = (first_last.0 + first_last.1) as f32 * ROW / 2.0;
    let mut y = (core.1 / 2.0 - ATTR_H / 2.0 - span).round();
    fn walk(
        n: &AttrNode,
        x_anchor: f32,
        right: bool,
        y: &mut f32,
        out: &mut Vec<(ElementId, Rect, u8)>,
    ) {
        let x = if right { x_anchor } else { x_anchor - n.w };
        out.push((
            n.id,
            Rect::new(x.round(), *y, n.w, ATTR_H),
            if right { 0 } else { 1 },
        ));
        *y += ROW;
        for c in &n.children {
            let a = if right {
                x_anchor + INDENT
            } else {
                x_anchor - INDENT
            };
            walk(c, a, right, y, out);
        }
    }
    let anchor = if right { core.0 + SIDE_GAP } else { -SIDE_GAP };
    for n in nodes {
        walk(n, anchor, right, &mut y, out);
    }
}

/// Builds the block for `core`.
///
/// `left_side` forces all attributes to one side (`Some(true)` is left). Blocks with satellite relationships always put attributes on the left and the satellites on the right. Without a forced side, attributes keep their current side unless that leaves one column more than two rows taller than the other.
pub(super) fn make_block(
    d: &Diagram,
    core: &Element,
    tree: Vec<AttrNode>,
    sats: &[(ElementId, (f32, f32))],
    left_side: Option<bool>,
) -> Block {
    let size = node_size(core);
    let cx = core.bounds.center().x;
    let (mut left, mut right): (Vec<&AttrNode>, Vec<&AttrNode>) = (Vec::new(), Vec::new());
    for n in &tree {
        let on_left = d.get(n.id).is_some_and(|a| a.bounds.center().x < cx);
        if on_left {
            left.push(n);
        } else {
            right.push(n);
        }
    }
    let forced = if sats.is_empty() {
        left_side
    } else {
        Some(true)
    };
    if forced == Some(true) {
        left.append(&mut right);
    }
    if forced == Some(false) {
        right.append(&mut left);
    }
    let rows = |v: &Vec<&AttrNode>| v.iter().map(|n| n.rows()).sum::<usize>();
    while forced.is_none() && rows(&right) > rows(&left) + 2 {
        let n = right.pop().unwrap();
        left.push(n);
    }
    while forced.is_none() && rows(&left) > rows(&right) + 2 {
        let n = left.pop().unwrap();
        right.push(n);
    }
    let mut attrs = Vec::new();
    place_column(&right, true, size, &mut attrs);
    place_column(&left, false, size, &mut attrs);
    let total: f32 =
        sats.iter().map(|s| s.1 .1).sum::<f32>() + 30.0 * sats.len().saturating_sub(1) as f32;
    let mut y = (size.1 / 2.0 - total / 2.0).round();
    for (id, (w, h)) in sats {
        attrs.push((*id, Rect::new(size.0 + 70.0, y, *w, *h), 0));
        y += h + 30.0;
    }
    let extent = attrs
        .iter()
        .fold(Rect::new(0.0, 0.0, size.0, size.1), |r, a| r.union(&a.1));
    Block {
        core: core.id,
        core_size: size,
        attrs,
        extent,
    }
}
