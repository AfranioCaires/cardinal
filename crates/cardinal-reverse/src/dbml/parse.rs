//! Turns DBML tokens into a [`Document`], a plain description of what the file declares.

use cardinal_i18n::tr;

use super::lex::{lex, syntax, Kind, Token};
use crate::ReverseError;

#[derive(Default)]
pub(super) struct Document {
    pub(super) name: String,
    pub(super) note: String,
    pub(super) database_type: Option<String>,
    /// Other `Project` settings as written.
    pub(super) project: Vec<String>,
    pub(super) tables: Vec<Table>,
    pub(super) refs: Vec<Ref>,
    pub(super) groups: Vec<Group>,
    /// Blocks Cardinal cannot model, as written.
    pub(super) blocks: Vec<String>,
    pub(super) warnings: Vec<String>,
}

#[derive(Default)]
pub(super) struct Table {
    pub(super) name: String,
    pub(super) alias: Option<String>,
    pub(super) color: Option<String>,
    pub(super) note: String,
    pub(super) columns: Vec<Column>,
    pub(super) indexes: Vec<Index>,
    pub(super) checks: Option<String>,
}

#[derive(Default)]
pub(super) struct Column {
    pub(super) name: String,
    pub(super) data_type: String,
    pub(super) primary_key: bool,
    pub(super) increment: bool,
    pub(super) unique: bool,
    /// `Some(true)` for `not null`, `Some(false)` for `null`.
    pub(super) not_null: Option<bool>,
    /// SQL text of the default expression.
    pub(super) default: Option<String>,
    pub(super) note: String,
    pub(super) line: usize,
}

pub(super) struct Index {
    pub(super) columns: Vec<String>,
    /// Whether one of the parts is an expression rather than a column.
    pub(super) expression: bool,
    pub(super) primary_key: bool,
    pub(super) unique: bool,
    pub(super) name: String,
    /// The whole line as written.
    pub(super) source: String,
    pub(super) line: usize,
}

#[derive(Clone, Default)]
pub(super) struct Endpoint {
    pub(super) table: String,
    pub(super) columns: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Relation {
    ManyToOne,
    OneToMany,
    OneToOne,
    ManyToMany,
}

pub(super) struct Ref {
    pub(super) name: String,
    pub(super) left: Endpoint,
    pub(super) right: Endpoint,
    pub(super) relation: Relation,
    pub(super) on_delete: String,
    pub(super) on_update: String,
    pub(super) line: usize,
}

pub(super) struct Group {
    pub(super) name: String,
    pub(super) color: Option<String>,
    pub(super) note: String,
    pub(super) tables: Vec<String>,
    pub(super) line: usize,
}

/// One entry of a `[...]` list: `key`, or `key: value`.
struct Setting {
    /// The words before the colon, lower case and single spaced.
    key: String,
    value: Vec<Token>,
    line: usize,
}

impl Setting {
    /// The value's decoded text, words joined by one space.
    fn text(&self) -> String {
        let words: Vec<&str> = self.value.iter().map(|t| t.value.as_str()).collect();
        words.join(" ")
    }
}

struct Parser<'a> {
    source: &'a str,
    tokens: Vec<Token>,
    position: usize,
    document: Document,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn peek_is(&self, punct: &str) -> bool {
        self.peek().is_some_and(|t| t.is(punct))
    }

    fn next_is(&self, punct: &str) -> bool {
        self.tokens
            .get(self.position + 1)
            .is_some_and(|t| t.is(punct))
    }

    /// Line of the current token, or of the last one at the end of the text.
    fn line(&self) -> usize {
        self.peek()
            .or_else(|| self.tokens.last())
            .map_or(1, |t| t.line)
    }

    fn next(&mut self) -> Result<Token, ReverseError> {
        let token = self
            .peek()
            .cloned()
            .ok_or_else(|| syntax(self.line(), tr!("reverse.dbml.unexpected_end")))?;
        self.position += 1;
        Ok(token)
    }

    fn eat(&mut self, punct: &str) -> bool {
        let found = self.peek_is(punct);
        self.position += usize::from(found);
        found
    }

    fn expected(&self, what: &str) -> ReverseError {
        let found = self.peek().map_or_else(
            || tr!("reverse.dbml.end_of_file").to_string(),
            |t| t.value.clone(),
        );
        syntax(
            self.line(),
            tr!("reverse.dbml.expected", what = what, found = found),
        )
    }

    fn expect(&mut self, punct: &str) -> Result<(), ReverseError> {
        if self.eat(punct) {
            return Ok(());
        }
        Err(self.expected(&format!("\"{punct}\"")))
    }

    fn name(&mut self) -> Result<String, ReverseError> {
        if !self.peek().is_some_and(Token::is_name) {
            return Err(self.expected(tr!("reverse.dbml.a_name")));
        }
        Ok(self.next()?.value)
    }

    /// `name` or `schema.name`; the default `public` schema is dropped.
    fn path(&mut self) -> Result<String, ReverseError> {
        let mut parts = vec![self.name()?];
        while self.eat(".") {
            parts.push(self.name()?);
        }
        Ok(join_path(&parts))
    }

    /// The source text between two byte offsets.
    fn slice(&self, start: usize, end: usize) -> &str {
        self.source.get(start..end).unwrap_or_default()
    }

    fn settings(&mut self) -> Result<Vec<Setting>, ReverseError> {
        let mut out = Vec::new();
        if !self.eat("[") {
            return Ok(out);
        }
        loop {
            let line = self.line();
            let mut key = Vec::new();
            while self.peek().is_some_and(|t| t.kind == Kind::Word) {
                key.push(self.next()?.value.to_ascii_lowercase());
            }
            if key.is_empty() {
                return Err(self.expected(tr!("reverse.dbml.a_setting")));
            }
            let mut value = Vec::new();
            if self.eat(":") {
                let mut depth = 0usize;
                while let Some(token) = self.peek() {
                    if depth == 0 && (token.is(",") || token.is("]")) {
                        break;
                    }
                    if token.is("(") {
                        depth += 1;
                    } else if token.is(")") {
                        depth = depth.saturating_sub(1);
                    }
                    value.push(self.next()?);
                }
                if value.is_empty() {
                    return Err(self.expected(tr!("reverse.dbml.a_value")));
                }
            }
            out.push(Setting {
                key: key.join(" "),
                value,
                line,
            });
            if !self.eat(",") {
                self.expect("]")?;
                return Ok(out);
            }
        }
    }

    fn ignored(&mut self, setting: &Setting) {
        self.document.warnings.push(tr!(
            "reverse.dbml.setting_ignored",
            line = setting.line,
            setting = setting.key
        ));
    }

    /// `Note: '...'` or `Note { '...' }`, with the keyword already read.
    fn note(&mut self) -> Result<String, ReverseError> {
        let braces = !self.eat(":");
        if braces {
            self.expect("{")?;
        }
        if !self.peek().is_some_and(|t| t.kind == Kind::Text) {
            return Err(self.expected(tr!("reverse.dbml.a_string")));
        }
        let text = self.next()?.value;
        if braces {
            self.expect("}")?;
        }
        Ok(text)
    }

    fn at_note(&self) -> bool {
        self.peek().is_some_and(|t| t.word("note")) && (self.next_is(":") || self.next_is("{"))
    }

    /// Skips a `{ ... }` block, whatever is before the brace, and returns the byte offset after it.
    fn skip_block(&mut self) -> Result<usize, ReverseError> {
        let line = self.line();
        while !self.peek_is("{") {
            self.next()?;
        }
        let mut depth = 0usize;
        loop {
            let token = self
                .next()
                .map_err(|_| syntax(line, tr!("reverse.dbml.unclosed_block")))?;
            if token.is("{") {
                depth += 1;
            } else if token.is("}") {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Ok(token.end);
                }
            }
        }
    }

    fn project(&mut self) -> Result<(), ReverseError> {
        if !self.peek_is("{") {
            self.document.name = self.name()?;
        }
        self.expect("{")?;
        while !self.eat("}") {
            if self.at_note() {
                self.position += 1;
                self.document.note = self.note()?;
                continue;
            }
            let start = self.peek().map_or(0, |t| t.start);
            let key = self.name()?;
            self.expect(":")?;
            let value = self.next()?;
            if key.eq_ignore_ascii_case("database_type") {
                self.document.database_type = Some(value.value);
            } else {
                let line = self.slice(start, value.end).to_string();
                self.document.project.push(line);
            }
        }
        Ok(())
    }

    fn table(&mut self) -> Result<(), ReverseError> {
        let mut table = Table {
            name: self.path()?,
            ..Default::default()
        };
        if self.peek().is_some_and(|t| t.word("as")) {
            self.position += 1;
            table.alias = Some(self.name()?);
        }
        for setting in self.settings()? {
            match setting.key.as_str() {
                "headercolor" => table.color = Some(setting.text()),
                "note" => table.note = setting.text(),
                _ => self.ignored(&setting),
            }
        }
        self.expect("{")?;
        while !self.eat("}") {
            if self.peek().is_none() {
                return Err(syntax(self.line(), tr!("reverse.dbml.unclosed_block")));
            }
            if self.at_note() {
                self.position += 1;
                table.note = self.note()?;
            } else if self.peek().is_some_and(|t| t.word("indexes")) && self.next_is("{") {
                self.position += 2;
                while !self.eat("}") {
                    table.indexes.push(self.index()?);
                }
            } else if self.peek().is_some_and(|t| t.word("checks")) && self.next_is("{") {
                let open = self.tokens.get(self.position + 1).map_or(0, |t| t.end);
                let line = self.line();
                let end = self.skip_block()?;
                let body = self.slice(open, end.saturating_sub(1));
                table.checks = Some(body.trim_matches(['\r', '\n']).trim_end().to_string());
                self.document
                    .warnings
                    .push(tr!("reverse.dbml.checks_kept", line = line));
            } else if self.peek_is("~") {
                let line = self.line();
                self.position += 1;
                let name = self.name()?;
                self.document.warnings.push(tr!(
                    "reverse.dbml.partial_ignored",
                    line = line,
                    name = name
                ));
            } else {
                let column = self.column(&table.name)?;
                table.columns.push(column);
            }
        }
        self.document.tables.push(table);
        Ok(())
    }

    fn column(&mut self, table: &str) -> Result<Column, ReverseError> {
        let line = self.line();
        let mut column = Column {
            name: self.name()?,
            line,
            ..Default::default()
        };
        // The type shares the column's line, which is what keeps a missing one from taking the next column's name.
        if !self.peek().is_some_and(|t| t.is_name() && t.line == line) {
            return Err(syntax(
                line,
                tr!("reverse.dbml.no_type", column = column.name),
            ));
        }
        column.data_type = self.data_type()?;
        for setting in self.settings()? {
            match setting.key.as_str() {
                "pk" | "primary key" => column.primary_key = true,
                "increment" => column.increment = true,
                "unique" => column.unique = true,
                "not null" => column.not_null = Some(true),
                "null" => column.not_null = Some(false),
                "default" => column.default = Some(default_sql(&setting.value)),
                "note" => column.note = setting.text(),
                "ref" => {
                    let left = Endpoint {
                        table: table.to_string(),
                        columns: vec![column.name.clone()],
                    };
                    let reference = self.inline_ref(&setting, left)?;
                    self.document.refs.push(reference);
                }
                _ => self.ignored(&setting),
            }
        }
        Ok(column)
    }

    fn data_type(&mut self) -> Result<String, ReverseError> {
        let first = self.next()?;
        let mut name = first.value;
        let mut end = first.end;
        while self.eat(".") {
            name.push('.');
            name.push_str(&self.name()?);
            end = self.tokens.get(self.position - 1).map_or(end, |t| t.end);
        }
        if self.peek_is("(") {
            let line = self.line();
            let start = self.next()?.start;
            let mut depth = 1usize;
            while depth > 0 {
                let token = self.next()?;
                if token.line != line {
                    return Err(syntax(line, tr!("reverse.dbml.unclosed_type")));
                }
                if token.is("(") {
                    depth += 1;
                } else if token.is(")") {
                    depth -= 1;
                }
                end = token.end;
            }
            name.push_str(self.slice(start, end));
        }
        // `int[]`: an array type, told from a settings list by the empty brackets.
        while self.peek_is("[") && self.next_is("]") {
            self.position += 2;
            name.push_str("[]");
        }
        Ok(name)
    }

    fn index(&mut self) -> Result<Index, ReverseError> {
        let line = self.line();
        let start = self.peek().map_or(0, |t| t.start);
        let mut index = Index {
            columns: Vec::new(),
            expression: false,
            primary_key: false,
            unique: false,
            name: String::new(),
            source: String::new(),
            line,
        };
        let grouped = self.eat("(");
        loop {
            let token = self.next()?;
            match token.kind {
                Kind::Word | Kind::Quoted => index.columns.push(token.value),
                Kind::Expression => index.expression = true,
                _ => return Err(syntax(token.line, tr!("reverse.dbml.bad_index"))),
            }
            if !grouped {
                break;
            }
            if !self.eat(",") {
                self.expect(")")?;
                break;
            }
        }
        for setting in self.settings()? {
            match setting.key.as_str() {
                "pk" | "primary key" => index.primary_key = true,
                "unique" => index.unique = true,
                "name" => index.name = setting.text(),
                // Kept with the line as written.
                _ => {}
            }
        }
        let end = self
            .tokens
            .get(self.position.saturating_sub(1))
            .map_or(start, |t| t.end);
        index.source = self.slice(start, end).replace(['\r', '\n'], " ");
        Ok(index)
    }

    /// `table.column` or `table.(a, b)`, each optionally with a schema.
    fn endpoint(&mut self) -> Result<Endpoint, ReverseError> {
        let mut parts = vec![self.name()?];
        let mut columns = Vec::new();
        while self.eat(".") {
            if self.eat("(") {
                loop {
                    columns.push(self.name()?);
                    if !self.eat(",") {
                        self.expect(")")?;
                        break;
                    }
                }
                break;
            }
            parts.push(self.name()?);
        }
        if columns.is_empty() {
            if parts.len() < 2 {
                return Err(self.expected("\".\""));
            }
            columns.extend(parts.pop());
        }
        Ok(Endpoint {
            table: join_path(&parts),
            columns,
        })
    }

    fn relation(&mut self) -> Result<Relation, ReverseError> {
        let relation = match self.peek().filter(|t| t.kind == Kind::Punct) {
            Some(t) if t.value == ">" => Relation::ManyToOne,
            Some(t) if t.value == "<" => Relation::OneToMany,
            Some(t) if t.value == "-" => Relation::OneToOne,
            Some(t) if t.value == "<>" => Relation::ManyToMany,
            _ => return Err(self.expected(tr!("reverse.dbml.a_relation"))),
        };
        self.position += 1;
        Ok(relation)
    }

    /// The `ref: > table.column` setting of a column, read again from its value tokens.
    fn inline_ref(&self, setting: &Setting, left: Endpoint) -> Result<Ref, ReverseError> {
        let mut parser = Parser {
            source: self.source,
            tokens: setting.value.clone(),
            position: 0,
            document: Document::default(),
        };
        let relation = parser.relation()?;
        let right = parser.endpoint()?;
        if parser.peek().is_some() {
            return Err(parser.expected("\",\""));
        }
        Ok(Ref {
            name: String::new(),
            left,
            right,
            relation,
            on_delete: String::new(),
            on_update: String::new(),
            line: setting.line,
        })
    }

    fn reference(&mut self, name: String) -> Result<(), ReverseError> {
        let line = self.line();
        let left = self.endpoint()?;
        let relation = self.relation()?;
        let right = self.endpoint()?;
        let mut reference = Ref {
            name,
            left,
            right,
            relation,
            on_delete: String::new(),
            on_update: String::new(),
            line,
        };
        // A `[` on a later line cannot belong to this ref.
        for setting in self.settings()? {
            match setting.key.as_str() {
                "delete" => reference.on_delete = setting.text(),
                "update" => reference.on_update = setting.text(),
                _ => self.ignored(&setting),
            }
        }
        self.document.refs.push(reference);
        Ok(())
    }

    fn references(&mut self) -> Result<(), ReverseError> {
        let mut name = String::new();
        if self.peek().is_some_and(Token::is_name) {
            name = self.name()?;
        }
        if self.eat(":") {
            return self.reference(name);
        }
        self.expect("{")?;
        while !self.eat("}") {
            self.reference(name.clone())?;
        }
        Ok(())
    }

    fn group(&mut self) -> Result<(), ReverseError> {
        let line = self.line();
        let mut group = Group {
            name: self.name()?,
            color: None,
            note: String::new(),
            tables: Vec::new(),
            line,
        };
        for setting in self.settings()? {
            match setting.key.as_str() {
                "color" => group.color = Some(setting.text()),
                "note" => group.note = setting.text(),
                _ => self.ignored(&setting),
            }
        }
        self.expect("{")?;
        while !self.eat("}") {
            if self.at_note() {
                self.position += 1;
                group.note = self.note()?;
            } else {
                group.tables.push(self.path()?);
            }
        }
        self.document.groups.push(group);
        Ok(())
    }

    fn run(&mut self) -> Result<(), ReverseError> {
        while let Some(token) = self.peek().cloned() {
            self.position += 1;
            if token.word("project") {
                self.project()?;
            } else if token.word("table") {
                self.table()?;
            } else if token.word("ref") {
                self.references()?;
            } else if token.word("tablegroup") {
                self.group()?;
            } else if ["enum", "note", "tablepartial", "records"]
                .iter()
                .any(|word| token.word(word))
            {
                let end = self.skip_block()?;
                let block = self.slice(token.start, end).replace("\r\n", "\n");
                self.document.blocks.push(block);
                self.document.warnings.push(tr!(
                    "reverse.dbml.block_kept",
                    line = token.line,
                    keyword = token.value
                ));
            } else {
                return Err(syntax(
                    token.line,
                    tr!("reverse.dbml.unknown_block", found = token.value),
                ));
            }
        }
        Ok(())
    }
}

fn join_path(parts: &[String]) -> String {
    match parts {
        [schema, rest @ ..] if !rest.is_empty() && schema.eq_ignore_ascii_case("public") => {
            rest.join(".")
        }
        _ => parts.join("."),
    }
}

/// The SQL text of a `default:` value: strings are quoted again, expressions and literals stay as they are.
fn default_sql(value: &[Token]) -> String {
    match value {
        [token] if token.kind == Kind::Text => format!("'{}'", token.value.replace('\'', "''")),
        _ => value.iter().map(|t| t.value.as_str()).collect(),
    }
}

pub(super) fn parse(source: &str) -> Result<Document, ReverseError> {
    let mut parser = Parser {
        source,
        tokens: lex(source)?,
        position: 0,
        document: Document::default(),
    };
    parser.run()?;
    Ok(parser.document)
}
