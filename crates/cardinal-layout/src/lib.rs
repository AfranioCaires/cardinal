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
/// Mind maps grown sideways from their central topics.
mod mind;
pub mod sugiyama;
mod tidy;
/// Tidy trees for org charts and other hierarchies.
mod tree;

pub use common::LayoutOptions;
pub use conceptual::layout_conceptual;
pub use logical::layout_logical;
pub use mind::layout_mind;
pub use tidy::{tidy, tidy_with};
pub use tree::layout_tree;

/// Organizes `d` with the engine for its kind: the layered layouts for conceptual and logical models, and only
/// overlap removal ([`tidy_with`]) for every other kind, whose drawings are left in the shape they were made.
pub fn arrange(d: &mut cardinal_core::Diagram, opts: &LayoutOptions) {
    match d.kind {
        cardinal_core::DiagramKind::Logical | cardinal_core::DiagramKind::Document => {
            layout_logical(d, opts)
        }
        cardinal_core::DiagramKind::Conceptual => layout_conceptual(d, opts),
        cardinal_core::DiagramKind::OrgChart | cardinal_core::DiagramKind::Tree => {
            let down = d
                .extra
                .get(cardinal_core::extra::TREE_DIRECTION)
                .is_some_and(|v| v == "down");
            layout_tree(d, opts, !down)
        }
        cardinal_core::DiagramKind::MindMap => layout_mind(d, opts),
        _ => tidy_with(d, &[], opts),
    }
}

/// Whether diagrams of `kind` are always laid out automatically, so every edit that adds or links nodes runs
/// [`arrange`] again.
pub fn self_arranging(kind: cardinal_core::DiagramKind) -> bool {
    matches!(
        kind,
        cardinal_core::DiagramKind::OrgChart
            | cardinal_core::DiagramKind::Tree
            | cardinal_core::DiagramKind::MindMap
    )
}

/// Whether `d` lays itself out right now: it is [`self_arranging`] and nobody placed its nodes by hand.
pub fn arranges_itself(d: &cardinal_core::Diagram) -> bool {
    self_arranging(d.kind) && !d.extra.contains_key(cardinal_core::extra::MANUAL_LAYOUT)
}

/// Records that the user placed nodes of `d` by hand, so [`keep_arranged`] stops moving them.
pub fn placed_by_hand(d: &mut cardinal_core::Diagram) {
    if self_arranging(d.kind) {
        d.extra
            .insert(cardinal_core::extra::MANUAL_LAYOUT.into(), "true".into());
    }
}

/// Runs [`arrange`] with the default options when `d` [`arranges_itself`].
pub fn keep_arranged(d: &mut cardinal_core::Diagram) {
    if arranges_itself(d) {
        arrange(d, &LayoutOptions::default());
    }
}

pub(crate) use common::*;

#[cfg(test)]
mod tests;
