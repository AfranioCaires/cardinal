//! Mermaid import.
//!
//! `reader` parses `erDiagram` text into the small `model` (entities, attributes,
//! relations); `writer` renders that model as DSL source; the functions here chain the two
//! and hand the source to [`crate::dsl`] to build or update a diagram. Going through the
//! DSL keeps one construction path for every textual input.

use cardinal_core::{Diagram, DiagramKind};

use crate::dsl::{self, ParseError};

mod model;
mod reader;
#[cfg(test)]
mod tests;
mod writer;

use reader::read;
use writer::{conceptual, logical, q};

/// Translates Mermaid `erDiagram` text into DSL source.
///
/// `kind` forces the model kind; with `None`, the model is logical when any attribute is marked `FK`
/// and conceptual otherwise. Returns every syntax error found, with line numbers.
pub(crate) fn mermaid_to_dsl(
    text: &str,
    kind: Option<DiagramKind>,
) -> Result<String, Vec<ParseError>> {
    let model = read(text)?;
    let has_fk = model.attrs.values().flatten().any(|a| a.fk);
    let logical_model = kind.map_or(has_fk, |k| k == DiagramKind::Logical);
    let mut out = format!(
        "model {} {}\n\n",
        if logical_model {
            "logical"
        } else {
            "conceptual"
        },
        q(&model.title)
    );
    if logical_model {
        logical(&model, &mut out);
    } else {
        conceptual(&model, &mut out);
    }
    Ok(out)
}

/// Builds a new diagram from Mermaid text. Logical results are laid out automatically.
///
/// `flowchart` / `graph` text makes a flowchart diagram through `apply_flowchart`; anything
/// else is read as an `erDiagram`.
///
/// # Errors
///
/// Returns the Mermaid read errors, or the DSL errors if the generated source does not parse.
pub fn parse_mermaid(text: &str) -> Result<Diagram, Vec<ParseError>> {
    if crate::flowchart::is_flowchart(text) {
        return crate::flowchart::apply_flowchart(text, &Diagram::new(DiagramKind::Flowchart, ""));
    }
    let mut diagram = dsl::parse(&mermaid_to_dsl(text, None)?)?.diagram;
    if diagram.kind == DiagramKind::Logical {
        cardinal_layout::arrange(&mut diagram, &cardinal_layout::LayoutOptions::default());
    }
    Ok(diagram)
}

/// Merges Mermaid text into `existing`, keeping its kind and the positions of elements that survive.
///
/// Returns the updated diagram, or the errors from reading or applying the text. Flowchart text goes
/// to `apply_flowchart`; for an `erDiagram` the matching rules are those of [`crate::dsl::apply`].
pub fn apply_mermaid(text: &str, existing: &Diagram) -> Result<Diagram, Vec<ParseError>> {
    if crate::flowchart::is_flowchart(text) {
        return crate::flowchart::apply_flowchart(text, existing);
    }
    dsl::apply(&mermaid_to_dsl(text, Some(existing.kind))?, existing)
}
