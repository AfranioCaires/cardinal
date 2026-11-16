//! Tokenizer for the text format.

use cardinal_i18n::tr;

use super::ParseError;

/// A DSL token. `Index` is a `#n` field reference in a table block; `Arrow` is `->` and `DashDash` is `--`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tok {
    Ident(String),
    Str(String),
    Index(usize),
    LBrace,
    RBrace,
    LParen,
    RParen,
    Comma,
    Semi,
    Colon,
    Star,
    Question,
    Arrow,
    DashDash,
    Eof,
}

/// A token with the 1-based line and column where it starts.
#[derive(Clone, Debug)]
pub(crate) struct Token {
    pub tok: Tok,
    pub line: usize,
    pub col: usize,
}

/// True for characters allowed in a bare word: Unicode letters and digits, and `_`.
pub(crate) fn is_ident_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// Splits `src` into tokens, ending with [`Tok::Eof`]. Comments (`//` and `/* */`) and whitespace are skipped.
///
/// Never stops at an error: unclosed strings or comments, bad `#` references and unexpected characters are
/// collected in the second return value and lexing continues, so the parser can report more.
pub(crate) fn lex(src: &str) -> (Vec<Token>, Vec<ParseError>) {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut errs = Vec::new();
    let (mut i, mut line, mut col) = (0usize, 1usize, 1usize);
    macro_rules! bump {
        () => {{
            if chars[i] == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
            i += 1;
        }};
    }
    while i < chars.len() {
        let character = chars[i];
        let (l0, c0) = (line, col);
        let push = |out: &mut Vec<Token>, tok| {
            out.push(Token {
                tok,
                line: l0,
                col: c0,
            })
        };
        if character.is_whitespace() || character == '\u{feff}' {
            bump!();
            continue;
        }
        if character == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                bump!();
            }
            continue;
        }
        if character == '/' && chars.get(i + 1) == Some(&'*') {
            bump!();
            bump!();
            let mut closed = false;
            while i < chars.len() {
                if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    bump!();
                    bump!();
                    closed = true;
                    break;
                }
                bump!();
            }
            if !closed {
                errs.push(ParseError::new(l0, c0, tr!("interop.dsl.unclosed_comment")));
            }
            continue;
        }
        if character == '"' {
            bump!();
            let mut text = String::new();
            let mut closed = false;
            while i < chars.len() {
                let quoted_char = chars[i];
                if quoted_char == '"' {
                    bump!();
                    closed = true;
                    break;
                }
                if quoted_char == '\n' {
                    break;
                }
                if quoted_char == '\\' && i + 1 < chars.len() {
                    bump!();
                    let escaped = chars[i];
                    text.push(match escaped {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        other => other,
                    });
                    bump!();
                    continue;
                }
                text.push(quoted_char);
                bump!();
            }
            if !closed {
                errs.push(ParseError::new(l0, c0, tr!("interop.dsl.unclosed_string")));
            }
            push(&mut out, Tok::Str(text));
            continue;
        }
        if character == '#' {
            bump!();
            let mut digits = String::new();
            while i < chars.len() && chars[i].is_ascii_digit() {
                digits.push(chars[i]);
                bump!();
            }
            match digits.parse() {
                Ok(index) => push(&mut out, Tok::Index(index)),
                Err(_) => errs.push(ParseError::new(l0, c0, tr!("interop.dsl.expected_index"))),
            }
            continue;
        }
        if is_ident_char(character) {
            let mut text = String::new();
            while i < chars.len() && is_ident_char(chars[i]) {
                text.push(chars[i]);
                bump!();
            }
            push(&mut out, Tok::Ident(text));
            continue;
        }
        let tok = match character {
            '{' => Some(Tok::LBrace),
            '}' => Some(Tok::RBrace),
            '(' => Some(Tok::LParen),
            ')' => Some(Tok::RParen),
            ',' => Some(Tok::Comma),
            ';' => Some(Tok::Semi),
            ':' => Some(Tok::Colon),
            '*' => Some(Tok::Star),
            '?' => Some(Tok::Question),
            '-' if chars.get(i + 1) == Some(&'>') => {
                bump!();
                Some(Tok::Arrow)
            }
            '-' if chars.get(i + 1) == Some(&'-') => {
                bump!();
                Some(Tok::DashDash)
            }
            _ => None,
        };
        bump!();
        match tok {
            Some(token) => push(&mut out, token),
            None => errs.push(ParseError::new(
                l0,
                c0,
                tr!("interop.dsl.unexpected_char", c = character),
            )),
        }
    }
    out.push(Token {
        tok: Tok::Eof,
        line,
        col,
    });
    (out, errs)
}

/// Normalizes a word for keyword comparison: lowercase, without accents.
pub(crate) use cardinal_core::text::fold as norm;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens() {
        let (tokens, errors) =
            lex("entity Customer { *código: VARCHAR(80); } // x\n\"a\\\"b\" -> -- #2");
        assert!(errors.is_empty(), "{errors:?}");
        let kinds: Vec<Tok> = tokens.into_iter().map(|t| t.tok).collect();
        assert_eq!(kinds[0], Tok::Ident("entity".into()));
        assert_eq!(kinds[4], Tok::Ident("código".into()));
        assert!(kinds.contains(&Tok::Str("a\"b".into())));
        assert!(
            kinds.contains(&Tok::Arrow)
                && kinds.contains(&Tok::DashDash)
                && kinds.contains(&Tok::Index(2))
        );
        assert_eq!(norm("Lógico"), "logico");
    }

    #[test]
    fn reports_bad_chars_with_position() {
        let (_, errors) = lex("entity A\n  @");
        assert_eq!((errors[0].line, errors[0].col), (2, 3));
    }
}
