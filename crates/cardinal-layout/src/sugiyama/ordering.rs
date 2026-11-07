//! Crossing reduction by layer sweeps with adjacent transposition.

/// Number of edge crossings between layer `upper` and the layer below it, given the position of every node in `lower_pos`.
pub(super) fn crossings_between(
    upper: &[usize],
    lower_pos: &[usize],
    succs: &[Vec<usize>],
) -> usize {
    let mut ends: Vec<(usize, usize)> = Vec::new();
    for (i, &u) in upper.iter().enumerate() {
        for &v in &succs[u] {
            ends.push((i, lower_pos[v]));
        }
    }
    let mut c = 0;
    for a in 0..ends.len() {
        for b in a + 1..ends.len() {
            let (x, y) = (ends[a], ends[b]);
            if (x.0 < y.0 && x.1 > y.1) || (x.0 > y.0 && x.1 < y.1) {
                c += 1;
            }
        }
    }
    c
}

/// Total crossings over all adjacent layer pairs, with `m` nodes overall.
pub(super) fn total_crossings(layers: &[Vec<usize>], succs: &[Vec<usize>], m: usize) -> usize {
    let mut pos = vec![0usize; m];
    for l in layers {
        for (i, &v) in l.iter().enumerate() {
            pos[v] = i;
        }
    }
    layers
        .windows(2)
        .map(|w| crossings_between(&w[0], &pos, succs))
        .sum()
}

/// Reorders each layer in place to reduce crossings. Runs up to 24 alternating barycenter sweeps, each followed by [`transpose`], and keeps the best ordering seen.
pub(super) fn order_layers(
    layers: &mut [Vec<usize>],
    preds: &[Vec<usize>],
    succs: &[Vec<usize>],
    m: usize,
) {
    let mut pos = vec![0usize; m];
    let set_pos = |layers: &[Vec<usize>], pos: &mut Vec<usize>| {
        for l in layers {
            for (i, &v) in l.iter().enumerate() {
                pos[v] = i;
            }
        }
    };
    set_pos(layers, &mut pos);
    let mut best = layers.to_vec();
    let mut best_c = total_crossings(layers, succs, m);
    for it in 0..24 {
        if best_c == 0 {
            break;
        }
        let down = it % 2 == 0;
        let idx: Vec<usize> = if down {
            (1..layers.len()).collect()
        } else {
            (0..layers.len().saturating_sub(1)).rev().collect()
        };
        for li in idx {
            let nb = if down { preds } else { succs };
            let mut keyed: Vec<(f32, usize, usize)> = layers[li]
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let b = if nb[v].is_empty() {
                        i as f32
                    } else {
                        nb[v].iter().map(|&u| pos[u] as f32).sum::<f32>() / nb[v].len() as f32
                    };
                    (b, i, v)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            layers[li] = keyed.into_iter().map(|k| k.2).collect();
            for (i, &v) in layers[li].iter().enumerate() {
                pos[v] = i;
            }
        }
        transpose(layers, &mut pos, preds, succs);
        let c = total_crossings(layers, succs, m);
        if c < best_c {
            best_c = c;
            best = layers.to_vec();
        }
    }
    layers.clone_from_slice(&best);
}

/// Swaps neighboring nodes in a layer while a swap lowers the local crossing count, for at most eight rounds.
pub(super) fn transpose(
    layers: &mut [Vec<usize>],
    pos: &mut [usize],
    preds: &[Vec<usize>],
    succs: &[Vec<usize>],
) {
    let pair = |u: usize, v: usize, nb: &[Vec<usize>], pos: &[usize]| -> usize {
        let mut c = 0;
        for &a in &nb[u] {
            for &b in &nb[v] {
                if pos[a] > pos[b] {
                    c += 1;
                }
            }
        }
        c
    };
    for _ in 0..8 {
        let mut improved = false;
        for li in 0..layers.len() {
            for i in 0..layers[li].len().saturating_sub(1) {
                let (u, v) = (layers[li][i], layers[li][i + 1]);
                let now = pair(u, v, preds, pos) + pair(u, v, succs, pos);
                let swapped = pair(v, u, preds, pos) + pair(v, u, succs, pos);
                if swapped < now {
                    layers[li].swap(i, i + 1);
                    pos[u] = i + 1;
                    pos[v] = i;
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }
}
