//! Parsing of the header and of each top-level declaration kind.

use cardinal_core::DiagramKind;
use cardinal_i18n::tr;

use super::*;
use crate::dsl::keywords::keyword;
use crate::dsl::lex::Tok;
use crate::dsl::ParseError;

impl P {
    /// Parses the `model conceptual|logical [NAME] [author TEXT] [note TEXT]` line. A second header is an error.
    pub(super) fn header(&mut self, header: &mut Header) -> R<()> {
        let pos = self.pos();
        self.bump();
        let kind = match self.peek() {
            Tok::Ident(word) => match keyword(word).as_str() {
                "conceptual" => Some(DiagramKind::Conceptual),
                "logical" => Some(DiagramKind::Logical),
                _ => None,
            },
            _ => None,
        };
        let Some(kind) = kind else {
            let text = self.found();
            return self.err(tr!("interop.dsl.expected_model_kind", found = text));
        };
        self.bump();
        if header.kind.is_some() {
            self.errs.push(ParseError::new(
                pos.line,
                pos.col,
                tr!("interop.dsl.duplicate_header"),
            ));
        }
        header.kind = Some((kind, pos));
        match self.peek().clone() {
            Tok::Str(name) => {
                self.bump();
                header.name = Some(name);
            }
            Tok::Ident(name)
                if !matches!(keyword(&name).as_str(), "author" | "note") && !self.at_decl() =>
            {
                self.bump();
                header.name = Some(name);
            }
            _ => {}
        }
        loop {
            if self.is_kw("author") {
                self.bump();
                header.author = Some(self.string(tr!("interop.dsl.what.author"))?);
                continue;
            }
            if self.is_kw("note") {
                self.bump();
                header.notes = Some(self.string(tr!("interop.dsl.what.note"))?);
                continue;
            }
            break;
        }
        Ok(())
    }

    /// Parses one top-level declaration into `model`, dispatching on its keyword.
    pub(super) fn decl(&mut self, model: &mut Model) -> R<()> {
        let pos = self.pos();
        let kw = match self.peek() {
            Tok::Ident(word) => keyword(word),
            _ => {
                let found = self.found();
                return self.err(tr!("interop.dsl.expected_declaration", found = found));
            }
        };
        let decl = match kw.as_str() {
            "model" => {
                let mut header = std::mem::take(&mut model.header);
                let result = self.header(&mut header);
                model.header = header;
                return result;
            }
            "entity" | "associative" => {
                self.bump();
                let assoc = kw == "associative";
                let name = self.name(tr!("interop.dsl.what.entity_name"))?;
                let legs = if assoc && *self.peek() == Tok::LParen {
                    self.legs()?
                } else {
                    Vec::new()
                };
                let mut clauses = Clauses::default();
                let mut relationship_label = None;
                self.clauses(&mut clauses, &mut |parser, word| {
                    if assoc && word == "relationship" {
                        parser.bump();
                        relationship_label = Some(
                            parser.word_or_string(tr!("interop.dsl.what.inner_relationship"))?,
                        );
                        Ok(true)
                    } else {
                        Ok(false)
                    }
                })?;
                let attrs = if *self.peek() == Tok::LBrace {
                    self.attr_block()?
                } else {
                    Vec::new()
                };
                Decl::Entity {
                    name,
                    assoc,
                    legs,
                    relationship_label,
                    clauses,
                    attrs,
                }
            }
            "relationship" => {
                self.bump();
                let name = self.name(tr!("interop.dsl.what.relationship_name"))?;
                let legs = self.legs()?;
                let mut clauses = Clauses::default();
                self.clauses(&mut clauses, &mut |_, _| Ok(false))?;
                let attrs = if *self.peek() == Tok::LBrace {
                    self.attr_block()?
                } else {
                    Vec::new()
                };
                Decl::Rel {
                    name,
                    legs,
                    clauses,
                    attrs,
                }
            }
            "specialization" | "union" => {
                self.bump();
                let union = kw == "union";
                if self.is_kw("of") {
                    self.bump();
                }
                let general = match self.peek() {
                    Tok::Ident(_) | Tok::Str(_) => {
                        Some(self.name(tr!("interop.dsl.what.generic_entity"))?)
                    }
                    _ => None,
                };
                let (mut total, mut exclusive) = (false, true);
                if self.eat(Tok::LParen) {
                    loop {
                        match self.peek() {
                            Tok::Ident(word) => match keyword(word).as_str() {
                                "total" => total = true,
                                "partial" => total = false,
                                "exclusive" => exclusive = true,
                                "overlapping" => exclusive = false,
                                other => {
                                    let option = other.to_string();
                                    return self.err(tr!(
                                        "interop.dsl.expected_specialization_option",
                                        found = format!("\"{option}\"")
                                    ));
                                }
                            },
                            _ => {
                                let found = self.found();
                                return self.err(tr!(
                                    "interop.dsl.expected_specialization_option",
                                    found = found
                                ));
                            }
                        }
                        self.bump();
                        if !self.eat(Tok::Comma) {
                            break;
                        }
                    }
                    self.expect(Tok::RParen, "')'")?;
                }
                let mut clauses = Clauses::default();
                let mut label = None;
                self.clauses(&mut clauses, &mut |parser, word| {
                    if word == "label" {
                        parser.bump();
                        label = Some(parser.word_or_string(tr!("interop.dsl.what.label"))?);
                        Ok(true)
                    } else {
                        Ok(false)
                    }
                })?;
                let mut children = Vec::new();
                if self.eat(Tok::Arrow) {
                    loop {
                        if matches!(self.peek(), Tok::Semi | Tok::Eof) {
                            break;
                        }
                        children.push(self.name(tr!("interop.dsl.what.any_entity_name"))?);
                        if !self.eat(Tok::Comma) {
                            break;
                        }
                    }
                }
                Decl::Tri {
                    union,
                    general,
                    total,
                    exclusive,
                    label,
                    clauses,
                    children,
                }
            }
            "attribute" => {
                self.bump();
                Decl::Attr(self.attr()?)
            }
            "text" => {
                self.bump();
                let text = self.string(tr!("interop.dsl.what.text_content"))?;
                let mut clauses = Clauses::default();
                let mut title = None;
                self.clauses(&mut clauses, &mut |parser, word| {
                    if word == "title" {
                        parser.bump();
                        title = Some(parser.string(tr!("interop.dsl.what.title"))?);
                        Ok(true)
                    } else {
                        Ok(false)
                    }
                })?;
                Decl::Text {
                    text,
                    title,
                    clauses,
                }
            }
            "legend" => {
                self.bump();
                let title = match self.peek().clone() {
                    Tok::Str(text) | Tok::Ident(text)
                        if !matches!(keyword(&text).as_str(), "note" | "description") =>
                    {
                        self.bump();
                        text
                    }
                    _ => String::new(),
                };
                let mut clauses = Clauses::default();
                self.clauses(&mut clauses, &mut |_, _| Ok(false))?;
                let mut items = Vec::new();
                if self.eat(Tok::LBrace) {
                    loop {
                        match self.peek() {
                            Tok::RBrace => {
                                self.bump();
                                break;
                            }
                            Tok::Semi => {
                                self.bump();
                                continue;
                            }
                            Tok::Eof => return self.err(tr!("interop.dsl.unclosed_legend")),
                            _ => {}
                        }
                        let text = self.word_or_string(tr!("interop.dsl.what.legend_item"))?;
                        let mut color = None;
                        if self.is_kw("color") {
                            self.bump();
                            let pos = self.pos();
                            let color_text = self.string(tr!("interop.dsl.what.color"))?;
                            color = parse_color(&color_text);
                            if color.is_none() {
                                self.errs.push(ParseError::new(
                                    pos.line,
                                    pos.col,
                                    tr!("interop.dsl.invalid_color", color = color_text),
                                ));
                            }
                        }
                        items.push((text, color));
                        if !self.eat(Tok::Semi) && *self.peek() != Tok::RBrace {
                            let found = self.found();
                            return self
                                .err(tr!("interop.dsl.expected_semi_legend_item", found = found));
                        }
                    }
                }
                Decl::Legend {
                    title,
                    items,
                    clauses,
                }
            }
            "table" => {
                self.bump();
                let name = self.name(tr!("interop.dsl.what.table_name"))?;
                let mut clauses = Clauses::default();
                self.clauses(&mut clauses, &mut |_, _| Ok(false))?;
                let (fields, cons, exact) = self.table_block()?;
                Decl::Table {
                    name,
                    clauses,
                    fields,
                    cons,
                    exact,
                }
            }
            "link" => {
                self.bump();
                let first = self.name(tr!("interop.dsl.what.first_table"))?;
                self.expect(Tok::DashDash, tr!("interop.dsl.what.dashdash"))?;
                let second = self.name(tr!("interop.dsl.what.second_table"))?;
                let cards = if self.is_kw("cardinality") {
                    self.bump();
                    Some((self.heuser()?, self.heuser()?))
                } else {
                    None
                };
                Decl::Link {
                    a: first,
                    b: second,
                    cards,
                }
            }
            other => {
                let name = other.to_string();
                return self.err(tr!("interop.dsl.unknown_declaration", name = name));
            }
        };
        model.decls.push((decl, pos));
        if !self.eat(Tok::Semi)
            && !self.at_decl()
            && *self.peek() != Tok::Eof
            && !matches!(self.t[self.i.saturating_sub(1)].tok, Tok::RBrace)
        {
            let text = self.found();
            return self.err(tr!("interop.dsl.expected_semi_decl", found = text));
        }
        Ok(())
    }
}
