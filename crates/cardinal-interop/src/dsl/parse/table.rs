//! Parsing of logical tables: field lines, constraint lines and referential actions.

use cardinal_i18n::tr;

use super::*;
use crate::dsl::lex::Tok;

impl P {
    /// Parses a parenthesized field list. Entries are names or `#n` positions.
    pub(super) fn col_list(&mut self) -> R<Vec<ColRef>> {
        self.expect(Tok::LParen, tr!("interop.dsl.what.fields_open"))?;
        let mut out = Vec::new();
        if self.eat(Tok::RParen) {
            return Ok(out);
        }
        loop {
            match self.peek().clone() {
                Tok::Index(index) => {
                    self.bump();
                    out.push(ColRef::Index(index));
                }
                _ => out.push(ColRef::Name(
                    self.name(tr!("interop.dsl.what.field_ref_name"))?,
                )),
            }
            if self.eat(Tok::Comma) {
                continue;
            }
            self.expect(Tok::RParen, tr!("interop.dsl.what.fields_close"))?;
            return Ok(out);
        }
    }

    /// Parses a referential action (`CASCADE`, `SET NULL`, `NO ACTION`, ...) or a quoted one, uppercased.
    pub(super) fn ref_action(&mut self) -> R<String> {
        match self.peek().clone() {
            Tok::Str(text) => {
                self.bump();
                Ok(text)
            }
            Tok::Ident(word) => {
                self.bump();
                let up = word.to_uppercase();
                if matches!(up.as_str(), "SET" | "NO") {
                    if let Tok::Ident(next_word) = self.peek().clone() {
                        self.bump();
                        return Ok(format!("{up} {}", next_word.to_uppercase()));
                    }
                }
                Ok(up)
            }
            _ => {
                let text = self.found();
                self.err(tr!("interop.dsl.expected_action", found = text))
            }
        }
    }

    /// Parses one entry of a table block: a `pk`, `unique` or `fk` constraint line, or a field.
    pub(super) fn table_item(
        &mut self,
        fields: &mut Vec<FieldDecl>,
        cons: &mut Option<Vec<ConsDecl>>,
        exact: &mut bool,
    ) -> R<()> {
        let next_is_paren = *self.peek_at(1) == Tok::LParen;
        const CONSTRAINT_KEYWORDS: [(&str, ConsKind); 3] = [
            ("pk", ConsKind::Pk),
            ("unique", ConsKind::Unique),
            ("fk", ConsKind::Fk),
        ];
        let kind = CONSTRAINT_KEYWORDS
            .into_iter()
            .find(|(kw, _)| next_is_paren && self.is_kw(kw))
            .map(|(_, kind)| kind);
        if let Some(kind) = kind {
            self.bump();
            let cols = self.col_list()?;
            let mut cons_decl = ConsDecl {
                kind,
                cols,
                target: None,
                on_delete: None,
                on_update: None,
                name: None,
                line: LineSpec::Default,
            };
            if kind == ConsKind::Fk && self.eat(Tok::Arrow) {
                let target = self.name(tr!("interop.dsl.what.ref_table"))?;
                let rc = if *self.peek() == Tok::LParen {
                    Some(self.col_list()?)
                } else {
                    None
                };
                cons_decl.target = Some((target, rc));
            }
            loop {
                if self.is_kw("name") {
                    self.bump();
                    cons_decl.name =
                        Some(self.word_or_string(tr!("interop.dsl.what.constraint_name"))?);
                    continue;
                }
                if kind != ConsKind::Fk {
                    break;
                }
                if self.is_kw("on") && self.is_kw_at(1, "delete") {
                    self.bump();
                    self.bump();
                    cons_decl.on_delete = Some(self.ref_action()?);
                    continue;
                }
                if self.is_kw("on") && self.is_kw_at(1, "update") {
                    self.bump();
                    self.bump();
                    cons_decl.on_update = Some(self.ref_action()?);
                    continue;
                }
                if self.is_kw("cardinality") {
                    self.bump();
                    let child_card = self.heuser()?;
                    let parent_card = self.heuser()?;
                    cons_decl.line = LineSpec::Cards(child_card, parent_card);
                    continue;
                }
                if self.is_kw("no") && self.is_kw_at(1, "link") {
                    self.bump();
                    self.bump();
                    cons_decl.line = LineSpec::NoLine;
                    continue;
                }
                break;
            }
            cons.get_or_insert_with(Vec::new).push(cons_decl);
            return Ok(());
        }
        let follows_end = matches!(self.peek_at(1), Tok::Semi | Tok::RBrace);
        if self.is_kw("separator") && follows_end {
            let pos = self.pos();
            self.bump();
            fields.push(FieldDecl {
                name: Name {
                    text: String::new(),
                    pos,
                },
                ty: None,
                pk: false,
                fk: false,
                unique: false,
                separator: true,
                complement: None,
                clauses: Clauses::default(),
            });
            return Ok(());
        }
        if ((self.is_kw("no") || self.is_kw("explicit")) && self.is_kw_at(1, "constraints"))
            || (self.is_kw("constraints") && self.is_kw_at(1, "explicit"))
        {
            self.bump();
            self.bump();
            cons.get_or_insert_with(Vec::new);
            *exact = true;
            return Ok(());
        }
        let name = self.name(tr!("interop.dsl.what.field_name"))?;
        let ty = if self.eat(Tok::Colon) {
            Some(self.ty()?)
        } else {
            None
        };
        let mut field_decl = FieldDecl {
            name,
            ty,
            pk: false,
            fk: false,
            unique: false,
            separator: false,
            complement: None,
            clauses: Clauses::default(),
        };
        loop {
            if self.is_kw("pk") {
                self.bump();
                field_decl.pk = true;
                continue;
            }
            if self.is_kw("fk") {
                self.bump();
                field_decl.fk = true;
                continue;
            }
            if self.is_kw("unique") {
                self.bump();
                field_decl.unique = true;
                continue;
            }
            if self.is_kw("complement") {
                self.bump();
                field_decl.complement = Some(self.string(tr!("interop.dsl.what.complement"))?);
                continue;
            }
            if self.is_kw("note") || self.is_kw("description") {
                let mut clauses = std::mem::take(&mut field_decl.clauses);
                let result = self.clauses(&mut clauses, &mut |_, _| Ok(false));
                field_decl.clauses = clauses;
                result?;
                continue;
            }
            break;
        }
        fields.push(field_decl);
        Ok(())
    }

    /// Parses an optional `{ ... }` table block.
    ///
    /// Returns the fields, the explicit constraints (`None` when the block has none, so flags on fields decide) and
    /// whether the block contained an `explicit constraints;` line.
    pub(super) fn table_block(&mut self) -> R<(Vec<FieldDecl>, Option<Vec<ConsDecl>>, bool)> {
        let mut fields = Vec::new();
        let mut cons = None;
        let mut exact = false;
        if *self.peek() != Tok::LBrace {
            return Ok((fields, cons, exact));
        }
        self.bump();
        loop {
            match self.peek() {
                Tok::RBrace => {
                    self.bump();
                    return Ok((fields, cons, exact));
                }
                Tok::Eof => return self.err(tr!("interop.dsl.unclosed_table")),
                Tok::Semi => {
                    self.bump();
                    continue;
                }
                _ => {}
            }
            match self.table_item(&mut fields, &mut cons, &mut exact) {
                Ok(()) => {
                    if !self.eat(Tok::Semi) && *self.peek() != Tok::RBrace {
                        let text = self.found();
                        self.report(tr!("interop.dsl.expected_semi_item", found = text));
                        self.recover(false);
                    }
                }
                Err(()) => self.recover(false),
            }
        }
    }
}
