//! Mermaid import.
//!
//! `reader` parses `erDiagram` text into the small `model` (entities, attributes,
//! relations); `writer` renders that model as DSL source; the functions here chain the two
//! and hand the source to [`crate::dsl`] to build or update a diagram. Going through the
//! DSL keeps one construction path for every textual input.

use cardinal_core::{Diagram, DiagramKind};
use cardinal_i18n::tr;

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

/// Every diagram keyword Mermaid knows, as the first word of a diagram (mermaid.js.org 12).
pub const MERMAID_HEADERS: &[&str] = &[
    "flowchart",
    "flowchart-elk",
    "graph",
    "sequenceDiagram",
    "classDiagram",
    "classDiagram-v2",
    "stateDiagram",
    "stateDiagram-v2",
    "erDiagram",
    "journey",
    "gantt",
    "pie",
    "quadrantChart",
    "requirementDiagram",
    "gitGraph",
    "C4Context",
    "C4Container",
    "C4Component",
    "C4Dynamic",
    "C4Deployment",
    "mindmap",
    "timeline",
    "zenuml",
    "sankey",
    "sankey-beta",
    "xychart",
    "xychart-beta",
    "block",
    "block-beta",
    "packet",
    "packet-beta",
    "kanban",
    "architecture-beta",
    "radar-beta",
    "treemap-beta",
    "treeView-beta",
    "usecase-beta",
    "swimlane-beta",
];

/// The diagram keyword of Mermaid text, past a byte-order mark, front matter, `%%` comments and blank lines; `None`
/// when the first statement is not a Mermaid header.
pub fn mermaid_header(text: &str) -> Option<&'static str> {
    let mut front = false;
    let text = cardinal_core::extra::mermaid::without_directives(text);
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line == "---" && (i == 0 || front) {
            front = !front;
            continue;
        }
        if front || line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let word = line
            .split(|c: char| c.is_whitespace() || c == ';' || c == ':')
            .next()
            .unwrap_or("");
        return MERMAID_HEADERS.iter().find(|h| **h == word).copied();
    }
    None
}

/// Whether Cardinal reads Mermaid diagrams whose keyword is `header`, apart from the class, sequence, state, use case
/// and C4 diagrams that `cardinal_uml` reads.
pub fn mermaid_reads(header: &str) -> bool {
    matches!(
        header,
        "flowchart" | "flowchart-elk" | "graph" | "mindmap" | "erDiagram"
    ) || crate::mermaid_kinds::reads(header)
}

/// A fenced code block being read: its fence character and length, whether it is Mermaid, and its lines.
struct Fence<'a> {
    mark: char,
    len: usize,
    mermaid: bool,
    body: Vec<&'a str>,
}

/// The sources of the fenced ```` ```mermaid ```` (or `~~~mermaid`) blocks of a Markdown document, in order.
///
/// Fences follow CommonMark: up to three spaces of indent, three or more backticks or tildes, and a closing
/// fence of the same character at least as long. An unclosed block runs to the end of the document.
pub fn mermaid_blocks(markdown: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<Fence> = None;
    for line in markdown.trim_start_matches('\u{feff}').lines() {
        let text = line.trim_start_matches(' ');
        let indent = line.len() - text.len();
        let fence = text
            .chars()
            .next()
            .filter(|c| indent <= 3 && matches!(c, '`' | '~'))
            .map(|c| (c, text.chars().take_while(|x| *x == c).count()))
            .filter(|(_, n)| *n >= 3);
        let Some(block) = open.as_mut() else {
            if let Some((mark, len)) = fence {
                let language = text[len..].split_whitespace().next().unwrap_or("");
                open = Some(Fence {
                    mark,
                    len,
                    mermaid: language.eq_ignore_ascii_case("mermaid"),
                    body: Vec::new(),
                });
            }
            continue;
        };
        let closes = fence.is_some_and(|(mark, len)| {
            mark == block.mark && len >= block.len && text[len..].trim().is_empty()
        });
        if !closes {
            block.body.push(line);
            continue;
        }
        if let Some(done) = open.take().filter(|b| b.mermaid) {
            blocks.push(done.body.join("\n") + "\n");
        }
    }
    if let Some(done) = open.filter(|b| b.mermaid) {
        blocks.push(done.body.join("\n") + "\n");
    }
    blocks
}

/// Builds a new diagram from Mermaid text. Logical results are laid out automatically.
///
/// `flowchart` / `graph` text makes a flowchart diagram through `apply_flowchart`; `mindmap` a mind map;
/// `architecture-beta`, `block`, `kanban`, `timeline`, `journey`, `requirementDiagram`, `treeView-beta` and
/// `swimlane-beta` the kinds of `crate::mermaid_kinds`; anything else is read as an `erDiagram`.
///
/// # Errors
///
/// Returns the Mermaid read errors, or the DSL errors if the generated source does not parse.
pub fn parse_mermaid(source: &str) -> Result<Diagram, Vec<ParseError>> {
    let body = cardinal_core::extra::mermaid::without_directives(source);
    let text = body.as_str();
    let mut diagram = if crate::flowchart::is_flowchart(text) {
        crate::flowchart::apply_flowchart(text, &Diagram::new(DiagramKind::Flowchart, ""))?
    } else if mermaid_header(text) == Some("mindmap") {
        crate::mindmap::read(text)
            .ok_or_else(|| vec![ParseError::new(1, 1, tr!("uml.error.empty"))])?
    } else if let Some(read) =
        mermaid_header(text).and_then(|h| crate::mermaid_kinds::read(h, text))
    {
        read?
    } else {
        let mut diagram = dsl::parse(&mermaid_to_dsl(text, None)?)?.diagram;
        if diagram.kind == DiagramKind::Logical {
            cardinal_layout::arrange(&mut diagram, &cardinal_layout::LayoutOptions::default());
        }
        diagram
    };
    cardinal_core::extra::mermaid::read_preamble(source, &mut diagram.extra);
    Ok(diagram)
}

/// Merges Mermaid text into `existing`, keeping its kind and the positions of elements that survive.
///
/// Returns the updated diagram, or the errors from reading or applying the text. Flowchart text goes
/// to `apply_flowchart`; for an `erDiagram` the matching rules are those of [`crate::dsl::apply`].
pub fn apply_mermaid(source: &str, existing: &Diagram) -> Result<Diagram, Vec<ParseError>> {
    let body = cardinal_core::extra::mermaid::without_directives(source);
    let text = body.as_str();
    let mut diagram = if crate::flowchart::is_flowchart(text) {
        crate::flowchart::apply_flowchart(text, existing)?
    } else if let Some(applied) =
        mermaid_header(text).and_then(|h| crate::mermaid_kinds::apply(h, text, existing))
    {
        applied?
    } else {
        dsl::apply(&mermaid_to_dsl(text, Some(existing.kind))?, existing)?
    };
    cardinal_core::extra::mermaid::read_preamble(source, &mut diagram.extra);
    Ok(diagram)
}
