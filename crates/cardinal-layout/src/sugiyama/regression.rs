//! Weighted isotonic regression used to place nodes of a layer.
//!
//! Pool-adjacent-violators (Ayer et al., Ann. Math. Statist. 26(4), 1955, doi:10.1214/aoms/1177728423).

/// Returns the non-decreasing sequence closest to `values` in the weighted least-squares sense, where `weights` holds the weights. Both slices must have the same length and positive weights.
pub(super) fn isotonic(values: &[f32], weights: &[f32]) -> Vec<f32> {
    let mut blocks: Vec<Block> = Vec::new();
    for (&zi, &wi) in values.iter().zip(weights) {
        blocks.push(Block {
            weighted_sum: zi * wi,
            weight: wi,
            len: 1,
        });
        while let [.., previous, block] = blocks[..] {
            let violates = previous.mean() > block.mean();
            if !violates {
                break;
            }
            blocks.pop();
            if let Some(last) = blocks.last_mut() {
                *last = previous.merge(block);
            }
        }
    }
    blocks
        .into_iter()
        .flat_map(|b| std::iter::repeat_n(b.mean(), b.len))
        .collect()
}

#[derive(Clone, Copy)]
struct Block {
    weighted_sum: f32,
    weight: f32,
    len: usize,
}

impl Block {
    fn mean(self) -> f32 {
        self.weighted_sum / self.weight
    }

    fn merge(self, other: Block) -> Block {
        Block {
            weighted_sum: self.weighted_sum + other.weighted_sum,
            weight: self.weight + other.weight,
            len: self.len + other.len,
        }
    }
}
