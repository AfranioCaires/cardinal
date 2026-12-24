//! Splits DBML text into tokens, dropping comments and decoding string literals.

use cardinal_i18n::tr;

use crate::ReverseError;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Kind {
    /// A bare identifier, keyword or number.
    Word,
    /// A `"quoted"` identifier.
    Quoted,
    /// A `'...'` or `'''...'''` string.
    Text,
    /// A `` `...` `` expression.
    Expression,
    /// `#abc` or `#aabbcc`.
    Color,
    /// One punctuation character, or `<>`.
    Punct,
}

#[derive(Clone, Debug)]
pub(super) struct Token {
    pub(super) kind: Kind,
    /// The decoded content: without quotes and escapes.
    pub(super) value: String,
    /// 1-based line the token starts on.
    pub(super) line: usize,
    /// Byte range in the source, quotes included.
    pub(super) start: usize,
    pub(super) end: usize,
}

impl Token {
    pub(super) fn is(&self, punct: &str) -> bool {
        self.kind == Kind::Punct && self.value == punct
    }

    pub(super) fn word(&self, word: &str) -> bool {
        self.kind == Kind::Word && self.value.eq_ignore_ascii_case(word)
    }

    pub(super) fn is_name(&self) -> bool {
        matches!(self.kind, Kind::Word | Kind::Quoted)
    }
}

pub(super) fn syntax(line: usize, message: impl Into<String>) -> ReverseError {
    ReverseError::Syntax {
        line,
        message: message.into(),
    }
}

struct Cursor<'a> {
    text: &'a str,
    position: usize,
    line: usize,
}

impl Cursor<'_> {
    fn rest(&self) -> &str {
        self.text.get(self.position..).unwrap_or_default()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn next(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.position += character.len_utf8();
        if character == '\n' {
            self.line += 1;
        }
        Some(character)
    }

    fn eat(&mut self, prefix: &str) -> bool {
        let found = self.rest().starts_with(prefix);
        if found {
            self.position += prefix.len();
        }
        found
    }

    /// Reads up to `close`, decoding backslash escapes.
    fn quoted(&mut self, close: &str) -> Option<String> {
        let mut out = String::new();
        loop {
            if self.eat(close) {
                return Some(out);
            }
            match self.next()? {
                '\\' => match self.next()? {
                    // A backslash at the end of a line joins it to the next one.
                    '\n' => {}
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    escaped @ ('\\' | '\'' | '"' | '`') => out.push(escaped),
                    other => {
                        out.push('\\');
                        out.push(other);
                    }
                },
                other => out.push(other),
            }
        }
    }
}

/// Removes the indentation of a `'''` string whose content starts on the line after the quotes.
fn dedent(text: String) -> String {
    let Some((first, body)) = text.split_once('\n') else {
        return text;
    };
    if !first.trim().is_empty() {
        return text;
    }
    let indent = body
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start_matches([' ', '\t']).len())
        .min()
        .unwrap_or(0);
    let lines: Vec<&str> = body
        .lines()
        .map(|line| line.get(indent..).unwrap_or_default())
        .collect();
    lines.join("\n").trim_end().to_string()
}

pub(super) fn lex(text: &str) -> Result<Vec<Token>, ReverseError> {
    let mut cursor = Cursor {
        text,
        position: 0,
        line: 1,
    };
    cursor.eat("\u{feff}");
    let mut tokens = Vec::new();
    while let Some(character) = cursor.peek() {
        let (start, line) = (cursor.position, cursor.line);
        if character.is_whitespace() {
            cursor.next();
            continue;
        }
        if cursor.eat("//") {
            while cursor.peek().is_some_and(|c| c != '\n') {
                cursor.next();
            }
            continue;
        }
        if cursor.eat("/*") {
            while !cursor.eat("*/") {
                if cursor.next().is_none() {
                    return Err(syntax(line, tr!("reverse.dbml.unclosed_comment")));
                }
            }
            continue;
        }
        let unclosed = || syntax(line, tr!("reverse.dbml.unclosed_string"));
        let (kind, value) = if cursor.eat("'''") {
            let value = cursor.quoted("'''").ok_or_else(unclosed)?;
            (Kind::Text, dedent(value.replace("\r\n", "\n")))
        } else if cursor.eat("'") {
            (Kind::Text, cursor.quoted("'").ok_or_else(unclosed)?)
        } else if cursor.eat("\"") {
            (Kind::Quoted, cursor.quoted("\"").ok_or_else(unclosed)?)
        } else if cursor.eat("`") {
            (Kind::Expression, cursor.quoted("`").ok_or_else(unclosed)?)
        } else if cursor.eat("<>") {
            (Kind::Punct, "<>".to_string())
        } else if character == '#' {
            cursor.next();
            while cursor.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
                cursor.next();
            }
            let value = text.get(start..cursor.position).unwrap_or_default();
            (Kind::Color, value.to_string())
        } else if character.is_alphanumeric() || character == '_' {
            let number = character.is_ascii_digit();
            loop {
                let mut ahead = cursor.rest().chars();
                match (ahead.next(), ahead.next()) {
                    (Some(c), _) if c.is_alphanumeric() || c == '_' => {}
                    (Some('.'), Some(c)) if number && c.is_ascii_digit() => {}
                    _ => break,
                }
                cursor.next();
            }
            let value = text.get(start..cursor.position).unwrap_or_default();
            (Kind::Word, value.to_string())
        } else {
            cursor.next();
            (Kind::Punct, character.to_string())
        };
        tokens.push(Token {
            kind,
            value,
            line,
            start,
            end: cursor.position,
        });
    }
    Ok(tokens)
}
