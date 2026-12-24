//! Block-level parser for `.prisma` files.

use super::syntax::{
    located, open_brackets, parse_attr, split_top, strip_comment, unquote, Attr, PEnum, PField,
    PModel,
};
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
    /// File and line of the datasource block already read, so a second one can be reported.
    datasource: Option<(String, usize)>,
    /// File and line where each model, view or enum name was first declared.
    declared: Vec<(String, String, usize)>,
}

impl Parsed {
    pub(super) fn new() -> Self {
        Parsed {
            provider: String::new(),
            models: Vec::new(),
            enums: Vec::new(),
            datasource: None,
            declared: Vec::new(),
        }
    }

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

/// Parses the text of the file called `file` and adds its models and enums to `parsed`; `file` is empty for unnamed text.
///
/// The first `datasource` block gives the provider; a later one is reported and ignored. Declaring a model, view or enum
/// whose name was already declared, in this file or another, is a syntax error naming both places.
///
/// `generator` blocks are skipped, `type` blocks (MongoDB composite types) are skipped with a warning,
/// and `view` blocks are read as models with a warning. Enum values follow `@map`. Returns a syntax
/// error for text outside a block, a block without a name, a missing brace, an unclosed block or a
/// field with no type.
pub(super) fn parse(
    text: &str,
    file: &str,
    parsed: &mut Parsed,
    warnings: &mut Vec<String>,
) -> Result<(), ReverseError> {
    let lines: Vec<&str> = text.lines().collect();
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
                if parsed.datasource.is_some() {
                    warnings.push(located(
                        file,
                        tr!(
                            "reverse.prisma.duplicate_datasource",
                            line = ln,
                            name = name
                        ),
                    ));
                    continue;
                }
                parsed.datasource = Some((file.to_string(), ln));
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
            "type" => warnings.push(located(
                file,
                tr!(
                    "reverse.prisma.composite_type_ignored",
                    line = ln,
                    name = name
                ),
            )),
            "enum" => {
                declare(parsed, &name, file, ln)?;
                let mut values = Vec::new();
                let mut members = Vec::new();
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
                    let Some(member) = toks.first() else {
                        continue;
                    };
                    values.push(mapped.unwrap_or_else(|| member.clone()));
                    members.push(member.clone());
                }
                parsed.enums.push(PEnum {
                    name,
                    values,
                    members,
                    file: file.to_owned(),
                });
            }
            _ => {
                declare(parsed, &name, file, ln)?;
                if kw == "view" {
                    warnings.push(located(
                        file,
                        tr!("reverse.prisma.view_as_table", line = ln, name = name),
                    ));
                }
                let (fields, block) = model_body(&name, &body)?;
                parsed.models.push(PModel {
                    name,
                    fields,
                    block,
                    doc: block_doc,
                    file: file.to_string(),
                    next: false,
                });
            }
        }
    }
    Ok(())
}

/// The fields and `@@` attributes of the numbered lines inside the braces of the model called `name`.
pub(super) fn model_body(
    name: &str,
    body: &[(usize, String)],
) -> Result<(Vec<PField>, Vec<Attr>), ReverseError> {
    let mut fields = Vec::new();
    let mut block = Vec::new();
    let mut fdoc: Vec<String> = Vec::new();
    let mut lines = body.iter();
    while let Some((line_number, raw)) = lines.next() {
        if raw.starts_with("///") {
            fdoc.push(raw.trim_start_matches('/').trim().to_string());
            continue;
        }
        let mut code = strip_comment(raw).trim().to_string();
        while open_brackets(&code) > 0 {
            let Some((_, more)) = lines.next() else {
                break;
            };
            code.push(' ');
            code.push_str(strip_comment(more).trim());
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
        let (Some(field), Some(written)) = (toks.first(), toks.get(1)) else {
            return Err(syntax(
                *line_number,
                tr!("reverse.prisma.field_no_type", field = code, name = name),
            ));
        };
        let mut ty = written.clone();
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
        let attrs = toks
            .iter()
            .skip(2)
            .filter(|t| t.starts_with('@'))
            .map(|t| parse_attr(t))
            .collect();
        fields.push(PField {
            name: field.clone(),
            ty,
            optional,
            list,
            attrs,
            doc: std::mem::take(&mut fdoc).join("\n"),
            line: *line_number,
        });
    }
    Ok((fields, block))
}

pub(super) fn declare(
    parsed: &mut Parsed,
    name: &str,
    file: &str,
    line: usize,
) -> Result<(), ReverseError> {
    if let Some((other_file, other_line)) = declared_before(parsed, name) {
        return Err(syntax(
            line,
            tr!(
                "reverse.prisma.duplicate_name",
                name = name,
                place = place(&other_file, other_line)
            ),
        ));
    }
    parsed
        .declared
        .push((name.to_string(), file.to_string(), line));
    Ok(())
}

fn declared_before(parsed: &Parsed, name: &str) -> Option<(String, usize)> {
    parsed
        .declared
        .iter()
        .find(|(declared, _, _)| declared == name)
        .map(|(_, file, line)| (file.clone(), *line))
}

fn place(file: &str, line: usize) -> String {
    if file.is_empty() {
        format!("{line}")
    } else {
        format!("{file}:{line}")
    }
}
