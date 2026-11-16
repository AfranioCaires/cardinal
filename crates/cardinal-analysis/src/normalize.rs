//! Functional dependencies and normal forms.
//!
//! Everything operates on [`Attrs`] (a sorted set of attribute names) and [`Fd`]s, independent of any diagram. The pieces are split by topic: `types` defines the vocabulary and errors, `syntax` parses and prints the text format, `keys` has closure, candidate keys and minimal covers, `forms` classifies a relation, and `decomposition` synthesizes 3NF, decomposes to BCNF and tests losslessness.
//!
//! Algorithms that enumerate attribute subsets take a work `limit` and fail with [`NormalizeError::LimitExceeded`] instead of running for a long time. The default is [`DEFAULT_LIMIT`].

mod decomposition;
mod forms;
mod keys;
mod syntax;
#[cfg(test)]
mod tests;
mod types;

pub use decomposition::*;
pub use forms::*;
pub use keys::*;
pub use syntax::*;
pub use types::*;
