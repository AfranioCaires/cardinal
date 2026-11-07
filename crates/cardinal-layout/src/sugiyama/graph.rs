//! Cycle removal and layer assignment for [`super::layout_anchored`].

/// Returns a DAG with the same connectivity: self-loops and duplicates are dropped, and each back edge found by depth-first search is reversed. Of an antiparallel pair only one direction survives.
pub(super) fn acyclic(n: usize, edges: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut adj = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u != v {
            adj[u].push(v);
        }
    }
    for a in &mut adj {
        a.sort_unstable();
        a.dedup();
    }
    let mut state = vec![0u8; n];
    let mut out = std::collections::BTreeSet::new();
    for s in 0..n {
        if state[s] != 0 {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(s, 0)];
        state[s] = 1;
        while let Some(&mut (u, ref mut i)) = stack.last_mut() {
            if *i < adj[u].len() {
                let v = adj[u][*i];
                *i += 1;
                match state[v] {
                    0 => {
                        out.insert((u, v));
                        state[v] = 1;
                        stack.push((v, 0));
                    }
                    1 => {
                        out.insert((v, u));
                    }
                    _ => {
                        out.insert((u, v));
                    }
                }
            } else {
                state[u] = 2;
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
pub(super) fn layering(n: usize, dag: &[(usize, usize)]) -> Vec<usize> {
    let mut indeg = vec![0usize; n];
    let mut succs = vec![Vec::new(); n];
    let mut preds = vec![Vec::new(); n];
    for &(u, v) in dag {
        indeg[v] += 1;
        succs[u].push(v);
        preds[v].push(u);
    }
    let mut topo = Vec::with_capacity(n);
    let mut ready: std::collections::BTreeSet<usize> = (0..n).filter(|&v| indeg[v] == 0).collect();
    while let Some(&v) = ready.iter().next() {
        ready.remove(&v);
        topo.push(v);
        for &s in &succs[v] {
            indeg[s] -= 1;
            if indeg[s] == 0 {
                ready.insert(s);
            }
        }
    }
    let mut layer = vec![0usize; n];
    for &v in &topo {
        for &u in &preds[v] {
            layer[v] = layer[v].max(layer[u] + 1);
        }
    }
    for &v in topo.iter().rev() {
        if preds[v].is_empty() && !succs[v].is_empty() {
            let m = succs[v].iter().map(|&s| layer[s]).min().unwrap_or(1);
            layer[v] = m.saturating_sub(1).max(layer[v]);
        }
    }
    layer
}
