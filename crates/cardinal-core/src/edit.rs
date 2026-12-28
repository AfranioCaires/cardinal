//! Editing operations that keep diagrams consistent.
//!
//! Creating an element is not just pushing onto [`Diagram::elements`](crate::model::Diagram):
//! an attribute needs a line to its owner, a relationship needs cardinality labels
//! and removing a table field must renumber the constraints that point at it. The functions here
//! do that bookkeeping. `conceptual` enforces the Heuser connection rules, `logical`
//! maintains table, constraint and foreign-key consistency, `create` makes single
//! elements and lines, and `sizing` holds the size heuristics. They only mutate the
//! diagram they are given; recording undo steps is the caller's job.

mod code;
mod conceptual;
mod create;
/// Collections of document (NoSQL) diagrams: nested fields, references and embedding.
mod document;
mod legend;
mod logical;
mod look;
/// Paint order and locking of elements.
mod order;
/// Where a new element goes when nobody points at a place for it.
mod place;
mod sizing;

pub use code::*;
pub use conceptual::*;
pub use create::*;
pub use document::*;
pub use legend::*;
pub use logical::*;
pub use look::*;
pub use order::*;
pub use place::*;
pub use sizing::*;

use crate::model::{Diagram, ElementId};

/// Links element `a` to `b` the way diagrams of their kind link things, returning the ids it created, or why the two
/// can't be linked.
pub fn connect(
    diagram: &mut Diagram,
    a: ElementId,
    element_id: ElementId,
) -> Result<Vec<ElementId>, String> {
    (diagram.kind.spec().connect)(diagram, a, element_id)
}

#[cfg(test)]
mod tests;
