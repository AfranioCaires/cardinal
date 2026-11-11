//! Layout for logical models.
//!
//! [`layout_logical`] builds a graph with one vertex per table and an edge from each referenced table to the table holding the foreign key, then adds edges for plain relationship lines not already covered by a foreign key. The graph goes through [`crate::sugiyama`]. Two refinements follow:
//!
//! * Tables that have exactly one neighbor and share a hub with other tables are placed beside the hub instead of in a layer of their own (`side_by_side`), which keeps wide, shallow schemas from becoming tall columns.
//! * Results with 12 or more nodes and an extreme aspect ratio are repacked into rows with a screen-like aspect ratio ([`fit_screen`]).

use std::collections::{HashMap, HashSet};

use cardinal_core::geom::Point;
use cardinal_core::model::*;

use crate::*;

/// Arranges every table and other node of a logical diagram into layers following foreign keys, then resets all lines.
pub fn layout_logical(d: &mut Diagram, opts: &LayoutOptions) {
    let old_mid = line_mids(d);
    let nodes: Vec<ElementId> = d
        .elements
        .iter()
        .filter(|e| is_node(e))
        .map(|e| e.id)
        .collect();
    let index: HashMap<ElementId, usize> =
        nodes.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    let sizes: Vec<(f32, f32)> = nodes
        .iter()
        .map(|id| d.get(*id).map(node_size).unwrap_or((1.0, 1.0)))
        .collect();
    let mut edges: Vec<(usize, usize)> = Vec::new();
    let mut covered: HashSet<(usize, usize)> = HashSet::new();
    for e in &d.elements {
        let Some(t) = e.table() else { continue };
        let Some(&ci) = index.get(&e.id) else {
            continue;
        };
        for c in t
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            if let Some(&pi) = c.references.and_then(|r| index.get(&r)) {
                edges.push((pi, ci));
                covered.insert((pi, ci));
                covered.insert((ci, pi));
            }
        }
    }
    for e in &d.elements {
        let Some(l) = e.line() else { continue };
        if let (Some(&a), Some(&b)) = (
            l.a.element.and_then(|x| index.get(&x)),
            l.b.element.and_then(|x| index.get(&x)),
        ) {
            if !covered.contains(&(a, b)) {
                edges.push((a, b));
                covered.insert((a, b));
                covered.insert((b, a));
            }
        }
    }
    let p = sugiyama::Params {
        h_gap: opts.h_gap,
        v_gap: opts.v_gap,
        comp_gap: opts.h_gap * 2.0,
        align_top: true,
        horizontal: opts.horizontal,
    };
    let pts = side_by_side(&sizes, &edges, opts, |s, a, e| {
        fit_screen(sugiyama::layout_anchored(s, a, e, &p), s, opts)
    });
    for (i, id) in nodes.iter().enumerate() {
        let w = sizes[i].0;
        let at = Point::new(
            snap(pts[i].x + opts.margin + w / 2.0, opts.grid) - w / 2.0,
            snap(pts[i].y + opts.margin + sizes[i].1 / 2.0, opts.grid) - sizes[i].1 / 2.0,
        );
        place(d, *id, at);
        if let Some(e) = d.get_mut(*id) {
            if e.table().is_some() {
                e.bounds.w = sizes[i].0;
                e.bounds.h = sizes[i].1;
            }
        }
    }
    reset_lines(d, opts, &old_mid);
}

fn side_by_side(
    sizes: &[(f32, f32)],
    edges: &[(usize, usize)],
    opts: &LayoutOptions,
    layout: impl Fn(&[(f32, f32)], &[f32], &[(usize, usize)]) -> Vec<Point>,
) -> Vec<Point> {
    // Worked out as if layers ran top to bottom, so with horizontal layers every size and point is transposed
    // on the way in and out and side tables land above and below their hub.
    let flip = opts.horizontal;
    let t = |s: (f32, f32)| [s, (s.1, s.0)][flip as usize];
    let tp = |p: Point| [p, Point::new(p.y, p.x)][flip as usize];
    let finals = sizes;
    let local: Vec<(f32, f32)> = sizes.iter().map(|s| t(*s)).collect();
    let sizes = &local[..];
    let n = sizes.len();
    let mut nb: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b) in edges {
        if a != b && a < n && b < n {
            if !nb[a].contains(&b) {
                nb[a].push(b);
            }
            if !nb[b].contains(&a) {
                nb[b].push(a);
            }
        }
    }
    let mut sides: Vec<(Option<usize>, Option<usize>)> = vec![(None, None); n];
    let mut is_side = vec![false; n];
    let child = |h: usize, v: usize| edges.contains(&(h, v));
    for v in 0..n {
        let [h] = nb[v][..] else { continue };
        if nb[h].len() < 2 || is_side[h] {
            continue;
        }
        let stays = nb[h]
            .iter()
            .any(|&o| o != v && !is_side[o] && child(h, o) == child(h, v));
        if !stays {
            continue;
        }
        match sides[h] {
            (None, _) => sides[h].0 = Some(v),
            (_, None) => sides[h].1 = Some(v),
            _ => continue,
        }
        is_side[v] = true;
    }
    if !is_side.iter().any(|s| *s) {
        let anchors: Vec<f32> = sizes.iter().map(|s| s.0 / 2.0).collect();
        return layout(finals, &anchors, edges);
    }
    let gap = opts.h_gap.max(CORRIDOR) + 20.0;
    let keep: Vec<usize> = (0..n).filter(|&v| !is_side[v]).collect();
    let mut index = vec![usize::MAX; n];
    for (i, &v) in keep.iter().enumerate() {
        index[v] = i;
    }
    let block = |v: usize| {
        let (r, l) = sides[v];
        let lw = l.map(|l| sizes[l].0 + gap).unwrap_or(0.0);
        let rw = r.map(|r| sizes[r].0 + gap).unwrap_or(0.0);
        let h = [Some(v), r, l]
            .into_iter()
            .flatten()
            .map(|x| sizes[x].1)
            .fold(0.0, f32::max);
        (lw, (lw + sizes[v].0 + rw, h))
    };
    let bsizes: Vec<(f32, f32)> = keep.iter().map(|&v| block(v).1).collect();
    let bedges: Vec<(usize, usize)> = edges
        .iter()
        .filter(|(a, b)| index[*a] != usize::MAX && index[*b] != usize::MAX)
        .map(|&(a, b)| (index[a], index[b]))
        .collect();
    let anchors: Vec<f32> = keep
        .iter()
        .map(|&v| block(v).0 + sizes[v].0 / 2.0)
        .collect();
    let bfinal: Vec<(f32, f32)> = bsizes.iter().map(|s| t(*s)).collect();
    let bpts: Vec<Point> = layout(&bfinal, &anchors, &bedges)
        .into_iter()
        .map(tp)
        .collect();
    let mut out = vec![Point::new(0.0, 0.0); n];
    for (i, &v) in keep.iter().enumerate() {
        let (lw, (_, bh)) = block(v);
        let at = bpts[i];
        let y = |x: usize| at.y + (bh - sizes[x].1) / 2.0;
        out[v] = Point::new(at.x + lw, y(v));
        let (r, l) = sides[v];
        if let Some(l) = l {
            out[l] = Point::new(at.x, y(l));
        }
        if let Some(r) = r {
            out[r] = Point::new(at.x + lw + sizes[v].0 + gap, y(r));
        }
    }
    out.into_iter().map(tp).collect()
}

const SCREEN_ASPECT: f32 = 1.6;
const CORRIDOR: f32 = 100.0;

/// Repacks `pts` into rows when the layout's overall aspect ratio is far from a screen's, using `sizes` as node dimensions.
///
/// Layouts with fewer than 12 nodes, or an aspect ratio already between 0.53 and 4, are returned unchanged. Repacking keeps the vertical reading order of the input.
pub(crate) fn fit_screen(
    pts: Vec<Point>,
    sizes: &[(f32, f32)],
    opts: &LayoutOptions,
) -> Vec<Point> {
    if pts.len() < 12 {
        return pts;
    }
    let right = pts
        .iter()
        .zip(sizes)
        .map(|(p, s)| p.x + s.0)
        .fold(0.0, f32::max);
    let bottom = pts
        .iter()
        .zip(sizes)
        .map(|(p, s)| p.y + s.1)
        .fold(0.0, f32::max);
    let aspect = right / bottom.max(1.0);
    if (SCREEN_ASPECT / 3.0..=SCREEN_ASPECT * 2.5).contains(&aspect) {
        return pts;
    }
    let mut order: Vec<usize> = (0..pts.len()).collect();
    order.sort_by(|&a, &b| {
        (pts[a].y, pts[a].x)
            .partial_cmp(&(pts[b].y, pts[b].x))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    shelf_pack(
        sizes,
        &order,
        opts.h_gap.max(CORRIDOR),
        opts.v_gap.max(CORRIDOR),
    )
}

fn shelf_pack(sizes: &[(f32, f32)], order: &[usize], gap_x: f32, gap_y: f32) -> Vec<Point> {
    let area: f32 = sizes.iter().map(|(w, h)| (w + gap_x) * (h + gap_y)).sum();
    let widest = sizes.iter().map(|s| s.0).fold(0.0, f32::max);
    let row_w = (area * SCREEN_ASPECT).sqrt().max(widest);
    let mut out = vec![Point::new(0.0, 0.0); sizes.len()];
    let (mut x, mut y, mut row_h) = (0.0_f32, 0.0_f32, 0.0_f32);
    for &i in order {
        let (w, h) = sizes[i];
        if x > 0.0 && x + w > row_w {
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
