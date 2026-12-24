//! Text interchange for Cardinal diagrams: exporters, a Mermaid importer and the model-as-code DSL.
//!
//! Every exporter is a pure function from a [`cardinal_core::Diagram`] to a `String`:
//! [`mermaid`], [`dbml`], [`plantuml`], [`prisma`] / [`prisma_for`] / [`prisma8`], [`tikz`] /
//! [`tikz_standalone`], and the data dictionary in
//! [`dictionary_markdown`] and [`dictionary_html`]. They read the logical model
//! (tables, keys, foreign keys) or the conceptual model (entities, attributes,
//! relationships, specializations) and never mutate the diagram. Generated headers
//! go through `cardinal_i18n::tr!`, so exports follow the UI language.
//!
//! Both also write the UML kinds: class, sequence and state diagrams in Mermaid, and
//! those plus use case diagrams in PlantUML.
//!
//! Mermaid also writes flowcharts for every other kind drawn with the shape catalogue
//! ([`flowchart()`]).
//!
//! Mermaid is the only format that also reads: `erDiagram`, `flowchart` / `graph`, `mindmap`, `architecture-beta`,
//! `block`, `kanban`, `timeline`, `journey`, `requirementDiagram`, `treeView-beta` and `swimlane-beta` text, with the
//! front matter configuration and `%%{init}%%` directives kept in the diagram's extra.
//! [`parse_mermaid`] builds a new diagram from any of them, going through DSL source for an
//! `erDiagram`, and [`apply_mermaid`] merges it into an existing one; flowchart nodes are matched to
//! elements by [`mermaid_ids`], keeping their positions. The [`dsl`] module is the editable text form of a
//! diagram, with its own parser, printer and builder; its grammar is in
//! `docs/text-format.md`.
//!
//! Eraser's diagram-as-code text is read and written for its five kinds ([`parse_eraser`], [`eraser`]).
//!
//! The crate sits above `cardinal-core` (the diagram model), `cardinal-i18n` and
//! `cardinal-layout` (placement of elements the DSL creates). The app crates call it
//! from the export and import dialogs; nothing here depends on the UI.
//!
//! Internal helpers live in `graph` (diagram queries shared by exporters) and `util`
//! (identifier sanitizing, unique naming, escaping).

/// C4 models as Mermaid C4 and Structurizr DSL.
pub mod c4;
/// Keeping what the user placed by hand when text that is read anew is applied again.
mod carry;
mod dbml;
mod dictionary;
pub mod dsl;
/// Eraser's diagram-as-code language, both ways: cloud architecture diagrams, flow charts, entity relationship
/// diagrams, sequence diagrams and BPMN diagrams.
mod eraser;
/// Mermaid flowcharts for the shape diagram kinds: the writer, the reader and the position-keeping merge.
///
/// One bracket-form table (`FORMS`) maps glyphs to Mermaid node shapes in both directions, so a
/// round trip keeps each element's exact shape.
mod flowchart;
mod graph;
mod mermaid;
/// Mermaid `architecture-beta`, `block`, `kanban`, `timeline`, `journey`, `requirementDiagram`, `treeView-beta` and
/// `swimlane-beta`, both ways, onto the closest Cardinal kind: system design, the free canvas, UML classes, trees and
/// flowcharts. What the model cannot hold is kept in `cardinal_core::extra::mermaid` keys, and the keyword in the
/// diagram's extra picks the writer.
mod mermaid_kinds;
mod mermaid_read;
/// Mermaid mind maps, both ways: the indentation tree, node brackets, icons and classes.
mod mindmap;
/// Document (NoSQL) models: collections inferred from sample JSON, JSON Schema and MongoDB validators.
pub mod nosql;
/// Org charts from pasted people lists.
pub mod org;
/// Mind maps as Markdown outlines, both ways.
pub mod outline;
mod plantuml;
mod prisma;
mod tikz;
/// Mermaid and PlantUML writers for the UML diagram kinds (class, use case, sequence and state machine).
///
/// [`mermaid`] and [`plantuml`] hand UML diagrams to [`uml::mermaid`] and [`uml::plantuml`] before
/// falling back to their entity-relationship output. Relationships are recognized through
/// `cardinal_core::uml::Relation`, so a line drawn with the inspector presets exports with its UML arrow.
mod uml;
mod util;

pub use dbml::dbml;
pub use dictionary::{dictionary_html, dictionary_markdown};
pub use eraser::{
    apply_eraser, eraser, eraser_kind, looks_like_eraser, parse_eraser, parse_eraser_as,
    EraserKind, EraserRead,
};
pub use flowchart::{flowchart, mermaid_ids};
pub use mermaid::mermaid;
pub use mermaid_read::{
    apply_mermaid, mermaid_blocks, mermaid_header, mermaid_reads, parse_mermaid, MERMAID_HEADERS,
};
pub use plantuml::plantuml;
pub use prisma::{prisma, prisma8, prisma_for, PrismaProvider, PrismaVersion};
pub use tikz::{tikz, tikz_standalone};
