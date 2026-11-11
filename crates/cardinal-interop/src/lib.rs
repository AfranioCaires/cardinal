//! Text interchange for Cardinal diagrams: exporters, a Mermaid importer and the model-as-code DSL.
//!
//! Every exporter is a pure function from a [`cardinal_core::Diagram`] to a `String`:
//! [`mermaid`], [`dbml`], [`plantuml`], [`prisma`] / [`prisma_for`], [`tikz`] /
//! [`tikz_standalone`] / [`tikz_with`], and the data dictionary in
//! [`dictionary_markdown`] and [`dictionary_html`]. They read the logical model
//! (tables, keys, foreign keys) or the conceptual model (entities, attributes,
//! relationships, specializations) and never mutate the diagram. Generated headers
//! go through `cardinal_i18n::tr!`, so exports follow the UI language.
//!
//! Both also write the UML kinds: class, sequence and state diagrams in Mermaid, and
//! those plus use case diagrams in PlantUML.
//!
//! Mermaid also writes flowcharts for the flowchart, activity, WBS, free and system design kinds
//! ([`flowchart()`]).
//!
//! Mermaid is the only format that also reads, both `erDiagram` and `flowchart` / `graph` text.
//! [`mermaid_to_dsl`] rewrites an `erDiagram` as DSL source, [`parse_mermaid`] builds a new
//! diagram from either kind of text and [`apply_mermaid`] merges it into an existing one; for
//! flowcharts it hands over to [`apply_flowchart`], which matches nodes to elements by
//! [`mermaid_ids`] and keeps their positions. The [`dsl`] module is the editable text form of a
//! diagram, with its own parser, printer and builder; its grammar is in
//! `docs/text-format.md`.
//!
//! The crate sits above `cardinal-core` (the diagram model), `cardinal-i18n` and
//! `cardinal-layout` (placement of elements the DSL creates). The app crates call it
//! from the export and import dialogs; nothing here depends on the UI.
//!
//! Internal helpers live in `graph` (diagram queries shared by exporters) and `util`
//! (identifier sanitizing, unique naming, escaping).

/// C4 models as Mermaid C4 and Structurizr DSL.
pub mod c4;
mod dbml;
mod dictionary;
pub mod dsl;
/// Mermaid flowcharts for the shape diagram kinds: the writer, the reader and the position-keeping merge.
///
/// One bracket-form table (`FORMS`) maps glyphs to Mermaid node shapes in both directions, so a
/// round trip keeps each element's exact shape.
mod flowchart;
mod graph;
mod mermaid;
mod mermaid_read;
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
pub use flowchart::{apply_flowchart, flowchart, mermaid_ids};
pub use mermaid::mermaid;
pub use mermaid_read::{apply_mermaid, mermaid_to_dsl, parse_mermaid};
pub use plantuml::plantuml;
pub use prisma::{prisma, prisma_for, PrismaProvider, PrismaVersion};
pub use tikz::{latex_escape, tikz, tikz_standalone, tikz_with, TikzOptions};
