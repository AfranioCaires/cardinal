//! Parsing of the conceptual building blocks: cardinalities, data types, attribute blocks and participants.

use cardinal_core::Card;
use cardinal_i18n::tr;

use super::*;
use crate::dsl::lex::Tok;

impl P {
    /// Parses a Heuser cardinality `(min,max)`. Min must be `0` or `1`; max `1`, `n` or `*`. Anything else is reported as invalid.
    pub(super) fn heuser(&mut self) -> R<Card> {
        let pos = self.pos();
        self.expect(Tok::LParen, tr!("interop.dsl.what.cardinality_open"))?;
        let min = match self.bump() {
            Tok::Ident(word) => word,
            _ => String::new(),
        };
        self.expect(Tok::Comma, tr!("interop.dsl.what.cardinality_comma"))?;
        let max = match self.bump() {
            Tok::Ident(word) => word,
            Tok::Star => "n".into(),
            _ => String::new(),
        };
        self.expect(Tok::RParen, tr!("interop.dsl.what.cardinality_close"))?;
        let many = match max.to_lowercase().as_str() {
            "1" => Some(false),
            "n" => Some(true),
            _ => None,
        };
        match (min.as_str(), many) {
            ("0", Some(many)) => Ok(Card::from_min_max(true, many)),
            ("1", Some(many)) => Ok(Card::from_min_max(false, many)),
            _ => {
                self.errs.push(ParseError::new(
                    pos.line,
                    pos.col,
                    tr!("interop.dsl.invalid_cardinality", min = min, max = max),
                ));
                Err(())
            }
        }
    }

    /// Reads one side of a multivalued attribute's `(min,max)` as free text (a number, word or `*`).
    pub(super) fn card_part(&mut self) -> R<String> {
        let value = match self.peek().clone() {
            Tok::Ident(text) | Tok::Str(text) => text,
            Tok::Star => "*".into(),
            _ => {
                let text = self.found();
                return self.err(tr!("interop.dsl.expected_card_value", found = text));
            }
        };
        self.bump();
        Ok(value)
    }

    /// Parses a data type: a quoted string, or a word with optional arguments such as `DECIMAL(10,2)`.
    pub(super) fn ty(&mut self) -> R<String> {
        match self.peek().clone() {
            Tok::Str(text) => {
                self.bump();
                Ok(text)
            }
            Tok::Ident(word) => {
                self.bump();
                let mut out = word;
                if self.eat(Tok::LParen) {
                    let mut args = Vec::new();
                    loop {
                        match self.peek().clone() {
                            Tok::Ident(arg) | Tok::Str(arg) => {
                                self.bump();
                                args.push(arg)
                            }
                            _ => {
                                let found = self.found();
                                return self
                                    .err(tr!("interop.dsl.expected_type_size", found = found));
                            }
                        }
                        if !self.eat(Tok::Comma) {
                            break;
                        }
                    }
                    self.expect(Tok::RParen, tr!("interop.dsl.what.type_close"))?;
                    out = format!("{out}({})", args.join(","));
                }
                Ok(out)
            }
            _ => {
                let text = self.found();
                self.err(tr!("interop.dsl.expected_data_type", found = text))
            }
        }
    }

    /// Parses one attribute: `[*][?]NAME [(min,max)] [: TYPE] [clauses] [{ sub-attributes }]`.
    pub(super) fn attr(&mut self) -> R<AttrDecl> {
        let mut identifier = false;
        let mut optional = false;
        loop {
            if self.eat(Tok::Star) {
                identifier = true;
                continue;
            }
            if self.eat(Tok::Question) {
                optional = true;
                continue;
            }
            break;
        }
        let name = self.name(tr!("interop.dsl.what.attribute_name"))?;
        let mut card = None;
        if *self.peek() == Tok::LParen {
            self.bump();
            let min = self.card_part()?;
            self.expect(Tok::Comma, tr!("interop.dsl.what.attr_card_comma"))?;
            let max = self.card_part()?;
            self.expect(Tok::RParen, tr!("interop.dsl.what.attr_card_close"))?;
            card = Some((min, max));
        }
        let ty = if self.eat(Tok::Colon) {
            Some(self.ty()?)
        } else {
            None
        };
        let mut clauses = Clauses::default();
        self.clauses(&mut clauses, &mut |_, _| Ok(false))?;
        let mut children = Vec::new();
        if *self.peek() == Tok::LBrace {
            children = self.attr_block()?;
        }
        Ok(AttrDecl {
            name,
            identifier,
            optional,
            card,
            ty,
            clauses,
            children,
        })
    }

    /// Parses a `{ ... }` block of attributes separated by `;`, reporting a missing `;` and resuming at the next attribute.
    pub(super) fn attr_block(&mut self) -> R<Vec<AttrDecl>> {
        self.expect(Tok::LBrace, "'{'")?;
        let mut out = Vec::new();
        loop {
            match self.peek() {
                Tok::RBrace => {
                    self.bump();
                    return Ok(out);
                }
                Tok::Eof => return self.err(tr!("interop.dsl.unclosed_block")),
                Tok::Semi => {
                    self.bump();
                    continue;
                }
                _ => {}
            }
            match self.attr() {
                Ok(attribute) => {
                    let had_block = !attribute.children.is_empty()
                        || matches!(self.t[self.i.saturating_sub(1)].tok, Tok::RBrace);
                    out.push(attribute);
                    if !self.eat(Tok::Semi) && *self.peek() != Tok::RBrace && !had_block {
                        let text = self.found();
                        self.report(tr!("interop.dsl.expected_semi_attribute", found = text));
                        self.recover(false);
                    }
                }
                Err(()) => self.recover(false),
            }
        }
    }

    /// Parses a participant list `(ENTITY (min,max) [as ROLE], ...)`. An empty list is allowed.
    pub(super) fn legs(&mut self) -> R<Vec<LegDecl>> {
        self.expect(Tok::LParen, tr!("interop.dsl.what.participants_open"))?;
        let mut out = Vec::new();
        if self.eat(Tok::RParen) {
            return Ok(out);
        }
        loop {
            let entity = self.name(tr!("interop.dsl.what.participant_name"))?;
            let card = self.heuser()?;
            let role = if self.is_kw("as") {
                self.bump();
                Some(self.word_or_string(tr!("interop.dsl.what.role"))?)
            } else {
                None
            };
            out.push(LegDecl { entity, card, role });
            if self.eat(Tok::Comma) {
                continue;
            }
            self.expect(Tok::RParen, tr!("interop.dsl.what.participants_close"))?;
            return Ok(out);
        }
    }
}
