//! Post-pass that aligns edges vertically where it can.

use super::*;

/// Shifts whole columns of vertically aligned nodes onto the x of a neighbor, pushing others aside to keep `sep` between layer mates, whenever that increases the number of exactly vertical edges. Runs at most eight rounds.
///
/// Terminates: every accepted move strictly increases the number of straight edges.
pub(super) fn straighten(
    layers: &[Vec<usize>],
    preds: &[Vec<usize>],
    succs: &[Vec<usize>],
    x: &mut Vec<f32>,
    sep: &dyn Fn(&VNode, &VNode) -> f32,
    nodes: &[VNode],
) {
    let same = |a: f32, b: f32| (a - b).abs() < 0.5;
    let straight = |x: &[f32]| {
        succs
            .iter()
            .enumerate()
            .flat_map(|(u, vs)| vs.iter().map(move |&v| (u, v)))
            .filter(|&(u, v)| same(x[u], x[v]))
            .count()
    };
    let column = |x: &[f32], v: usize| {
        let mut seen = vec![v];
        let mut i = 0;
        while i < seen.len() {
            let u = seen[i];
            for &w in preds[u].iter().chain(&succs[u]) {
                if same(x[w], x[u]) && !seen.contains(&w) {
                    seen.push(w);
                }
            }
            i += 1;
        }
        seen
    };
    let settle = |t: &mut [f32], moved: &[usize]| {
        for l in layers {
            for j in 1..l.len() {
                let min = t[l[j - 1]] + sep(&nodes[l[j - 1]], &nodes[l[j]]);
                if !moved.contains(&l[j]) || t[l[j]] < min {
                    t[l[j]] = t[l[j]].max(min);
                }
            }
            for j in (0..l.len().saturating_sub(1)).rev() {
                let max = t[l[j + 1]] - sep(&nodes[l[j]], &nodes[l[j + 1]]);
                if !moved.contains(&l[j]) {
                    t[l[j]] = t[l[j]].min(max);
                }
            }
            for j in 1..l.len() {
                let min = t[l[j - 1]] + sep(&nodes[l[j - 1]], &nodes[l[j]]);
                t[l[j]] = t[l[j]].max(min);
            }
        }
    };
    let mut score = straight(x);
    for _ in 0..8 {
        let mut moved_any = false;
        for l in layers {
            for &v in l {
                let mut cands: Vec<f32> = preds[v]
                    .iter()
                    .chain(&succs[v])
                    .map(|&u| x[u])
                    .filter(|&c| !same(c, x[v]))
                    .collect();
                cands.sort_by(f32::total_cmp);
                cands.dedup_by(|a, b| same(*a, *b));
                if cands.is_empty() {
                    continue;
                }
                let col = column(x, v);
                let mut best: Option<(usize, f32, Vec<f32>)> = None;
                for c in cands {
                    let dx = c - x[v];
                    let mut t = x.clone();
                    for &u in &col {
                        t[u] += dx;
                    }
                    settle(&mut t, &col);
                    let k = straight(&t);
                    let shift: f32 = t.iter().zip(x.iter()).map(|(a, b)| (a - b).abs()).sum();
                    let better = match &best {
                        None => k > score,
                        Some((bk, bs, _)) => k > *bk || (k == *bk && shift < *bs),
                    };
                    if better {
                        best = Some((k, shift, t));
                    }
                }
                if let Some((k, _, t)) = best {
                    *x = t;
                    score = k;
                    moved_any = true;
                }
            }
        }
        if !moved_any {
            break;
        }
    }
}
