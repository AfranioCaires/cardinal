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
    let n = sizes.len();
    if n == 1 {
        return (vec![Point::default()], sizes[0].0, sizes[0].1);
    }
    let dag = acyclic(n, edges);
    let layer = layering(n, &dag);

    let mut nodes: Vec<VNode> = (0..n)
        .map(|v| VNode {
            l: anchors[v],
            r: sizes[v].0 - anchors[v],
            h: sizes[v].1,
            real: true,
            layer: layer[v],
        })
        .collect();
    let mut vedges: Vec<(usize, usize)> = Vec::new();
    for &(u, v) in &dag {
        let mut prev = u;
        for l in layer[u] + 1..layer[v] {
            nodes.push(VNode {
                l: 0.0,
                r: 0.0,
                h: 0.0,
                real: false,
                layer: l,
            });
            let d = nodes.len() - 1;
            vedges.push((prev, d));
            prev = d;
        }
        vedges.push((prev, v));
    }
    let m = nodes.len();
    let mut preds = vec![Vec::new(); m];
    let mut succs = vec![Vec::new(); m];
    for &(u, v) in &vedges {
        succs[u].push(v);
        preds[v].push(u);
    }
    let nl = nodes.iter().map(|x| x.layer).max().unwrap_or(0) + 1;
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); nl];
    for (i, nd) in nodes.iter().enumerate() {
        layers[nd.layer].push(i);
    }

    order_layers(&mut layers, &preds, &succs, m);

    let sep = |a: &VNode, b: &VNode| {
        a.r + b.l
            + if a.real && b.real {
                params.h_gap
            } else {
                params.h_gap / 2.0
            }
    };
    let mut x = vec![0.0f32; m];
    for l in &layers {
        let mut cx = 0.0;
        for (i, &v) in l.iter().enumerate() {
            if i > 0 {
                cx += sep(&nodes[l[i - 1]], &nodes[v]);
            }
            x[v] = cx;
        }
    }
    for it in 0..12 {
        let order: Vec<usize> = if it % 2 == 0 {
            (0..nl).collect()
        } else {
            (0..nl).rev().collect()
        };
        for li in order {
            let l = &layers[li];
            if l.is_empty() {
                continue;
            }
            let sweep_preds = (it < 8).then_some(it % 2 == 0);
            let desired: Vec<f32> = l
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
            let weights: Vec<f32> = l
                .iter()
                .map(|&v| if nodes[v].real { 1.0 } else { 3.0 })
                .collect();
            let mut offs = vec![0.0f32; l.len()];
            for i in 1..l.len() {
                offs[i] = offs[i - 1] + sep(&nodes[l[i - 1]], &nodes[l[i]]);
            }
            let z: Vec<f32> = desired.iter().zip(&offs).map(|(d, o)| d - o).collect();
            let y = isotonic(&z, &weights);
            for (i, &v) in l.iter().enumerate() {
                x[v] = y[i] + offs[i];
            }
        }
    }
    straighten(&layers, &preds, &succs, &mut x, &sep, &nodes);
    let min_left = (0..m)
        .filter(|&v| nodes[v].real)
        .map(|v| x[v] - nodes[v].l)
        .fold(f32::INFINITY, f32::min);
    let max_right = (0..m)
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
    for l in 1..nl {
        tops[l] = tops[l - 1]
            + layer_h[l - 1]
            + if layer_h[l - 1] > 0.0 {
                params.v_gap
            } else {
                params.v_gap / 2.0
            };
    }
    let pts: Vec<Point> = (0..n)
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
