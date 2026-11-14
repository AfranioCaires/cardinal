//! Editing operations that keep diagrams consistent.
//!
//! Creating an element is not just pushing onto [`Diagram::elements`](crate::model::Diagram):
//! an attribute needs a line to its owner, a relationship needs cardinality labels
//! and removing a table field must renumber the constraints that point at it. The functions here
//! do that bookkeeping. `conceptual` enforces the Heuser connection rules, `logical`
//! maintains table, constraint and foreign-key consistency, `create` makes single
//! elements and lines, and `sizing` holds the size heuristics. They only mutate the
//! diagram they are given; recording undo steps is the caller's job.

mod conceptual;
mod create;
/// Collections of document (NoSQL) diagrams: nested fields, references and embedding.
mod document;
mod logical;
mod sizing;

pub use conceptual::*;
pub use create::*;
pub use document::*;
pub use logical::*;
pub use sizing::*;

use crate::model::{Diagram, ElementId};

/// Links element `a` to `b` the way diagrams of their kind link things, returning the ids it created, or why the two
/// can't be linked.
pub fn connect(d: &mut Diagram, a: ElementId, b: ElementId) -> Result<Vec<ElementId>, String> {
    (d.kind.spec().connect)(d, a, b)
}

#[cfg(test)]
mod tests;
