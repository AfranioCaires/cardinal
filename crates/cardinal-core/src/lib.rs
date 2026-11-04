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
//! - [`shapes`]: catalogue of flowchart, activity, WBS and free-form symbols.
//! - [`history`] and [`text`]: undo stack and accent-insensitive text folding.
//!
//! Text shown to users goes through `cardinal_i18n`. Interchange formats (Mermaid, DBML,
//! brModelo 3 and so on) live in the interop and legacy crates, which depend on this one.

pub mod convert;
pub mod edit;
pub mod format;
pub mod geom;
pub mod history;
pub mod layout;
pub mod model;
pub(crate) mod names;
pub mod project;
pub mod route;
pub mod shapes;
pub mod sql;
pub mod sync;
pub mod text;

pub use geom::{Color, Point, Rect};
pub use model::*;
