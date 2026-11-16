//! Cycle removal and layer assignment for [`super::layout_anchored`].

/// Returns a DAG with the same connectivity: self-loops and duplicates are dropped, and each back edge found by depth-first search is reversed. Of an antiparallel pair only one direction survives.
pub(super) fn acyclic(count: usize, edges: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut adj = vec![Vec::new(); count];
    for &(from, to) in edges {
        if from != to {
            adj[from].push(to);
        }
    }
    for targets in &mut adj {
        targets.sort_unstable();
        targets.dedup();
    }
    let mut state = vec![0u8; count];
    let mut out = std::collections::BTreeSet::new();
    for root in 0..count {
        if state[root] != 0 {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(root, 0)];
        state[root] = 1;
        while let Some(&mut (node, ref mut i)) = stack.last_mut() {
            if *i < adj[node].len() {
                let next = adj[node][*i];
                *i += 1;
                match state[next] {
                    0 => {
                        out.insert((node, next));
                        state[next] = 1;
                        stack.push((next, 0));
                    }
                    1 => {
                        out.insert((next, node));
                    }
                    _ => {
                        out.insert((node, next));
                    }
                }
            } else {
                state[node] = 2;
                stack.pop();
            }
        }
    }
    let set: Vec<(usize, usize)> = out.iter().copied().collect();
    set.into_iter()
        .filter(|&(u, v)| !(u > v && out.contains(&(v, u))))
        .collect()
}

/// Assigns each node the length of the longest path reaching it, then moves source nodes down toward their nearest successor so they do not float at the top.
pub(super) fn layering(count: usize, dag: &[(usize, usize)]) -> Vec<usize> {
    let mut indeg = vec![0usize; count];
    let mut succs = vec![Vec::new(); count];
    let mut preds = vec![Vec::new(); count];
    for &(from, to) in dag {
        indeg[to] += 1;
        succs[from].push(to);
        preds[to].push(from);
    }
    let mut topo = Vec::with_capacity(count);
    let mut ready: std::collections::BTreeSet<usize> =
        (0..count).filter(|&v| indeg[v] == 0).collect();
    while let Some(&node) = ready.iter().next() {
        ready.remove(&node);
        topo.push(node);
        for &succ in &succs[node] {
            indeg[succ] -= 1;
            if indeg[succ] == 0 {
                ready.insert(succ);
            }
        }
    }
    let mut layer = vec![0usize; count];
    for &node in &topo {
        for &pred in &preds[node] {
            layer[node] = layer[node].max(layer[pred] + 1);
        }
    }
    for &node in topo.iter().rev() {
        if preds[node].is_empty() && !succs[node].is_empty() {
            let lowest = succs[node].iter().map(|&s| layer[s]).min().unwrap_or(1);
            layer[node] = lowest.saturating_sub(1).max(layer[node]);
        }
    }
    layer
}
