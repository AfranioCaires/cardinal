//! Block-level parser for `.prisma` files.

use super::syntax::{parse_attr, split_top, strip_comment, unquote, PEnum, PField, PModel};
use crate::ReverseError;
use cardinal_i18n::tr;
use cardinal_sql::Dialect;

pub(super) fn syntax(line: usize, message: impl Into<String>) -> ReverseError {
    ReverseError::Syntax {
        line,
        message: message.into(),
    }
}

/// The parts of the schema the importer uses.
pub(super) struct Parsed {
    /// Provider named in the `datasource` block, lower case as written; empty when absent.
    pub(super) provider: String,
    pub(super) models: Vec<PModel>,
    pub(super) enums: Vec<PEnum>,
}

impl Parsed {
    /// The SQL dialect of the provider; providers without a mapping of their own get [`Dialect::Generic`].
    pub(super) fn dialect(&self) -> Dialect {
        match self.provider.as_str() {
            "postgresql" | "postgres" | "cockroachdb" => Dialect::PostgreSql,
            "mysql" => Dialect::MySql,
            "sqlserver" => Dialect::SqlServer,
            _ => Dialect::Generic,
        }
    }
}

/// Parses `text` into models, enums and the datasource provider.
///
/// `generator` blocks are skipped, `type` blocks (MongoDB composite types) are skipped with a warning,
/// and `view` blocks are read as models with a warning. Enum values follow `@map`. Returns a syntax
/// error for text outside a block, a block without a name, a missing brace, an unclosed block or a
/// field with no type.
pub(super) fn parse(text: &str, warnings: &mut Vec<String>) -> Result<Parsed, ReverseError> {
    let lines: Vec<&str> = text.lines().collect();
    let mut parsed = Parsed {
        provider: String::new(),
        models: Vec::new(),
        enums: Vec::new(),
    };
    let mut doc: Vec<String> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let raw = lines[i].trim();
        let ln = i + 1;
        i += 1;
        if raw.starts_with("///") {
            doc.push(raw.trim_start_matches('/').trim().to_string());
            continue;
        }
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let kw = words[0];
        if !matches!(
            kw,
            "model" | "enum" | "datasource" | "generator" | "type" | "view"
        ) {
            return Err(syntax(
                ln,
                tr!("reverse.prisma.expected_block", found = words.join(" ")),
            ));
        }
        if words.len() < 2 {
            return Err(syntax(ln, tr!("reverse.prisma.no_name", kw = kw)));
        }
        let name = words[1].trim_end_matches('{').to_string();
        let mut opened = line.ends_with('{');
        let mut body: Vec<(usize, String)> = Vec::new();
        let mut closed = false;
        while i < lines.len() {
            let trimmed = lines[i].trim();
            let line_number = i + 1;
            i += 1;
            if !opened {
                if trimmed == "{" {
                    opened = true;
                    continue;
                }
                if trimmed.is_empty() {
                    continue;
                }
                return Err(syntax(
                    line_number,
                    tr!("reverse.prisma.expected_brace", kw = kw, name = name),
                ));
            }
            if strip_comment(trimmed).trim() == "}" {
                closed = true;
                break;
            }
            body.push((line_number, trimmed.to_string()));
        }
        if !closed {
            return Err(syntax(
                ln,
                tr!("reverse.prisma.unclosed_block", kw = kw, name = name),
            ));
        }
        let block_doc = std::mem::take(&mut doc).join("\n");
        match kw {
            "datasource" => {
                for (_, text) in &body {
                    let text = strip_comment(text);
                    if let Some((k, v)) = text.split_once('=') {
                        if k.trim() == "provider" {
                            parsed.provider = unquote(v);
                        }
                    }
                }
            }
            "generator" => {}
            "type" => warnings.push(tr!(
                "reverse.prisma.composite_type_ignored",
                line = ln,
                name = name
            )),
            "enum" => {
                let mut values = Vec::new();
                for (_, raw) in &body {
                    let text = strip_comment(raw).trim();
                    if text.is_empty() || text.starts_with("@@") {
                        continue;
                    }
                    let toks = split_top(text, char::is_whitespace);
                    let mapped = toks
                        .iter()
                        .skip(1)
                        .map(|t| parse_attr(t))
                        .find(|a| a.name == "map")
                        .and_then(|a| a.arg("name", Some(0)).map(unquote));
                    values.push(mapped.unwrap_or_else(|| toks[0].clone()));
                }
                parsed.enums.push(PEnum { name, values });
            }
            _ => {
                if kw == "view" {
                    warnings.push(tr!("reverse.prisma.view_as_table", line = ln, name = name));
                }
                let mut fields = Vec::new();
                let mut block = Vec::new();
                let mut fdoc: Vec<String> = Vec::new();
                let mut j = 0;
                while j < body.len() {
                    let (line_number, raw) = (body[j].0, body[j].1.clone());
                    j += 1;
                    if raw.starts_with("///") {
                        fdoc.push(raw.trim_start_matches('/').trim().to_string());
                        continue;
                    }
                    let mut code = strip_comment(&raw).trim().to_string();
                    let depth = |s: &str| {
                        s.chars().filter(|c| matches!(c, '(' | '[')).count() as i64
                            - s.chars().filter(|c| matches!(c, ')' | ']')).count() as i64
                    };
                    while depth(&code) > 0 && j < body.len() {
                        code.push(' ');
                        code.push_str(strip_comment(&body[j].1).trim());
                        j += 1;
                    }
                    if code.is_empty() {
                        continue;
                    }
                    if code.starts_with("@@") {
                        for token in split_top(&code, char::is_whitespace) {
                            block.push(parse_attr(&token));
                        }
                        fdoc.clear();
                        continue;
                    }
                    let toks = split_top(&code, char::is_whitespace);
                    if toks.len() < 2 {
                        return Err(syntax(
                            line_number,
                            tr!("reverse.prisma.field_no_type", field = toks[0], name = name),
                        ));
                    }
                    let mut ty = toks[1].clone();
                    let mut optional = false;
                    let mut list = false;
                    if let Some(stripped) = ty.strip_suffix('?') {
                        ty = stripped.to_string();
                        optional = true;
                    }
                    if let Some(text) = ty.strip_suffix("[]") {
                        ty = text.to_string();
                        list = true;
                    }
                    let attrs = toks[2..]
                        .iter()
                        .filter(|t| t.starts_with('@'))
                        .map(|t| parse_attr(t))
                        .collect();
                    fields.push(PField {
                        name: toks[0].clone(),
                        ty,
                        optional,
                        list,
                        attrs,
                        doc: std::mem::take(&mut fdoc).join("\n"),
                        line: line_number,
                    });
                }
                parsed.models.push(PModel {
                    name,
                    fields,
                    block,
                    doc: block_doc,
                });
            }
        }
    }
    Ok(parsed)
}
