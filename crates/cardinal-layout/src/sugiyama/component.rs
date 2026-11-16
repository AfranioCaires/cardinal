//! Layout of one connected component, the core of [`super::layout_anchored`].
//!
//! [`layout_component`] returns node positions relative to the component's top-left corner plus its width and height. Dummy nodes for long edges take part in ordering and coordinate assignment but are excluded from the reported size.

use cardinal_core::geom::Point;

use super::*;

/// A real node or a dummy waypoint of a long edge. `l` and `r` are its extents left and right of the anchor.
pub(super) struct VNode {
    l: f32,
    r: f32,
    h: f32,
    real: bool,
    layer: usize,
}

/// Lays out one component of `n` nodes. Returns the positions, the width and the height.
pub(super) fn layout_component(
    sizes: &[(f32, f32)],
    anchors: &[f32],
    edges: &[(usize, usize)],
    params: &Params,
) -> (Vec<Point>, f32, f32) {
    let count = sizes.len();
    if count == 1 {
        return (vec![Point::default()], sizes[0].0, sizes[0].1);
    }
    let dag = acyclic(count, edges);
    let layer = layering(count, &dag);

    let mut nodes: Vec<VNode> = (0..count)
        .map(|v| VNode {
            l: anchors[v],
            r: sizes[v].0 - anchors[v],
            h: sizes[v].1,
            real: true,
            layer: layer[v],
        })
        .collect();
    let mut vedges: Vec<(usize, usize)> = Vec::new();
    for &(from, to) in &dag {
        let mut prev = from;
        for rank in layer[from] + 1..layer[to] {
            nodes.push(VNode {
                l: 0.0,
                r: 0.0,
                h: 0.0,
                real: false,
                layer: rank,
            });
            let dummy = nodes.len() - 1;
            vedges.push((prev, dummy));
            prev = dummy;
        }
        vedges.push((prev, to));
    }
    let node_count = nodes.len();
    let mut preds = vec![Vec::new(); node_count];
    let mut succs = vec![Vec::new(); node_count];
    for &(from, to) in &vedges {
        succs[from].push(to);
        preds[to].push(from);
    }
    let nl = nodes.iter().map(|x| x.layer).max().unwrap_or(0) + 1;
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); nl];
    for (i, nd) in nodes.iter().enumerate() {
        layers[nd.layer].push(i);
    }

    order_layers(&mut layers, &preds, &succs, node_count);

    let sep = |left: &VNode, right: &VNode| {
        left.r
            + right.l
            + if left.real && right.real {
                params.h_gap
            } else {
                params.h_gap / 2.0
            }
    };
    let mut x = vec![0.0f32; node_count];
    for row in &layers {
        let mut cx = 0.0;
        for (i, &node) in row.iter().enumerate() {
            if i > 0 {
                cx += sep(&nodes[row[i - 1]], &nodes[node]);
            }
            x[node] = cx;
        }
    }
    for it in 0..12 {
        let order: Vec<usize> = if it % 2 == 0 {
            (0..nl).collect()
        } else {
            (0..nl).rev().collect()
        };
        for li in order {
            let row = &layers[li];
            if row.is_empty() {
                continue;
            }
            let sweep_preds = (it < 8).then_some(it % 2 == 0);
            let desired: Vec<f32> = row
                .iter()
                .map(|&v| {
                    let nb: Vec<usize> = match sweep_preds {
                        Some(true) => preds[v].clone(),
                        Some(false) => succs[v].clone(),
                        None => preds[v].iter().chain(succs[v].iter()).copied().collect(),
                    };
                    if nb.is_empty() {
                        x[v]
                    } else {
                        nb.iter().map(|&u| x[u]).sum::<f32>() / nb.len() as f32
                    }
                })
                .collect();
            let weights: Vec<f32> = row
                .iter()
                .map(|&v| if nodes[v].real { 1.0 } else { 3.0 })
                .collect();
            let mut offs = vec![0.0f32; row.len()];
            for i in 1..row.len() {
                offs[i] = offs[i - 1] + sep(&nodes[row[i - 1]], &nodes[row[i]]);
            }
            let targets: Vec<f32> = desired.iter().zip(&offs).map(|(d, o)| d - o).collect();
            let y = isotonic(&targets, &weights);
            for (i, &node) in row.iter().enumerate() {
                x[node] = y[i] + offs[i];
            }
        }
    }
    straighten(&layers, &preds, &succs, &mut x, &sep, &nodes);
    let min_left = (0..node_count)
        .filter(|&v| nodes[v].real)
        .map(|v| x[v] - nodes[v].l)
        .fold(f32::INFINITY, f32::min);
    let max_right = (0..node_count)
        .filter(|&v| nodes[v].real)
        .map(|v| x[v] + nodes[v].r)
        .fold(f32::NEG_INFINITY, f32::max);

    let layer_h: Vec<f32> = layers
        .iter()
        .map(|l| {
            l.iter()
                .filter(|&&v| nodes[v].real)
                .map(|&v| nodes[v].h)
                .fold(0.0, f32::max)
        })
        .collect();
    let mut tops = vec![0.0f32; nl];
    for i in 1..nl {
        tops[i] = tops[i - 1]
            + layer_h[i - 1]
            + if layer_h[i - 1] > 0.0 {
                params.v_gap
            } else {
                params.v_gap / 2.0
            };
    }
    let pts: Vec<Point> = (0..count)
        .map(|v| {
            let nd = &nodes[v];
            let dy = if params.align_top {
                0.0
            } else {
                (layer_h[nd.layer] - nd.h) / 2.0
            };
            Point::new(x[v] - nd.l - min_left, tops[nd.layer] + dy)
        })
        .collect();
    let height = tops[nl - 1] + layer_h[nl - 1];
    (pts, max_right - min_left, height)
}
