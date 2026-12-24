//! Post-pass that aligns edges vertically where it can.

use super::*;

/// Shifts whole columns of vertically aligned nodes onto the x of a neighbor, pushing others aside to keep `sep` between layer mates, whenever that increases the number of exactly vertical edges. Runs at most eight rounds.
///
/// Terminates: every accepted move strictly increases the number of straight edges.
pub(super) fn straighten(
    layers: &[Vec<usize>],
    preds: &[Vec<usize>],
    succs: &[Vec<usize>],
    x: &mut [f32],
    sep: &dyn Fn(&VNode, &VNode) -> f32,
    nodes: &[VNode],
) {
    // A move is tried in place and undone, visiting only what it shifts: copying and recounting the whole drawing
    // for every candidate took 700 of the 718 ms of arranging a 500-table model.
    let mut board = Board::new(layers, preds, succs, x, sep, nodes);
    for _ in 0..8 {
        let mut moved_any = false;
        for row in layers {
            for &node in row {
                moved_any |= board.improve(node);
            }
        }
        if !moved_any {
            break;
        }
    }
}

fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

/// The positions being straightened and what trying a move needs to know about them.
///
/// Every index comes from `layers`, `preds` and `succs`, which all name nodes below `x.len()`.
struct Board<'a> {
    layers: &'a [Vec<usize>],
    preds: &'a [Vec<usize>],
    succs: &'a [Vec<usize>],
    x: &'a mut [f32],
    /// Index of each node inside its layer.
    place: Vec<usize>,
    /// `gaps[layer][i]` is the distance to keep between nodes `i` and `i + 1` of that layer.
    gaps: Vec<Vec<f32>>,
    layer_of: Vec<usize>,
    /// Layers that settling changes even when nothing in them moved, through rounding.
    unsettled: std::collections::BTreeSet<usize>,
    /// Vertical edges in `x`.
    score: usize,
    /// The trial that last moved each node, so `log` holds it once.
    touched: Vec<usize>,
    /// The column that last took each node, which the current one must not settle back.
    held: Vec<usize>,
    trial: usize,
    column: usize,
    /// Nodes the current trial moved, with where they were.
    log: Vec<(usize, f32)>,
}

impl<'a> Board<'a> {
    fn new(
        layers: &'a [Vec<usize>],
        preds: &'a [Vec<usize>],
        succs: &'a [Vec<usize>],
        x: &'a mut [f32],
        sep: &dyn Fn(&VNode, &VNode) -> f32,
        nodes: &[VNode],
    ) -> Self {
        let count = x.len();
        let mut place = vec![0; count];
        let mut layer_of = vec![0; count];
        for (layer, row) in layers.iter().enumerate() {
            for (i, &node) in row.iter().enumerate() {
                place[node] = i;
                layer_of[node] = layer;
            }
        }
        let gaps = layers
            .iter()
            .map(|row| {
                row.windows(2)
                    .map(|pair| sep(&nodes[pair[0]], &nodes[pair[1]]))
                    .collect()
            })
            .collect();
        let score = succs
            .iter()
            .enumerate()
            .flat_map(|(u, vs)| vs.iter().map(move |&v| (u, v)))
            .filter(|&(u, v)| same(x[u], x[v]))
            .count();
        let mut board = Self {
            layers,
            preds,
            succs,
            x,
            place,
            gaps,
            layer_of,
            unsettled: Default::default(),
            score,
            touched: vec![0; count],
            held: vec![0; count],
            trial: 0,
            column: 0,
            log: Vec::new(),
        };
        for layer in 0..layers.len() {
            board.check(layer);
        }
        board
    }

    fn check(&mut self, layer: usize) {
        let row = &self.layers[layer];
        let stable = row.windows(2).zip(&self.gaps[layer]).all(|(pair, &gap)| {
            let (left, right) = (self.x[pair[0]], self.x[pair[1]]);
            right >= left + gap && left <= right - gap
        });
        if stable {
            self.unsettled.remove(&layer);
        } else {
            self.unsettled.insert(layer);
        }
    }

    /// The nodes joined to `start` by vertical edges, `start` included, each marked in `held`.
    fn take_column(&mut self, start: usize) -> Vec<usize> {
        self.column += 1;
        self.held[start] = self.column;
        let mut seen = vec![start];
        let mut i = 0;
        while i < seen.len() {
            let node = seen[i];
            for &neighbor in self.preds[node].iter().chain(&self.succs[node]) {
                if same(self.x[neighbor], self.x[node]) && self.held[neighbor] != self.column {
                    self.held[neighbor] = self.column;
                    seen.push(neighbor);
                }
            }
            i += 1;
        }
        seen
    }

    /// Writes a position, remembering the old one. Returns whether it differs.
    fn set(&mut self, node: usize, value: f32) -> bool {
        if value == self.x[node] {
            return false;
        }
        if self.touched[node] != self.trial {
            self.touched[node] = self.trial;
            self.log.push((node, self.x[node]));
        }
        self.x[node] = value;
        true
    }

    /// Restores `sep` in one layer after nodes between indexes `low` and `high` of it moved: pushes right, pulls the
    /// nodes outside the column back left, then pushes right again. Each pass stops where nothing changes any more.
    fn settle(&mut self, layer: usize, mut low: usize, mut high: usize) {
        let layers = self.layers;
        let row = &layers[layer];
        self.push_right(layer, low, &mut high);
        let mut j = (high + 1).min(row.len().saturating_sub(1));
        while j > 0 && j >= low {
            j -= 1;
            let node = row[j];
            if self.held[node] == self.column {
                continue;
            }
            let max = self.x[row[j + 1]] - self.gaps[layer][j];
            if self.set(node, self.x[node].min(max)) {
                low = low.min(j);
            }
        }
        self.push_right(layer, low, &mut high);
    }

    fn push_right(&mut self, layer: usize, low: usize, high: &mut usize) {
        let layers = self.layers;
        let row = &layers[layer];
        let mut j = low.max(1);
        while j < row.len() && j <= *high + 1 {
            let min = self.x[row[j - 1]] + self.gaps[layer][j - 1];
            if self.set(row[j], self.x[row[j]].max(min)) {
                *high = (*high).max(j);
            }
            j += 1;
        }
    }

    /// Shifts `column` by `dx` and makes room for it, logging every node that moved.
    fn shift(&mut self, column: &[usize], dx: f32) {
        self.trial += 1;
        self.log.clear();
        let mut spans: Vec<(usize, usize)> = column
            .iter()
            .map(|&node| (self.layer_of[node], self.place[node]))
            .collect();
        for &node in column {
            self.set(node, self.x[node] + dx);
        }
        for &layer in &self.unsettled {
            spans.push((layer, 0));
            spans.push((layer, self.layers[layer].len().saturating_sub(1)));
        }
        spans.sort_unstable();
        for span in spans.chunk_by(|a, b| a.0 == b.0) {
            if let (Some(&(layer, low)), Some(&(_, high))) = (span.first(), span.last()) {
                self.settle(layer, low, high);
            }
        }
    }

    /// Vertical edges there are now, given what the current trial moved.
    fn straight_edges(&self) -> usize {
        let old = |node: usize, moved: &[(usize, f32)]| {
            if self.touched[node] != self.trial {
                return self.x[node];
            }
            moved
                .binary_search_by_key(&node, |entry| entry.0)
                .ok()
                .and_then(|i| moved.get(i))
                .map_or(self.x[node], |entry| entry.1)
        };
        let (mut gained, mut lost) = (0, 0);
        let mut count = |from: usize, to: usize| {
            let before = same(old(from, &self.log), old(to, &self.log));
            let after = same(self.x[from], self.x[to]);
            gained += usize::from(after && !before);
            lost += usize::from(before && !after);
        };
        for &(node, _) in &self.log {
            for &to in &self.succs[node] {
                count(node, to);
            }
            for &from in &self.preds[node] {
                if self.touched[from] != self.trial {
                    count(from, node);
                }
            }
        }
        self.score + gained - lost
    }

    fn undo(&mut self) {
        for &(node, was) in &self.log {
            self.x[node] = was;
        }
    }

    /// Moves the column of `node` under the neighbor that straightens the most edges, if any adds to them; of equals,
    /// the one that shifts least. Returns whether it moved.
    fn improve(&mut self, node: usize) -> bool {
        let here = self.x[node];
        let mut candidates: Vec<f32> = self.preds[node]
            .iter()
            .chain(&self.succs[node])
            .map(|&u| self.x[u])
            .filter(|&c| !same(c, here))
            .collect();
        if candidates.is_empty() {
            return false;
        }
        candidates.sort_by(f32::total_cmp);
        candidates.dedup_by(|a, b| same(*a, *b));
        let column = self.take_column(node);
        let mut best: Option<(usize, f32, Vec<(usize, f32)>)> = None;
        for candidate in candidates {
            self.shift(&column, candidate - here);
            self.log.sort_unstable_by_key(|entry| entry.0);
            let straight = self.straight_edges();
            let wanted = best
                .as_ref()
                .map_or(straight > self.score, |b| straight >= b.0);
            if wanted {
                // In node order, so the floating-point sum breaks ties the same way every time.
                let shift: f32 = self
                    .log
                    .iter()
                    .map(|&(n, was)| (self.x[n] - was).abs())
                    .sum();
                if best.as_ref().is_none_or(|b| straight > b.0 || shift < b.1) {
                    let after = self.log.iter().map(|&(n, _)| (n, self.x[n])).collect();
                    best = Some((straight, shift, after));
                }
            }
            self.undo();
        }
        let Some((score, _, after)) = best else {
            return false;
        };
        for &(n, value) in &after {
            self.x[n] = value;
        }
        for &(n, _) in &after {
            self.check(self.layer_of[n]);
        }
        self.score = score;
        true
    }
}
