//! Lexers for SQL DDL and Prisma schemas, matching keywords case-insensitively.
use super::*;

pub(super) const SQL_KEYWORDS: &[&str] = &[
    "CREATE",
    "TABLE",
    "ALTER",
    "ADD",
    "DROP",
    "COLUMN",
    "RENAME",
    "TO",
    "CONSTRAINT",
    "INDEX",
    "ON",
    "DELETE",
    "UPDATE",
    "CASCADE",
    "RESTRICT",
    "SET",
    "NULL",
    "NOT",
    "NO",
    "ACTION",
    "DEFAULT",
    "IF",
    "EXISTS",
    "COMMENT",
    "IS",
    "INSERT",
    "INTO",
    "VALUES",
    "SELECT",
    "FROM",
    "WHERE",
    "AND",
    "OR",
    "JOIN",
    "LEFT",
    "RIGHT",
    "INNER",
    "OUTER",
    "GROUP",
    "ORDER",
    "HAVING",
    "LIMIT",
    "DISTINCT",
    "BEGIN",
    "COMMIT",
    "PRAGMA",
    "AUTO_INCREMENT",
    "AUTOINCREMENT",
    "IDENTITY",
    "GENERATED",
    "BY",
    "AS",
    "MODIFY",
    "TYPE",
    "GO",
    "USE",
    "DATABASE",
    "SCHEMA",
    "VIEW",
    "CHECK",
    "ENGINE",
    "WITH",
    "ALWAYS",
    "COUNT",
    "SUM",
    "AVG",
    "MIN",
    "MAX",
    "LIKE",
    "IN",
    "BETWEEN",
    "ASC",
    "DESC",
];

pub(super) const SQL_KEYS: &[&str] = &["PRIMARY", "FOREIGN", "KEY", "REFERENCES", "UNIQUE"];

pub(super) const SQL_TYPES: &[&str] = &[
    "INT",
    "INTEGER",
    "SMALLINT",
    "BIGINT",
    "TINYINT",
    "MEDIUMINT",
    "SERIAL",
    "BIGSERIAL",
    "DECIMAL",
    "NUMERIC",
    "REAL",
    "FLOAT",
    "DOUBLE",
    "PRECISION",
    "MONEY",
    "CHAR",
    "VARCHAR",
    "NCHAR",
    "NVARCHAR",
    "VARYING",
    "CHARACTER",
    "TEXT",
    "NTEXT",
    "CLOB",
    "BLOB",
    "BYTEA",
    "BINARY",
    "VARBINARY",
    "DATE",
    "TIME",
    "TIMESTAMP",
    "DATETIME",
    "DATETIME2",
    "INTERVAL",
    "YEAR",
    "BOOLEAN",
    "BOOL",
    "BIT",
    "UUID",
    "JSON",
    "JSONB",
    "XML",
];

pub(super) fn sql_spans(text: &str) -> Vec<(Range<usize>, Kind)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &text[i..];
        let Some(character) = rest.chars().next() else {
            break;
        };
        if rest.starts_with("--") || rest.starts_with("//") {
            let end = rest.find('\n').map_or(bytes.len(), |e| i + e);
            out.push((i..end, Kind::Comment));
            i = end;
            continue;
        }
        if let Some(body) = rest.strip_prefix("/*") {
            let end = body.find("*/").map_or(bytes.len(), |e| i + 2 + e + 2);
            out.push((i..end, Kind::Comment));
            i = end;
            continue;
        }
        match character {
            '\'' => {
                let end = quoted_end(text, i, b'\'');
                out.push((i..end, Kind::Str));
                i = end;
                continue;
            }
            '"' | '`' => {
                i = quoted_end(text, i, character as u8);
                continue;
            }
            '[' => {
                i = rest.find(']').map_or(bytes.len(), |e| i + e + 1);
                continue;
            }
            _ => {}
        }
        if character.is_ascii_digit() {
            let len = rest
                .find(|ch: char| !(ch.is_ascii_digit() || ch == '.'))
                .unwrap_or(rest.len());
            out.push((i..i + len, Kind::Card));
            i += len;
            continue;
        }
        if is_word(character) {
            let len = word_len(rest);
            let up = rest[..len].to_ascii_uppercase();
            let kind = classify(
                &up,
                &[
                    (SQL_KEYS, Kind::Key),
                    (SQL_TYPES, Kind::Type),
                    (SQL_KEYWORDS, Kind::Keyword),
                ],
            );
            if let Some(k) = kind {
                out.push((i..i + len, k));
            }
            i += len;
            continue;
        }
        i += character.len_utf8();
    }
    out
}

pub(super) const PRISMA_KEYWORDS: &[&str] = &[
    "model",
    "enum",
    "datasource",
    "generator",
    "type",
    "view",
    "native_enum",
    "namespace",
    "extension",
];

pub(super) fn prisma_spans(text: &str) -> Vec<(Range<usize>, Kind)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut depth = 0usize;
    let mut nth = 0usize;
    while i < bytes.len() {
        let rest = &text[i..];
        let Some(character) = rest.chars().next() else {
            break;
        };
        if character == '\n' {
            nth = 0;
            i += 1;
            continue;
        }
        if rest.starts_with("//") {
            let end = rest.find('\n').map_or(bytes.len(), |e| i + e);
            out.push((i..end, Kind::Comment));
            i = end;
            continue;
        }
        if character == '"' || character == '`' {
            let end = quoted_end(text, i, character as u8);
            out.push((i..end, Kind::Str));
            i = end;
            continue;
        }
        if character == '@' {
            let at = rest.bytes().take_while(|x| *x == b'@').count();
            let len = at + word_len(&rest[at..]);
            let len = len + rest[len..].strip_prefix('.').map_or(0, |r| 1 + word_len(r));
            out.push((i..i + len, Kind::Key));
            nth = 2;
            i += len;
            continue;
        }
        if character.is_ascii_digit() {
            let len = rest
                .find(|ch: char| !(ch.is_ascii_digit() || ch == '.'))
                .unwrap_or(rest.len());
            out.push((i..i + len, Kind::Card));
            i += len;
            continue;
        }
        if is_word(character) {
            let len = word_len(rest);
            let w = &rest[..len];
            if depth > 0 && nth == 1 {
                let extra = rest[len..]
                    .find(|ch: char| ch != '?' && ch != '[' && ch != ']')
                    .unwrap_or(rest.len() - len);
                out.push((i..i + len + extra, Kind::Type));
                nth += 1;
                i += len + extra;
                continue;
            }
            let kind = match w {
                _ if depth == 0 && PRISMA_KEYWORDS.contains(&w) => Some(Kind::Keyword),
                "true" | "false" => Some(Kind::Card),
                _ => None,
            };
            if let Some(k) = kind {
                out.push((i..i + len, k));
            }
            nth += 1;
            i += len;
            continue;
        }
        match character {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += character.len_utf8();
    }
    out
}
