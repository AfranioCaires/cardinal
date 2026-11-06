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
                Tok::Index(n) => {
                    self.bump();
                    out.push(ColRef::Index(n));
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
            Tok::Str(s) => {
                self.bump();
                Ok(s)
            }
            Tok::Ident(s) => {
                self.bump();
                let up = s.to_uppercase();
                if matches!(up.as_str(), "SET" | "NO") {
                    if let Tok::Ident(n) = self.peek().clone() {
                        self.bump();
                        return Ok(format!("{up} {}", n.to_uppercase()));
                    }
                }
                Ok(up)
            }
            _ => {
                let f = self.found();
                self.err(tr!("interop.dsl.expected_action", found = f))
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
            let mut c = ConsDecl {
                kind,
                cols,
                target: None,
                on_delete: None,
                on_update: None,
                name: None,
                line: LineSpec::Default,
            };
            if kind == ConsKind::Fk && self.eat(Tok::Arrow) {
                let t = self.name(tr!("interop.dsl.what.ref_table"))?;
                let rc = if *self.peek() == Tok::LParen {
                    Some(self.col_list()?)
                } else {
                    None
                };
                c.target = Some((t, rc));
            }
            loop {
                if self.is_kw("name") {
                    self.bump();
                    c.name = Some(self.word_or_string(tr!("interop.dsl.what.constraint_name"))?);
                    continue;
                }
                if kind != ConsKind::Fk {
                    break;
                }
                if self.is_kw("on") && self.is_kw_at(1, "delete") {
                    self.bump();
                    self.bump();
                    c.on_delete = Some(self.ref_action()?);
                    continue;
                }
                if self.is_kw("on") && self.is_kw_at(1, "update") {
                    self.bump();
                    self.bump();
                    c.on_update = Some(self.ref_action()?);
                    continue;
                }
                if self.is_kw("cardinality") {
                    self.bump();
                    let a = self.heuser()?;
                    let b = self.heuser()?;
                    c.line = LineSpec::Cards(a, b);
                    continue;
                }
                if self.is_kw("no") && self.is_kw_at(1, "link") {
                    self.bump();
                    self.bump();
                    c.line = LineSpec::NoLine;
                    continue;
                }
                break;
            }
            cons.get_or_insert_with(Vec::new).push(c);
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
        let mut f = FieldDecl {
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
                f.pk = true;
                continue;
            }
            if self.is_kw("fk") {
                self.bump();
                f.fk = true;
                continue;
            }
            if self.is_kw("unique") {
                self.bump();
                f.unique = true;
                continue;
            }
            if self.is_kw("complement") {
                self.bump();
                f.complement = Some(self.string(tr!("interop.dsl.what.complement"))?);
                continue;
            }
            if self.is_kw("note") || self.is_kw("description") {
                let mut c = std::mem::take(&mut f.clauses);
                let r = self.clauses(&mut c, &mut |_, _| Ok(false));
                f.clauses = c;
                r?;
                continue;
            }
            break;
        }
        fields.push(f);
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
                        let f = self.found();
                        let _: R<()> = self.err(tr!("interop.dsl.expected_semi_item", found = f));
                        self.recover(false);
                    }
                }
                Err(()) => self.recover(false),
            }
        }
    }
}
