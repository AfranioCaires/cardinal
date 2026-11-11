//! Automatic layout for conceptual and logical diagrams.
//!
//! The crate rearranges element positions in a [`cardinal_core::Diagram`] and leaves
//! everything else untouched. It sits above `cardinal-core` and below the editor, which
//! calls it from the "arrange" commands.
//!
//! * [`layout_conceptual`] lays out an entity-relationship diagram. Each entity or
//!   relationship becomes a block together with its attributes, and the blocks are
//!   arranged with [`sugiyama`].
//! * [`layout_logical`] does the same for tables, using foreign keys as edges.
//! * [`tidy`] and [`tidy_with`] only resolve overlaps for any diagram kind, moving as
//!   little as possible.
//! * [`sugiyama`] is the layered graph drawing engine shared by the first two. It works on
//!   plain sizes and edge index pairs and knows nothing about diagrams.
//!
//! All entry points take a [`LayoutOptions`]. After placing nodes, the layout functions
//! reset every line to a straight center-to-center segment so routing is recomputed when
//! drawing. Results are deterministic: ties are broken by element id.

mod common;
mod conceptual;
mod logical;
pub mod sugiyama;
mod tidy;

pub use common::LayoutOptions;
pub use conceptual::layout_conceptual;
pub use logical::layout_logical;
pub use tidy::{tidy, tidy_with};

/// Organizes `d` with the engine for its kind: the layered layouts for conceptual and logical models, and only
/// overlap removal ([`tidy_with`]) for every other kind, whose drawings are left in the shape they were made.
pub fn arrange(d: &mut cardinal_core::Diagram, opts: &LayoutOptions) {
    match d.kind {
        cardinal_core::DiagramKind::Logical | cardinal_core::DiagramKind::Document => {
            layout_logical(d, opts)
        }
        cardinal_core::DiagramKind::Conceptual => layout_conceptual(d, opts),
        _ => tidy_with(d, &[], opts),
    }
}

pub(crate) use common::*;

#[cfg(test)]
mod tests;
