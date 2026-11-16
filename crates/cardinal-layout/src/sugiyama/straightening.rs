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
    let column = |x: &[f32], start: usize| {
        let mut seen = vec![start];
        let mut i = 0;
        while i < seen.len() {
            let node = seen[i];
            for &neighbor in preds[node].iter().chain(&succs[node]) {
                if same(x[neighbor], x[node]) && !seen.contains(&neighbor) {
                    seen.push(neighbor);
                }
            }
            i += 1;
        }
        seen
    };
    let settle = |positions: &mut [f32], moved: &[usize]| {
        for row in layers {
            for j in 1..row.len() {
                let min = positions[row[j - 1]] + sep(&nodes[row[j - 1]], &nodes[row[j]]);
                if !moved.contains(&row[j]) || positions[row[j]] < min {
                    positions[row[j]] = positions[row[j]].max(min);
                }
            }
            for j in (0..row.len().saturating_sub(1)).rev() {
                let max = positions[row[j + 1]] - sep(&nodes[row[j]], &nodes[row[j + 1]]);
                if !moved.contains(&row[j]) {
                    positions[row[j]] = positions[row[j]].min(max);
                }
            }
            for j in 1..row.len() {
                let min = positions[row[j - 1]] + sep(&nodes[row[j - 1]], &nodes[row[j]]);
                positions[row[j]] = positions[row[j]].max(min);
            }
        }
    };
    let mut score = straight(x);
    for _ in 0..8 {
        let mut moved_any = false;
        for row in layers {
            for &node in row {
                let mut cands: Vec<f32> = preds[node]
                    .iter()
                    .chain(&succs[node])
                    .map(|&u| x[u])
                    .filter(|&c| !same(c, x[node]))
                    .collect();
                cands.sort_by(f32::total_cmp);
                cands.dedup_by(|a, b| same(*a, *b));
                if cands.is_empty() {
                    continue;
                }
                let col = column(x, node);
                let mut best: Option<(usize, f32, Vec<f32>)> = None;
                for candidate in cands {
                    let dx = candidate - x[node];
                    let mut trial = x.clone();
                    for &member in &col {
                        trial[member] += dx;
                    }
                    settle(&mut trial, &col);
                    let straight_edges = straight(&trial);
                    let shift: f32 = trial.iter().zip(x.iter()).map(|(a, b)| (a - b).abs()).sum();
                    let better = match &best {
                        None => straight_edges > score,
                        Some((bk, bs, _)) => {
                            straight_edges > *bk || (straight_edges == *bk && shift < *bs)
                        }
                    };
                    if better {
                        best = Some((straight_edges, shift, trial));
                    }
                }
                if let Some((best_score, _, best_positions)) = best {
                    *x = best_positions;
                    score = best_score;
                    moved_any = true;
                }
            }
        }
        if !moved_any {
            break;
        }
    }
}
