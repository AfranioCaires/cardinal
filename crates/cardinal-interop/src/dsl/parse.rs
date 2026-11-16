//! Recursive-descent parser for the text format.
//!
//! [`parse_tokens`] reads declarations into the AST of [`ast`]. `P` holds the cursor and shared helpers; `decl` parses
//! the header and each declaration kind, `attributes` the conceptual pieces (cardinalities, types, attribute blocks, participants) and `table` the
//! logical ones (fields, constraints). Errors do not abort: `P::recover` skips to the next declaration so a
//! single run lists every problem. Keywords are always compared through [`super::keywords::keyword`].

use cardinal_core::Color;
use cardinal_i18n::tr;

use super::keywords::keyword;
use super::lex::{Tok, Token};
use super::ParseError;

mod ast;
mod attributes;
mod decl;
mod table;

pub(crate) use ast::*;

/// Keywords that start a top-level declaration, used to resynchronize after an error.
const DECL_KWS: &[&str] = &[
    "model",
    "entity",
    "associative",
    "relationship",
    "specialization",
    "union",
    "attribute",
    "text",
    "legend",
    "table",
    "link",
];

/// Parser state: the token stream, a cursor and the errors reported so far.
struct P {
    t: Vec<Token>,
    i: usize,
    errs: Vec<ParseError>,
}

/// Parser result. The error is `()` because the message has already been pushed to `P::errs`.
type R<T> = Result<T, ()>;

impl P {
    fn peek(&self) -> &Tok {
        &self.t[self.i].tok
    }
    fn peek_at(&self, offset: usize) -> &Tok {
        &self.t[(self.i + offset).min(self.t.len() - 1)].tok
    }
    fn pos(&self) -> Pos {
        let token = &self.t[self.i];
        Pos {
            line: token.line,
            col: token.col,
        }
    }
    fn bump(&mut self) -> Tok {
        let tok = self.t[self.i].tok.clone();
        if self.i + 1 < self.t.len() {
            self.i += 1;
        }
        tok
    }
    /// Records an error at the current token and returns `Err`.
    fn err<T>(&mut self, msg: impl Into<String>) -> R<T> {
        self.report(msg);
        Err(())
    }
    /// Records an error at the current token and carries on parsing.
    fn report(&mut self, msg: impl Into<String>) {
        let pos = self.pos();
        self.errs.push(ParseError::new(pos.line, pos.col, msg));
    }
    /// Describes the current token for "expected X, found Y" messages.
    fn found(&self) -> String {
        match self.peek() {
            Tok::Ident(word) => format!("\"{word}\""),
            Tok::Str(text) => tr!("interop.dsl.found_text", text = text),
            Tok::Index(index) => format!("#{index}"),
            Tok::LBrace => "'{'".into(),
            Tok::RBrace => "'}'".into(),
            Tok::LParen => "'('".into(),
            Tok::RParen => "')'".into(),
            Tok::Comma => "','".into(),
            Tok::Semi => "';'".into(),
            Tok::Colon => "':'".into(),
            Tok::Star => "'*'".into(),
            Tok::Question => "'?'".into(),
            Tok::Arrow => "'->'".into(),
            Tok::DashDash => "'--'".into(),
            Tok::Eof => tr!("interop.dsl.found_eof").into(),
        }
    }
    /// Consumes the token `tok`, or reports that `what` was expected.
    fn expect(&mut self, tok: Tok, what: &str) -> R<()> {
        if *self.peek() == tok {
            self.bump();
            Ok(())
        } else {
            let text = self.found();
            self.err(tr!("interop.dsl.expected", what = what, found = text))
        }
    }
    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.peek(), Tok::Ident(word) if keyword(word) == kw)
    }
    fn is_kw_at(&self, offset: usize, kw: &str) -> bool {
        matches!(self.peek_at(offset), Tok::Ident(word) if keyword(word) == kw)
    }
    fn at_decl(&self) -> bool {
        DECL_KWS.iter().any(|k| self.is_kw(k))
    }
    fn eat(&mut self, tok: Tok) -> bool {
        if *self.peek() == tok {
            self.bump();
            true
        } else {
            false
        }
    }
    /// Reads a name: a bare word or a quoted string.
    fn name(&mut self, what: &str) -> R<Name> {
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Ident(text) | Tok::Str(text) => {
                self.bump();
                Ok(Name { text, pos })
            }
            _ => {
                let text = self.found();
                self.err(tr!("interop.dsl.expected", what = what, found = text))
            }
        }
    }
    /// Reads a quoted string only.
    fn string(&mut self, what: &str) -> R<String> {
        match self.peek().clone() {
            Tok::Str(text) => {
                self.bump();
                Ok(text)
            }
            _ => {
                let text = self.found();
                self.err(tr!(
                    "interop.dsl.expected_quoted",
                    what = what,
                    found = text
                ))
            }
        }
    }
    /// Reads a bare word or a quoted string as plain text.
    fn word_or_string(&mut self, what: &str) -> R<String> {
        match self.peek().clone() {
            Tok::Str(text) | Tok::Ident(text) => {
                self.bump();
                Ok(text)
            }
            _ => {
                let text = self.found();
                self.err(tr!("interop.dsl.expected", what = what, found = text))
            }
        }
    }

    /// Skips tokens to a safe resume point after an error.
    ///
    /// At top level it stops before the next declaration keyword or after the closing brace of the broken block;
    /// inside a block it stops after the next `;` or before the closing `}`.
    fn recover(&mut self, top: bool) {
        let mut depth = 0usize;
        loop {
            match self.peek() {
                Tok::Eof => return,
                Tok::Semi if depth == 0 => {
                    self.bump();
                    return;
                }
                Tok::LBrace => depth += 1,
                Tok::RBrace => {
                    if depth == 0 {
                        if top {
                            self.bump();
                        }
                        return;
                    }
                    depth -= 1;
                    if depth == 0 && top {
                        self.bump();
                        return;
                    }
                }
                _ if depth == 0 && top && self.at_decl() => return,
                _ => {}
            }
            self.bump();
        }
    }

    /// Parses the clauses common to most declarations (`note`, `description`) in any order.
    ///
    /// Keywords it does not know go to `extra`, which returns true if it consumed them; otherwise parsing of clauses ends.
    fn clauses(
        &mut self,
        clauses: &mut Clauses,
        extra: &mut dyn FnMut(&mut P, &str) -> R<bool>,
    ) -> R<()> {
        loop {
            let kw = match self.peek() {
                Tok::Ident(word) => keyword(word),
                _ => return Ok(()),
            };
            match kw.as_str() {
                "note" => {
                    self.bump();
                    clauses.notes = Some(self.string(tr!("interop.dsl.what.note"))?);
                }
                "description" => {
                    self.bump();
                    clauses.dictionary = Some(self.string(tr!("interop.dsl.what.description"))?);
                }
                other => {
                    if !extra(self, other)? {
                        return Ok(());
                    }
                }
            }
        }
    }
}

/// Parses `#rrggbb` or `#rrggbbaa`. Returns `None` for any other text.
pub(crate) fn parse_color(value: &str) -> Option<Color> {
    let text = value.trim().strip_prefix('#')?;
    Color::from_hex(text).filter(|_| matches!(text.len(), 6 | 8))
}

/// Parses a token stream into a [`Model`], recovering after each failed declaration so one run reports many errors.
///
/// Always makes progress: if recovery does not consume a token, one is dropped.
pub(crate) fn parse_tokens(tokens: Vec<Token>) -> (Model, Vec<ParseError>) {
    let mut parser = P {
        t: tokens,
        i: 0,
        errs: Vec::new(),
    };
    let mut model = Model::default();
    while *parser.peek() != Tok::Eof {
        if parser.eat(Tok::Semi) {
            continue;
        }
        let before = parser.i;
        if parser.decl(&mut model).is_err() {
            parser.recover(true);
            if parser.i == before {
                parser.bump();
            }
        }
    }
    (model, parser.errs)
}
