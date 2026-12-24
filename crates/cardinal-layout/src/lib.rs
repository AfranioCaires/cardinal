//! Automatic layout for conceptual and logical diagrams.
//!
//! The crate rearranges element positions in a [`cardinal_core::Diagram`] and leaves
//! everything else untouched. It sits above `cardinal-core` and below the editor, which
//! calls it from the "arrange" commands.
//!
//! [`arrange`] picks the engine for the diagram kind:
//!
//! * entity-relationship diagrams: each entity or relationship becomes a block together with its attributes, and
//!   the blocks are arranged with [`sugiyama`];
//! * logical models: the same for tables, using foreign keys as edges;
//! * org charts and trees: tidy trees; mind maps: branches grown sideways from their central topics;
//! * flowcharts, data flow, C4 and network diagrams: [`layered`] layers along the diagram's flow direction, with
//!   containers sized around their members;
//! * BPMN: [`bpmn`] pools with their lanes stacked across, flow objects in columns along the flow;
//! * every other kind: only overlap removal ([`tidy`]), which also serves to tidy a selection.
//!
//! [`sugiyama`] is the layered graph drawing engine shared by the first two. It works on plain sizes and edge
//! index pairs and knows nothing about diagrams. After placing nodes, the layouts reset every line to a straight
//! center-to-center segment so routing is recomputed when drawing. Results are deterministic: ties are broken by
//! element id.

pub mod bpmn;
mod common;
mod conceptual;
pub mod layered;
mod logical;
mod mind;
pub mod sugiyama;
mod tidy;
mod tree;

pub use common::{is_node, LayoutOptions};
pub use tidy::tidy;

use bpmn::layout_bpmn;
use conceptual::layout_conceptual;
use layered::layout_layered;
use logical::layout_logical;
use mind::layout_mind;
use tree::layout_tree;

/// Organizes `d` with the engine for its kind: the layered layouts for conceptual and logical models and for flowcharts,
/// data flow, C4 and network diagrams, tidy trees and mind maps for theirs, and only overlap removal ([`tidy`]) for
/// every other kind, whose drawings are left in
/// the shape they were made.
pub fn arrange(diagram: &mut cardinal_core::Diagram, opts: &LayoutOptions) {
    match engine(diagram.kind) {
        Engine::Logical => layout_logical(diagram, opts),
        Engine::Conceptual => layout_conceptual(diagram, opts),
        Engine::Tree => layout_tree(diagram),
        Engine::Mind => layout_mind(diagram),
        Engine::Layered => layout_layered(diagram),
        Engine::Bpmn => layout_bpmn(diagram),
        Engine::Tidy => tidy(diagram, &[]),
    }
}

/// The layout [`arrange`] runs on a diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Engine {
    Logical,
    Conceptual,
    Tree,
    Mind,
    /// Layers along the flow, containers around their members.
    Layered,
    /// Pools with their lanes stacked, flow objects in columns along the flow.
    Bpmn,
    /// Only overlap removal, for kinds laid out by hand.
    Tidy,
}

/// The engine for diagrams of `kind`. Every kind whose [`cardinal_core::kinds::KindSpec::layout`] is not
/// [`ByHand`](cardinal_core::kinds::Layout::ByHand) needs one other than [`Engine::Tidy`]; a test checks it.
fn engine(kind: cardinal_core::DiagramKind) -> Engine {
    use cardinal_core::DiagramKind as K;
    match kind {
        K::Logical | K::Document => Engine::Logical,
        K::Conceptual => Engine::Conceptual,
        K::OrgChart | K::Tree => Engine::Tree,
        K::MindMap => Engine::Mind,
        K::Flowchart | K::Dfd | K::C4 | K::Network => Engine::Layered,
        K::Bpmn => Engine::Bpmn,
        _ => Engine::Tidy,
    }
}

/// Whether diagrams of `kind` are always laid out automatically, so every edit that adds or links nodes runs
/// [`arrange`] again.
fn self_arranging(kind: cardinal_core::DiagramKind) -> bool {
    kind.spec().layout == cardinal_core::kinds::Layout::Itself
}

/// Whether `d` lays itself out right now: its kind lays itself out and nobody placed its nodes by hand.
pub fn arranges_itself(diagram: &cardinal_core::Diagram) -> bool {
    self_arranging(diagram.kind) && !cardinal_core::extra::manual_layout(&diagram.extra)
}

/// Records that the user placed nodes of `d` by hand, so [`keep_arranged`] stops moving them.
pub fn placed_by_hand(diagram: &mut cardinal_core::Diagram) {
    if self_arranging(diagram.kind) {
        cardinal_core::extra::set_manual_layout(&mut diagram.extra, true);
    }
}

/// Runs [`arrange`] with the default options when `d` [`arranges_itself`].
pub fn keep_arranged(diagram: &mut cardinal_core::Diagram) {
    if arranges_itself(diagram) {
        arrange(diagram, &LayoutOptions::default());
    }
}

pub(crate) use common::*;

#[cfg(test)]
mod tests;
