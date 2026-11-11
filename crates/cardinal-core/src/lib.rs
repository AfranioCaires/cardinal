//! Core data model and algorithms of Cardinal, with no UI dependency.
//!
//! This crate is the bottom of the workspace: the app, the renderer, the importers
//! and exporters and the auto-layout crate all build on it. It owns what a diagram
//! *is* and the operations that keep one consistent.
//!
//! # Layout of the crate
//!
//! - [`model`]: [`Diagram`], [`Element`] and the conceptual, logical and styling payloads.
//!   Plain serde data, which is also the saved format.
//! - [`project`] and [`format`]: [`project::Project`] (several models plus links, comments
//!   and snapshots) and its JSON file format with a versioned envelope.
//! - [`geom`]: [`Point`], [`Rect`] and [`Color`].
//! - [`edit`]: high-level edits that preserve invariants, such as connecting two
//!   conceptual elements by Heuser's rules or removing a table field without breaking
//!   foreign keys. Prefer these over mutating the model directly.
//! - [`layout`] and [`route`]: where lines and cardinality labels are actually drawn, hit
//!   testing and the obstacle-aware router for logical diagrams.
//! - [`convert`]: conceptual to logical conversion (Heuser), with an explicit list of
//!   [`convert::Decision`]s for constructs that have several valid translations.
//! - [`sync`]: re-runs the conversion and three-way merges the result into a logical
//!   model the user has since edited.
//! - [`sql`]: DDL generation from a logical diagram.
//! - [`shapes`]: catalogue of flowchart, activity, WBS, free-form and UML symbols; [`uml`]
//!   adds class compartments and relationship presets.
//! - [`history`] and [`text`]: undo stack and accent-insensitive text folding.
//!
//! Text shown to users goes through `cardinal_i18n`. Interchange formats (Mermaid, DBML,
//! brModelo 3 and so on) live in the interop and legacy crates, which depend on this one.

/// C4 architecture diagrams: reading names, descriptions and technologies, and zooming into a system.
pub mod c4;
/// BPMN 2.0 process diagrams: event triggers, gateway kinds, task types and how flows are read.
pub mod bpmn;
/// Data flow diagrams: notation, process numbering and exploding a process into the level below.
pub mod dfd;
/// Event Storming sticky notes: their kinds and colors.
pub mod storm;
/// Copying the neighbors of an element into the diagram one level below it.
pub mod zoom;
pub mod convert;
/// Differences between two versions of a diagram, and undoing chosen ones.
pub mod diff;
pub mod edit;
pub mod format;
pub mod geom;
pub mod history;
pub mod layout;
/// Mind maps: the topic tree drawn by their lines, adding topics, folding branches and branch colors.
pub mod mind;
pub mod model;
/// Network diagrams: IPv4 addresses and blocks, and checking devices against the subnet of their zone.
pub mod network;
pub(crate) mod names;
pub mod project;
pub mod route;
pub mod shapes;
pub mod sql;
pub mod sync;
pub mod text;
/// UML helpers on top of the shape catalogue: classifier compartments and relationship presets.
///
/// A class box keeps its whole content in [`Element::text`], with compartments separated by lines
/// holding only `--`; [`uml::compartments`] splits it and [`uml::class_size`] measures it. Line
/// relationships are not a separate type: [`uml::Relation`] is a preset over the [`Line`] fields
/// (dash, arrowheads and [`Marker`]s), so any line can be turned into any relationship and back.
pub mod uml;

pub use geom::{Color, Point, Rect};
pub use model::*;
