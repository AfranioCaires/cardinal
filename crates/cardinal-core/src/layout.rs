//! Geometry of drawn diagrams: shapes, line routes, cardinality labels and hit testing.
//!
//! The model stores approximate positions; this module computes what is actually
//! drawn. `geometry` describes element outlines and clipping, `routing` computes the
//! polyline of a [`Line`](crate::model::Line) and the box of a cardinality label,
//! `hit` answers "what is under this point" and "what is inside this rectangle", and
//! `transform` moves, closes over and clones element sets. Logical diagrams delegate
//! line routing to [`crate::route`]. Everything works in diagram units and never mutates
//! through shared state, so the renderer and the exporters can call it freely.

mod geometry;
/// Snapping, alignment guides and the align and distribute commands.
pub mod guides;
mod hit;
mod hit_index;
/// Orthogonal routes, rounded and curved bends, and hops where lines cross.
mod path;
mod routing;
mod transform;
/// Shapes turned about their center: which ones turn, and the geometry seen in their upright frame.
mod turn;

pub use geometry::*;
pub use hit::*;
pub use hit_index::*;
pub use path::*;
pub use routing::*;
pub use transform::*;
pub use turn::*;

/// Height of one field row in a logical table, in diagram units.
pub const ROW_H: f32 = crate::convert::ROW_H;
/// Height of a logical table's title bar, in diagram units.
pub const HEADER_H: f32 = crate::convert::HEADER_H;
/// Gap between a table's title bar and its first field row.
pub const ROWS_GAP: f32 = 4.0;

/// Top of the `row`-th visible field row of a table drawn in `b`.
pub fn row_top(bounds: crate::geom::Rect, row: usize) -> f32 {
    bounds.y + HEADER_H + ROWS_GAP + row as f32 * ROW_H
}

/// The visible field row of a table drawn in `b` that height `y` falls in, if it is below the title bar.
pub fn row_at(bounds: crate::geom::Rect, y: f32) -> Option<usize> {
    let row = ((y - bounds.y - HEADER_H - ROWS_GAP) / ROW_H).floor();
    (row >= 0.0).then_some(row as usize)
}

/// Indent of each nesting level of a collection's fields, in diagram units.
pub const NEST_INDENT: f32 = 12.0;
/// Width of the disclosure triangle in front of a collection field that holds nested fields.
pub const DISCLOSURE_W: f32 = 12.0;

#[cfg(test)]
mod tests;
