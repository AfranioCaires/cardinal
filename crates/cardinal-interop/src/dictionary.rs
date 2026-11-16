//! Data dictionary export.
//!
//! [`build`] turns a diagram into a format-independent [`Doc`] (parts, sections, grids), with
//! `conceptual` and `logical` supplying the content for each model kind. `markdown` and `html`
//! render that tree; they never look at the diagram. A new output format only needs a renderer.

use cardinal_core::*;
use cardinal_i18n::tr;

mod conceptual;
mod html;
mod logical;
mod markdown;
#[cfg(test)]
mod tests;

use conceptual::build_conceptual;
use logical::build_logical;

pub use html::dictionary_html;
pub use markdown::dictionary_markdown;

/// A table of headers and rows inside a [`Section`].
pub(super) struct Grid {
    pub(super) headers: Vec<&'static str>,
    pub(super) rows: Vec<Vec<String>>,
}

/// One entry of the dictionary (an entity, a relationship, a table...): title, optional tag, description,
/// key facts, an attribute grid and a bullet list.
pub(super) struct Section {
    pub(super) title: String,
    /// Short label shown next to the title, such as "associative entity".
    pub(super) tag: Option<String>,
    pub(super) desc: String,
    /// Label and value pairs.
    pub(super) facts: Vec<(String, String)>,
    pub(super) grid: Option<Grid>,
    pub(super) bullets: Vec<String>,
    /// Heading for `bullets`; unused when `bullets` is empty.
    pub(super) bullets_title: &'static str,
}

/// A titled group of sections (entities, relationships, tables).
pub(super) struct Part {
    pub(super) title: &'static str,
    pub(super) sections: Vec<Section>,
}

/// The format-independent dictionary that `markdown` and `html` render.
pub(super) struct Doc {
    pub(super) title: String,
    pub(super) kind: &'static str,
    pub(super) author: String,
    pub(super) notes: String,
    pub(super) parts: Vec<Part>,
}

/// Builds the dictionary for `d`, using the logical or the conceptual builder by diagram kind.
fn build(diagram: &Diagram) -> Doc {
    let (kind, parts) = match diagram.kind {
        DiagramKind::Logical => (tr!("interop.dict.logical_model"), build_logical(diagram)),
        _ => (
            tr!("interop.dict.conceptual_model"),
            build_conceptual(diagram),
        ),
    };
    Doc {
        title: diagram.name.clone(),
        kind,
        author: diagram.author.trim().to_string(),
        notes: diagram.notes.trim().to_string(),
        parts,
    }
}
