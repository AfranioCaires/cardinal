//! Crossing reduction by layer sweeps with adjacent transposition.

/// Number of edge crossings between layer `upper` and the layer below it, given the position of every node in `lower_pos`.
pub(super) fn crossings_between(
    upper: &[usize],
    lower_pos: &[usize],
    succs: &[Vec<usize>],
) -> usize {
    let mut ends: Vec<(usize, usize)> = Vec::new();
    for (i, &source) in upper.iter().enumerate() {
        for &target in &succs[source] {
            ends.push((i, lower_pos[target]));
        }
    }
    let mut count = 0;
    for i in 0..ends.len() {
        for j in i + 1..ends.len() {
            let (x, y) = (ends[i], ends[j]);
            if (x.0 < y.0 && x.1 > y.1) || (x.0 > y.0 && x.1 < y.1) {
                count += 1;
            }
        }
    }
    count
}

/// Total crossings over all adjacent layer pairs, with `node_count` nodes overall.
pub(super) fn total_crossings(
    layers: &[Vec<usize>],
    succs: &[Vec<usize>],
    node_count: usize,
) -> usize {
    let mut pos = vec![0usize; node_count];
    for row in layers {
        for (i, &node) in row.iter().enumerate() {
            pos[node] = i;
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
    node_count: usize,
) {
    let mut pos = vec![0usize; node_count];
    let set_pos = |layers: &[Vec<usize>], pos: &mut Vec<usize>| {
        for row in layers {
            for (i, &node) in row.iter().enumerate() {
                pos[node] = i;
            }
        }
    };
    set_pos(layers, &mut pos);
    let mut best = layers.to_vec();
    let mut best_c = total_crossings(layers, succs, node_count);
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
                .map(|(i, &node)| {
                    let barycenter = if nb[node].is_empty() {
                        i as f32
                    } else {
                        nb[node].iter().map(|&u| pos[u] as f32).sum::<f32>() / nb[node].len() as f32
                    };
                    (barycenter, i, node)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            layers[li] = keyed.into_iter().map(|k| k.2).collect();
            for (i, &node) in layers[li].iter().enumerate() {
                pos[node] = i;
            }
        }
        transpose(layers, &mut pos, preds, succs);
        let crossings = total_crossings(layers, succs, node_count);
        if crossings < best_c {
            best_c = crossings;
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
    let pair = |left: usize, right: usize, nb: &[Vec<usize>], pos: &[usize]| -> usize {
        let mut count = 0;
        for &left_neighbor in &nb[left] {
            for &right_neighbor in &nb[right] {
                if pos[left_neighbor] > pos[right_neighbor] {
                    count += 1;
                }
            }
        }
        count
    };
    for _ in 0..8 {
        let mut improved = false;
        for layer in layers.iter_mut() {
            for i in 0..layer.len().saturating_sub(1) {
                let (left, right) = (layer[i], layer[i + 1]);
                let now = pair(left, right, preds, pos) + pair(left, right, succs, pos);
                let swapped = pair(right, left, preds, pos) + pair(right, left, succs, pos);
                if swapped < now {
                    layer.swap(i, i + 1);
                    pos[left] = i + 1;
                    pos[right] = i;
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }
}
