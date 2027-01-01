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
//! - [`shapes`]: catalogue of flowchart, activity, WBS, free-form and UML symbols; [`uml`]
//!   adds class compartments and relationship presets.
//! - [`history`] and [`text`]: undo stack and accent-insensitive text folding.
//!
//! Text shown to users goes through `cardinal_i18n`. Interchange formats (Mermaid, DBML,
//! brModelo 3 and so on) live in the interop and brmodelo crates, which depend on this one.

/// Writing user files whole, keeping the version a save replaces, and what a crash left unsaved.
pub mod atomic;
/// BPMN 2.0 process diagrams: event triggers, gateway kinds, task types and how flows are read.
pub mod bpmn;
/// The `postMessage` protocol between a host page and the embedded web editor.
pub mod bridge;
/// C4 architecture diagrams: reading names, descriptions and technologies, and zooming into a system.
pub mod c4;
/// Value codecs shared by the import and export crates: escaping, numbers, unique names and protocol keys.
pub mod codec;
pub mod convert;
/// A diagram in words: its alternative text and a navigable outline.
pub mod describe;
/// Data flow diagrams: notation, process numbering and exploding a process into the level below.
pub mod dfd;
/// Differences between two versions of a diagram, and undoing chosen ones.
pub mod diff;
/// Telling the app's own writes from another program's when an open file changes on disk.
pub mod disk;
pub mod edit;
pub mod format;
pub mod geom;
pub mod history;
/// Mind maps: the topic tree drawn by their lines, adding topics, folding branches and branch colors.
/// Searching service icons by meaning, in the interface's languages.
pub mod icon_search;
/// The keyboard shortcuts the desktop binds and the settings list: each action's area, name and keys.
pub mod keymap;
/// What each diagram kind means: its family, line presets, routing and how its trees branch.
pub mod kinds;
pub mod layout;
/// Level of detail: bands of zoom, the sizes below which detail is dropped, and simplifying strokes.
pub mod lod;
/// Three-way merge of two versions of a project that share a base.
pub mod merge;
pub mod mind;
pub mod model;
/// Network diagrams: IPv4 addresses and blocks, and checking devices against the subnet of their zone.
pub mod network;
/// Colour-vision safe palettes, the colours that carry status, and contrast arithmetic.
pub mod palette;
/// Documents: blocks of text, images, tables and linked diagrams, and the edits on them.
pub mod paper;
/// Presentations: slides with text blocks and live diagrams, where each goes on the page, and the presenter's walk.
pub mod presentation;
pub mod project;
/// Element links to other parts of the project, and where a diagram or an element is used.
pub mod refs;
/// Release notes: a short Markdown dialect per language, read into releases of grouped items.
pub mod release_notes;
pub mod route;
/// Which writes of one document's file may run: one at a time, the rest coalesced, and clean only if unchanged.
pub mod save_gate;
/// The save conversation between the embedded editor and its host page: one save in flight, refusals and echoes.
pub mod save_sync;
pub mod shapes;
/// Workspaces: a folder with a manifest that keeps its name, recent files and preferences, and search across it.
pub mod space;
/// Event Storming sticky notes: their kinds and colors.
pub mod storm;
pub mod sync;
pub mod text;
/// UML helpers on top of the shape catalogue: classifier compartments and relationship presets.
///
/// A class box keeps its whole content in [`Element::text`], with compartments separated by lines
/// holding only `--`; [`uml::compartments`] splits it and [`uml::class_size`] measures it. Line
/// relationships are not a separate type: [`uml::Relation`] is a preset over the [`Line`] fields
/// (dash, arrowheads and [`Marker`]s), so any line can be turned into any relationship and back.
pub mod uml;
/// Earlier versions of a user's file, kept on disk before each overwrite.
pub mod versions;
/// Copying the neighbors of an element into the diagram one level below it.
pub mod zoom;

pub use geom::{rgb, Color, Point, Rect};
pub use icon_search::IconQuery;
pub use model::*;
