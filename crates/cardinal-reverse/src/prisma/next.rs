//! Prisma 8 syntax, read into the same structures as Prisma 7.
//!
//! Storage is part of the type (`String(storage: varchar, length: 255)`), defaults are database defaults written as
//! tagged literals, client-generated values use `@onCreate` / `@onUpdate`, and models may sit in `namespace` blocks.
//! Prisma 8 names no database in the schema, so types are PostgreSQL's.
// https://www.prisma.io/docs, "Coming from Prisma ORM 7" (v8.0.0-rc.12).

use cardinal_core::model::{Complement, PRISMA_GENERATED_NOTE, PRISMA_UPDATED_NOTE};
use cardinal_i18n::tr;

use super::parse::{declare, model_body, syntax, Parsed};
use super::syntax::{
    located, open_brackets, parse_attr, split_top, strip_comment, unquote, PEnum, PField, PModel,
    Quotes,
};
use crate::schema::SchemaColumn;
use crate::ReverseError;

type Lines = [(usize, String)];

/// Parses the text of the file called `file` and adds its models and enums to `parsed`.
///
/// `datasource`, `generator` and `extension` blocks are skipped. Returns a syntax error for text outside a block, a
/// missing brace or name, an unclosed block, literal or bracket, and a field with no type.
pub(super) fn parse(
    text: &str,
    file: &str,
    parsed: &mut Parsed,
    warnings: &mut Vec<String>,
) -> Result<(), ReverseError> {
    let lines: Vec<(usize, String)> = text
        .lines()
        .enumerate()
        .map(|(i, line)| (i + 1, line.trim().to_string()))
        .collect();
    blocks(&lines, file, parsed, warnings)
}

fn blocks(
    lines: &Lines,
    file: &str,
    parsed: &mut Parsed,
    warnings: &mut Vec<String>,
) -> Result<(), ReverseError> {
    let mut doc: Vec<String> = Vec::new();
    let mut rest = lines.iter();
    while let Some((line_number, raw)) = rest.next() {
        if raw.starts_with("///") {
            doc.push(raw.trim_start_matches('/').trim().to_string());
            continue;
        }
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let (header, after) = match line.split_once('{') {
            Some((header, after)) => (header, Some(after)),
            None => (line, None),
        };
        let mut words = header.split_whitespace();
        let keyword = words.next().unwrap_or_default();
        if !matches!(
            keyword,
            "model"
                | "view"
                | "enum"
                | "native_enum"
                | "namespace"
                | "type"
                | "types"
                | "datasource"
                | "generator"
                | "extension"
        ) {
            return Err(syntax(
                *line_number,
                tr!("reverse.prisma.expected_block_next", found = line),
            ));
        }
        let name = words.next().unwrap_or_default().to_string();
        if name.is_empty() && keyword != "types" {
            return Err(syntax(
                *line_number,
                tr!("reverse.prisma.no_name", kw = keyword),
            ));
        }
        let after = match after {
            Some(after) => after.to_string(),
            None => rest
                .by_ref()
                .map(|(_, next)| strip_comment(next).trim())
                .find(|next| !next.is_empty())
                .and_then(|next| next.strip_prefix('{'))
                .ok_or_else(|| {
                    syntax(
                        *line_number,
                        tr!("reverse.prisma.expected_brace", kw = keyword, name = name),
                    )
                })?
                .to_string(),
        };
        let body = body(*line_number, after, &mut rest)?.ok_or_else(|| {
            syntax(
                *line_number,
                tr!("reverse.prisma.unclosed_block", kw = keyword, name = name),
            )
        })?;
        let block_doc = std::mem::take(&mut doc).join("\n");
        match keyword {
            "namespace" => {
                warnings.push(located(
                    file,
                    tr!(
                        "reverse.prisma.namespace_ignored",
                        line = line_number,
                        name = name
                    ),
                ));
                blocks(&body, file, parsed, warnings)?;
            }
            "type" => warnings.push(located(
                file,
                tr!(
                    "reverse.prisma.composite_type_ignored",
                    line = line_number,
                    name = name
                ),
            )),
            "enum" | "native_enum" => {
                declare(parsed, &name, file, *line_number)?;
                parsed.enums.push(read_enum(name, file, &body));
            }
            "model" | "view" => {
                declare(parsed, &name, file, *line_number)?;
                if keyword == "view" {
                    warnings.push(located(
                        file,
                        tr!(
                            "reverse.prisma.view_as_table",
                            line = line_number,
                            name = name
                        ),
                    ));
                }
                check_brackets(&body)?;
                let (mut fields, block) = model_body(&name, &body)?;
                for field in &mut fields {
                    unqualify(field);
                }
                parsed.models.push(PModel {
                    name,
                    fields,
                    block,
                    doc: block_doc,
                    file: file.to_string(),
                    next: true,
                });
            }
            _ => {}
        }
    }
    Ok(())
}

/// The numbered lines up to the brace closing a block, starting with `first`, what follows the opening brace on its
/// line; `None` when the text ends before it.
fn body<'a>(
    opening_line: usize,
    first: String,
    rest: &mut impl Iterator<Item = &'a (usize, String)>,
) -> Result<Option<Vec<(usize, String)>>, ReverseError> {
    let mut body = Vec::new();
    let mut depth = 1usize;
    let mut current = Some((opening_line, first));
    while let Some((line_number, raw)) = current {
        if raw.starts_with("///") {
            body.push((line_number, raw));
        } else {
            let code = strip_comment(&raw);
            let mut quotes = Quotes::default();
            for (i, character) in code.char_indices() {
                if quotes.covers(character) {
                    continue;
                }
                match character {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                if depth > 0 {
                    continue;
                }
                let after = code.get(i + 1..).unwrap_or_default().trim();
                if !after.is_empty() {
                    return Err(syntax(
                        line_number,
                        tr!("reverse.prisma.expected_block_next", found = after),
                    ));
                }
                let before = code.get(..i).unwrap_or_default().trim();
                if !before.is_empty() {
                    body.push((line_number, before.to_string()));
                }
                return Ok(Some(body));
            }
            if quotes.open() {
                return Err(syntax(
                    line_number,
                    tr!("reverse.prisma.unbalanced", text = code.trim()),
                ));
            }
            if !code.trim().is_empty() {
                body.push((line_number, code.trim().to_string()));
            }
        }
        current = rest.next().cloned();
    }
    Ok(None)
}

/// Fails on the line that opens a bracket the block never closes, or closes one it never opened.
fn check_brackets(body: &Lines) -> Result<(), ReverseError> {
    let mut depth = 0;
    let mut opened = (0, "");
    for (line_number, line) in body.iter().filter(|(_, line)| !line.starts_with("///")) {
        if depth == 0 {
            opened = (*line_number, line);
        }
        depth += open_brackets(line);
        if depth < 0 {
            break;
        }
    }
    if depth == 0 {
        return Ok(());
    }
    Err(syntax(
        opened.0,
        tr!("reverse.prisma.unbalanced", text = opened.1),
    ))
}

/// Reads `ADMIN USER` and `ADMIN = "admin"` members, on one line or several.
fn read_enum(name: String, file: &str, body: &Lines) -> PEnum {
    let mut tokens = Vec::new();
    for (_, line) in body {
        if line.starts_with("///") || line.starts_with("@@") {
            continue;
        }
        let mut spaced = String::new();
        let mut quotes = Quotes::default();
        for character in line.chars() {
            if !quotes.covers(character) && character == '=' {
                spaced.push_str(" = ");
            } else {
                spaced.push(character);
            }
        }
        tokens.extend(split_top(&spaced, |c| c.is_whitespace() || c == ','));
    }
    let mut members = Vec::new();
    let mut values = Vec::new();
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
        if token.starts_with('@') {
            let attr = parse_attr(&token);
            if let (Some(value), Some(mapped)) = (values.last_mut(), attr.arg("name", Some(0))) {
                *value = unquote(mapped);
            }
            continue;
        }
        let value = match tokens.next_if(|next| next == "=") {
            Some(_) => tokens.next().map(|value| string_literal(&value)),
            None => None,
        };
        values.push(value.unwrap_or_else(|| token.clone()));
        members.push(token);
    }
    PEnum {
        name,
        values,
        members,
        file: file.to_string(),
    }
}

/// Drops the namespace of a relation type such as `billing.Invoice`; `pg.`, `temporal.` and `citext.` are real types.
fn unqualify(field: &mut PField) {
    let Some((namespace, name)) = field.ty.split_once('.') else {
        return;
    };
    if !matches!(namespace, "pg" | "temporal" | "citext") && !namespace.contains('(') {
        field.ty = name.to_string();
    }
}

/// The column of a scalar field, and the notes on values Prisma generates for it.
///
/// Enums that were used are recorded in `used_enums` for the caller to warn about.
pub(super) fn column<'a>(
    parsed: &'a Parsed,
    p_model: &PModel,
    p_field: &PField,
    used_enums: &mut Vec<&'a str>,
    warnings: &mut Vec<String>,
) -> (SchemaColumn, Vec<String>) {
    let ty = parse_attr(&p_field.ty);
    let enum_name = match ty.name.as_str() {
        "pg.enum" => ty.arg("name", Some(0)).unwrap_or_default(),
        name => name,
    };
    let p_enum = parsed.enums.iter().find(|e| e.name == enum_name);
    let mut extra = String::new();
    let mut data_type = match p_enum {
        Some(p_enum) => {
            if !used_enums.contains(&p_enum.name.as_str()) {
                used_enums.push(&p_enum.name);
            }
            let width = p_enum.values.iter().map(|v| v.chars().count()).max();
            let values: Vec<String> = p_enum.values.iter().map(|v| sql_string(v)).collect();
            extra = format!("CHECK ({} IN ({}))", p_field.db_name(), values.join(", "));
            format!("VARCHAR({})", width.unwrap_or(1).max(1))
        }
        None => sql_type(&p_field.ty).unwrap_or_else(|| {
            warnings.push(located(
                &p_model.file,
                tr!(
                    "reverse.prisma.unknown_type",
                    line = p_field.line,
                    ty = p_field.ty,
                    model = p_model.name,
                    field = p_field.name
                ),
            ));
            p_field.ty.clone()
        }),
    };

    let mut notes = Vec::new();
    let mut default = (ty.name == "temporal.CreatedAt").then(|| "CURRENT_TIMESTAMP".to_string());
    let value = p_field
        .attr("default")
        .and_then(|a| a.arg("value", Some(0)))
        .map(str::trim);
    match value {
        Some("autoincrement()") => match data_type.as_str() {
            "SMALLINT" => data_type = "SMALLSERIAL".into(),
            "INTEGER" => data_type = "SERIAL".into(),
            "BIGINT" => data_type = "BIGSERIAL".into(),
            _ => extra = "GENERATED BY DEFAULT AS IDENTITY".into(),
        },
        Some("now()") => default = Some("CURRENT_TIMESTAMP".into()),
        Some(text) if generated(text) => notes.push(format!("{PRISMA_GENERATED_NOTE}{text}")),
        // Scalar list defaults have no form the model keeps.
        Some(text) if text.starts_with('[') => {}
        Some(text) => {
            let member = p_enum.and_then(|e| {
                let index = e.members.iter().position(|m| m == text)?;
                e.values.get(index)
            });
            default = Some(match member {
                Some(value) => sql_string(value),
                None => sql_default(text),
            });
        }
        None => {}
    }
    if let Some(text) = p_field
        .attr("onCreate")
        .and_then(|a| a.arg("value", Some(0)))
    {
        notes.push(format!("{PRISMA_GENERATED_NOTE}{text}"));
    }
    if ty.name == "temporal.UpdatedAt"
        || p_field.attr("onUpdate").is_some()
        || p_field.attr("updatedAt").is_some()
    {
        notes.push(PRISMA_UPDATED_NOTE.into());
    }
    if p_field.list {
        data_type.push_str("[]");
    }
    let column = SchemaColumn {
        name: p_field.db_name(),
        data_type,
        nullable: p_field.optional,
        default,
        extra,
        comment: String::new(),
    };
    (column, notes)
}

/// Whether `text` calls one of the generators Prisma runs in the client.
fn generated(text: &str) -> bool {
    ["uuid(", "cuid(", "ulid(", "nanoid("]
        .iter()
        .any(|call| text.starts_with(call))
}

fn sql_string(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// The text of a `"..."` literal with its escapes resolved; other text is returned as is.
fn string_literal(raw: &str) -> String {
    let Some(inner) = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')) else {
        return raw.to_string();
    };
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// SQL text of a literal default: a string, a number or boolean, or a tagged literal such as ``sql`...` ``.
fn sql_default(text: &str) -> String {
    let tagged = text.strip_suffix('`').and_then(|rest| rest.split_once('`'));
    match tagged {
        Some(("sql", expression)) => {
            // The complement keeps one token after DEFAULT, so a longer expression is parenthesized.
            let whole = Complement::parse(&format!("DEFAULT {expression}")).default;
            if whole.as_deref() == Some(expression) {
                expression.to_string()
            } else {
                format!("({expression})")
            }
        }
        Some((_, literal)) => sql_string(literal),
        None if text.starts_with('"') => sql_string(&string_literal(text)),
        None => text.to_string(),
    }
}

/// PostgreSQL type of a Prisma 8 type expression, or `None` when it is not one.
fn sql_type(written: &str) -> Option<String> {
    if let Some(inner) = written
        .strip_prefix("Unsupported(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Some(unquote(inner));
    }
    let ty = parse_attr(written);
    let storage = ty
        .arg("storage", None)
        .map(|s| unquote(s).to_ascii_lowercase());
    let sized = |base: &str| {
        let args: Vec<&str> = ty.args.iter().map(|a| a.value.as_str()).collect();
        if args.is_empty() {
            base.to_string()
        } else {
            format!("{base}({})", args.join(","))
        }
    };
    let text = match (ty.name.as_str(), storage.as_deref()) {
        ("String", None) => "TEXT".to_string(),
        ("String", Some(storage)) => {
            let base = storage.to_ascii_uppercase();
            match ty.arg("length", None) {
                Some(length) => format!("{base}({length})"),
                None => base,
            }
        }
        ("Int", Some("int2")) => "SMALLINT".into(),
        ("Int", Some("int8")) => "BIGINT".into(),
        ("Int", _) => "INTEGER".into(),
        ("BigInt", _) => "BIGINT".into(),
        ("Float", Some("float4")) => "REAL".into(),
        ("Float", _) => "DOUBLE PRECISION".into(),
        ("Decimal" | "Numeric", _) => {
            match (ty.arg("precision", Some(0)), ty.arg("scale", Some(1))) {
                (Some(precision), Some(scale)) => format!("DECIMAL({precision},{scale})"),
                (Some(precision), None) => format!("DECIMAL({precision})"),
                _ => "DECIMAL".into(),
            }
        }
        ("Boolean", _) => "BOOLEAN".into(),
        ("DateTime", storage) => {
            let base = if storage == Some("timestamp") {
                "TIMESTAMP"
            } else {
                "TIMESTAMPTZ"
            };
            format!("{base}({})", ty.arg("precision", None).unwrap_or("3"))
        }
        ("temporal.UpdatedAt" | "temporal.CreatedAt", _) => "TIMESTAMPTZ(3)".into(),
        ("Bytes", _) => "BYTEA".into(),
        ("citext.Citext", _) => "CITEXT".into(),
        ("DoublePrecision", _) => "DOUBLE PRECISION".into(),
        ("Uuid", _) => "UUID".into(),
        ("Json", _) => "JSON".into(),
        ("Jsonb", _) => "JSONB".into(),
        (
            name @ ("VarChar" | "Char" | "Text" | "Citext" | "Xml" | "Oid" | "Money" | "Inet"
            | "Bit" | "VarBit" | "Date" | "Time" | "Timetz" | "Timestamp" | "Timestamptz"
            | "Real" | "SmallInt"),
            _,
        ) => sized(&name.to_ascii_uppercase()),
        _ => return None,
    };
    Some(text)
}
