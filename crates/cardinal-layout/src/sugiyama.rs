//! Layered graph drawing (Sugiyama, Tagawa and Toda).
//!
//! [`layout_anchored`] takes node sizes and directed edges and returns top-left positions. It splits the graph into connected components, lays each out with `layout_component`, then packs the components into rows. For one component the pipeline is:
//!
//! 1. `graph::acyclic` reverses the edges that close cycles, and `graph::layering` assigns each node to a layer (longest path, with sources pulled toward their successors).
//! 2. Edges spanning several layers get dummy nodes, one per layer crossed.
//! 3. `ordering::order_layers` reduces crossings with the barycenter heuristic and adjacent swaps.
//! 4. Horizontal coordinates come from alternating barycenter passes solved with isotonic regression (`regression`), followed by `straightening` to align edges that can be made vertical.
//!
//! The engine is independent of the diagram model, so callers map elements to indexes themselves.
//!
//! Sugiyama, Tagawa and Toda, IEEE Trans. SMC 11(2), 1981, doi:10.1109/TSMC.1981.4308636.

use cardinal_core::geom::Point;

/// Spacing and alignment for [`layout`] and [`layout_anchored`], in diagram units.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    /// Minimum gap between two real nodes in the same layer. Gaps next to edge dummies are half as large.
    pub h_gap: f32,
    /// Gap between layers.
    pub v_gap: f32,
    /// Gap between connected components when they are packed.
    pub comp_gap: f32,
    /// When true, nodes of a layer share a top edge. Otherwise they are centered vertically in the layer.
    pub align_top: bool,
    /// When true, layers run left to right: `v_gap` separates columns, `h_gap` stacks the nodes of a column, and
    /// anchors are vertical offsets. Components are still packed in rows.
    pub horizontal: bool,
    /// When true, the layers run backwards, bottom to top (right to left when `horizontal`), so every edge points
    /// up (or left) instead.
    pub reversed: bool,
}

/// The layer of each of `count` nodes joined by `edges`, the first being `0`. Out-of-range indexes are ignored.
pub(crate) fn ranks(count: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    let edges: Vec<(usize, usize)> = edges
        .iter()
        .copied()
        .filter(|(a, b)| *a < count && *b < count)
        .collect();
    layering(count, &acyclic(count, &edges))
}

/// Lays out nodes whose edges attach at their horizontal center. See [`layout_anchored`].
pub fn layout(sizes: &[(f32, f32)], edges: &[(usize, usize)], params: &Params) -> Vec<Point> {
    let anchors: Vec<f32> = sizes.iter().map(|s| s.0 / 2.0).collect();
    layout_anchored(sizes, &anchors, edges, params)
}

/// Returns the top-left position of each node, in the same order as `sizes`.
///
/// `anchors[i]` is the offset inside node `i`, across the direction of flow, at which edges attach; the layered alignment lines anchors up, not centers. `edges` are `(from, to)` pairs, with `from` placed in an earlier layer. Out-of-range indexes are ignored. Components are sorted by size, largest first, and wrapped into rows about 1.6 times as wide as tall.
pub fn layout_anchored(
    sizes: &[(f32, f32)],
    anchors: &[f32],
    edges: &[(usize, usize)],
    params: &Params,
) -> Vec<Point> {
    let count = sizes.len();
    let mut out = vec![Point::default(); count];
    if count == 0 {
        return out;
    }
    let mut parent: Vec<usize> = (0..count).collect();
    fn find(parents: &mut [usize], mut x: usize) -> usize {
        while parents[x] != x {
            parents[x] = parents[parents[x]];
            x = parents[x];
        }
        x
    }
    for &(from, to) in edges {
        if from < count && to < count {
            let (ra, rb) = (find(&mut parent, from), find(&mut parent, to));
            if ra != rb {
                let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
                parent[hi] = lo;
            }
        }
    }
    let mut comps: Vec<Vec<usize>> = Vec::new();
    let mut comp_of_root: Vec<Option<usize>> = vec![None; count];
    for v in 0..count {
        let root = find(&mut parent, v);
        if let Some(slot) = comp_of_root[root] {
            comps[slot].push(v);
            continue;
        }
        comp_of_root[root] = Some(comps.len());
        comps.push(vec![v]);
    }
    comps.sort_by(|a, b| b.len().cmp(&a.len()).then(a[0].cmp(&b[0])));

    let mut placed: Vec<(Vec<usize>, Vec<Point>, f32, f32)> = Vec::new();
    for comp in comps {
        let mut local = vec![usize::MAX; count];
        for (i, &v) in comp.iter().enumerate() {
            local[v] = i;
        }
        let flip = |s: (f32, f32)| [s, (s.1, s.0)][params.horizontal as usize];
        let csizes: Vec<(f32, f32)> = comp.iter().map(|&v| flip(sizes[v])).collect();
        let canchors: Vec<f32> = comp.iter().map(|&v| anchors[v]).collect();
        let cedges: Vec<(usize, usize)> = edges
            .iter()
            .filter(|(a, b)| {
                *a < count && *b < count && local[*a] != usize::MAX && local[*b] != usize::MAX
            })
            .map(|&(a, b)| (local[a], local[b]))
            .collect();
        let (pts, w, h) = layout_component(&csizes, &canchors, &cedges, params);
        let pts: Vec<Point> = pts
            .into_iter()
            .zip(&csizes)
            .map(|(q, size)| {
                if params.reversed {
                    Point::new(q.x, h - q.y - size.1)
                } else {
                    q
                }
            })
            .map(|q| [q, Point::new(q.y, q.x)][params.horizontal as usize])
            .collect();
        let (w, h) = flip((w, h));
        placed.push((comp, pts, w, h));
    }

    let total_area: f32 = placed
        .iter()
        .map(|c| (c.2 + params.comp_gap) * (c.3 + params.comp_gap))
        .sum();
    let widest = placed.iter().map(|c| c.2).fold(0.0f32, f32::max);
    let limit = widest.max(total_area.sqrt() * crate::SCREEN_ASPECT);
    let boxes: Vec<(f32, f32)> = placed.iter().map(|c| (c.2, c.3)).collect();
    let corners = crate::pack_rows(
        &boxes,
        0..boxes.len(),
        limit,
        params.comp_gap,
        params.comp_gap,
    );
    for ((comp, pts, _, _), at) in placed.into_iter().zip(corners) {
        for (i, &v) in comp.iter().enumerate() {
            out[v] = Point::new(pts[i].x + at.x, pts[i].y + at.y);
        }
    }
    out
}

mod component;
mod graph;
mod ordering;
mod regression;
mod straightening;

use component::*;
use graph::*;
use ordering::*;
use regression::*;
use straightening::*;

#[cfg(test)]
mod tests;
