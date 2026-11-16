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
pub(crate) fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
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
        let c = chars[i];
        let (l0, c0) = (line, col);
        let push = |out: &mut Vec<Token>, tok| {
            out.push(Token {
                tok,
                line: l0,
                col: c0,
            })
        };
        if c.is_whitespace() || c == '\u{feff}' {
            bump!();
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                bump!();
            }
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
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
        if c == '"' {
            bump!();
            let mut s = String::new();
            let mut closed = false;
            while i < chars.len() {
                let ch = chars[i];
                if ch == '"' {
                    bump!();
                    closed = true;
                    break;
                }
                if ch == '\n' {
                    break;
                }
                if ch == '\\' && i + 1 < chars.len() {
                    bump!();
                    let e = chars[i];
                    s.push(match e {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        other => other,
                    });
                    bump!();
                    continue;
                }
                s.push(ch);
                bump!();
            }
            if !closed {
                errs.push(ParseError::new(l0, c0, tr!("interop.dsl.unclosed_string")));
            }
            push(&mut out, Tok::Str(s));
            continue;
        }
        if c == '#' {
            bump!();
            let mut s = String::new();
            while i < chars.len() && chars[i].is_ascii_digit() {
                s.push(chars[i]);
                bump!();
            }
            match s.parse() {
                Ok(n) => push(&mut out, Tok::Index(n)),
                Err(_) => errs.push(ParseError::new(l0, c0, tr!("interop.dsl.expected_index"))),
            }
            continue;
        }
        if is_ident_char(c) {
            let mut text = String::new();
            while i < chars.len() && is_ident_char(chars[i]) {
                text.push(chars[i]);
                bump!();
            }
            push(&mut out, Tok::Ident(text));
            continue;
        }
        let tok = match c {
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
            Some(t) => push(&mut out, t),
            None => errs.push(ParseError::new(
                l0,
                c0,
                tr!("interop.dsl.unexpected_char", c = c),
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
        let (t, e) = lex("entity Customer { *código: VARCHAR(80); } // x\n\"a\\\"b\" -> -- #2");
        assert!(e.is_empty(), "{e:?}");
        let k: Vec<Tok> = t.into_iter().map(|t| t.tok).collect();
        assert_eq!(k[0], Tok::Ident("entity".into()));
        assert_eq!(k[4], Tok::Ident("código".into()));
        assert!(k.contains(&Tok::Str("a\"b".into())));
        assert!(
            k.contains(&Tok::Arrow) && k.contains(&Tok::DashDash) && k.contains(&Tok::Index(2))
        );
        assert_eq!(norm("Lógico"), "logico");
    }

    #[test]
    fn reports_bad_chars_with_position() {
        let (_, e) = lex("entity A\n  @");
        assert_eq!((e[0].line, e[0].col), (2, 3));
    }
}
