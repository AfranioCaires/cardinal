//! The text format: a model written as code.
//!
//! The grammar and its Portuguese aliases are specified in `docs/text-format.md`. The module is a pipeline:
//! `lex` tokenizes, `parse` builds an AST of declarations, `build` turns the AST into a
//! [`cardinal_core::Diagram`] ([`parse`] for a new one, [`apply`] to update one in place), and `print`
//! writes a diagram back as canonical text. `keywords` normalizes English and Portuguese spellings before the parser
//! compares them.
//!
//! The round trip is an invariant: `print(parse(print(d)))` must equal `print(d)`. Change the printer and the
//! parser together, and keep the tests covering that property passing.

mod build;
mod keywords;
mod lex;
mod parse;
mod print;

use std::fmt;

use cardinal_core::Diagram;

pub use build::place_new;
pub use keywords::keyword;
pub use print::print;
pub(crate) use print::quote;

/// A syntax or semantic error in DSL text, with its 1-based position.
///
/// Messages are localized through `tr!`. Errors from one run are sorted by position and deduplicated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl ParseError {
    /// Creates an error at `line`, `col` (both 1-based).
    pub fn new(line: usize, col: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            col,
            message: message.into(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&cardinal_i18n::tr!(
            "interop.dsl.error_at",
            line = self.line,
            col = self.col,
            message = self.message
        ))
    }
}

impl std::error::Error for ParseError {}

/// Result of [`parse`].
#[derive(Clone, Debug)]
pub struct Parsed {
    pub diagram: Diagram,
}

/// Lexes and parses `text` into the syntax tree, merging lexer and parser errors.
///
/// Fails with every error found, sorted by position, so callers can show them all at once.
fn model(text: &str) -> Result<parse::Model, Vec<ParseError>> {
    let (tokens, mut errs) = lex::lex(text);
    let (model, perrs) = parse::parse_tokens(tokens);
    errs.extend(perrs);
    if errs.is_empty() {
        Ok(model)
    } else {
        errs.sort_by_key(|e| (e.line, e.col));
        errs.dedup();
        Err(errs)
    }
}

/// Parses DSL text into a new diagram, laying every element out with [`place_new`].
///
/// # Errors
///
/// Returns all syntax errors, or the semantic ones found while building (undeclared entities, unknown fields, kind mismatches).
pub fn parse(text: &str) -> Result<Parsed, Vec<ParseError>> {
    let model = model(text)?;
    let mut diagram = build::build(&model, None)?;
    let ids: Vec<_> = diagram.elements.iter().map(|e| e.id).collect();
    place_new(&mut diagram, &ids);
    Ok(Parsed { diagram })
}

/// Applies DSL text to `existing` and returns the updated diagram.
///
/// Elements that match an existing one by kind and name keep their position, style and geometry; only new
/// elements are placed. The input diagram is not modified. Errors are the same as for [`parse`].
pub fn apply(text: &str, existing: &Diagram) -> Result<Diagram, Vec<ParseError>> {
    let model = model(text)?;
    let mut diagram = build::build(&model, Some(existing))?;
    let fresh = build::keep_layout(&mut diagram, existing);
    place_new(&mut diagram, &fresh);
    Ok(diagram)
}
