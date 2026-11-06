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
    fn peek_at(&self, k: usize) -> &Tok {
        &self.t[(self.i + k).min(self.t.len() - 1)].tok
    }
    fn pos(&self) -> Pos {
        let t = &self.t[self.i];
        Pos {
            line: t.line,
            col: t.col,
        }
    }
    fn bump(&mut self) -> Tok {
        let t = self.t[self.i].tok.clone();
        if self.i + 1 < self.t.len() {
            self.i += 1;
        }
        t
    }
    /// Records an error at the current token and returns `Err`.
    fn err<T>(&mut self, msg: impl Into<String>) -> R<T> {
        let p = self.pos();
        self.errs.push(ParseError::new(p.line, p.col, msg));
        Err(())
    }
    /// Describes the current token for "expected X, found Y" messages.
    fn found(&self) -> String {
        match self.peek() {
            Tok::Ident(s) => format!("\"{s}\""),
            Tok::Str(s) => tr!("interop.dsl.found_text", text = s),
            Tok::Index(n) => format!("#{n}"),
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
    /// Consumes the token `t`, or reports that `what` was expected.
    fn expect(&mut self, t: Tok, what: &str) -> R<()> {
        if *self.peek() == t {
            self.bump();
            Ok(())
        } else {
            let f = self.found();
            self.err(tr!("interop.dsl.expected", what = what, found = f))
        }
    }
    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.peek(), Tok::Ident(s) if keyword(s) == kw)
    }
    fn is_kw_at(&self, k: usize, kw: &str) -> bool {
        matches!(self.peek_at(k), Tok::Ident(s) if keyword(s) == kw)
    }
    fn at_decl(&self) -> bool {
        DECL_KWS.iter().any(|k| self.is_kw(k))
    }
    fn eat(&mut self, t: Tok) -> bool {
        if *self.peek() == t {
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
            Tok::Ident(s) | Tok::Str(s) => {
                self.bump();
                Ok(Name { text: s, pos })
            }
            _ => {
                let f = self.found();
                self.err(tr!("interop.dsl.expected", what = what, found = f))
            }
        }
    }
    /// Reads a quoted string only.
    fn string(&mut self, what: &str) -> R<String> {
        match self.peek().clone() {
            Tok::Str(s) => {
                self.bump();
                Ok(s)
            }
            _ => {
                let f = self.found();
                self.err(tr!("interop.dsl.expected_quoted", what = what, found = f))
            }
        }
    }
    /// Reads a bare word or a quoted string as plain text.
    fn word_or_string(&mut self, what: &str) -> R<String> {
        match self.peek().clone() {
            Tok::Str(s) | Tok::Ident(s) => {
                self.bump();
                Ok(s)
            }
            _ => {
                let f = self.found();
                self.err(tr!("interop.dsl.expected", what = what, found = f))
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
        c: &mut Clauses,
        extra: &mut dyn FnMut(&mut P, &str) -> R<bool>,
    ) -> R<()> {
        loop {
            let kw = match self.peek() {
                Tok::Ident(s) => keyword(s),
                _ => return Ok(()),
            };
            match kw.as_str() {
                "note" => {
                    self.bump();
                    c.notes = Some(self.string(tr!("interop.dsl.what.note"))?);
                }
                "description" => {
                    self.bump();
                    c.dictionary = Some(self.string(tr!("interop.dsl.what.description"))?);
                }
                k => {
                    if !extra(self, k)? {
                        return Ok(());
                    }
                }
            }
        }
    }
}

/// Parses `#rrggbb` or `#rrggbbaa`. Returns `None` for any other text.
pub(crate) fn parse_color(s: &str) -> Option<Color> {
    let h = s.trim().strip_prefix('#')?;
    let v = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        6 => Some(Color(v(0)?, v(2)?, v(4)?, 255)),
        8 => Some(Color(v(0)?, v(2)?, v(4)?, v(6)?)),
        _ => None,
    }
}

/// Parses a token stream into a [`Model`], recovering after each failed declaration so one run reports many errors.
///
/// Always makes progress: if recovery does not consume a token, one is dropped.
pub(crate) fn parse_tokens(tokens: Vec<Token>) -> (Model, Vec<ParseError>) {
    let mut p = P {
        t: tokens,
        i: 0,
        errs: Vec::new(),
    };
    let mut m = Model::default();
    while *p.peek() != Tok::Eof {
        if p.eat(Tok::Semi) {
            continue;
        }
        let before = p.i;
        if p.decl(&mut m).is_err() {
            p.recover(true);
            if p.i == before {
                p.bump();
            }
        }
    }
    (m, p.errs)
}
