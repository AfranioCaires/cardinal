//! Identifier and literal helpers for Prisma output.

/// True when `text` is a valid Prisma identifier: starts with an ASCII letter, then letters, digits or `_`.
pub(super) fn is_ident(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Converts a table name to a PascalCase model name, folding accents.
///
/// All-uppercase words are lowercased first (`ORDER_ITEM` becomes `OrderItem`). Names that would not start with a letter get a `Table` prefix.
pub(super) fn pascal(text: &str) -> String {
    let clean = cardinal_core::convert::sanitize(text);
    let mut out = String::new();
    for part in clean
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
    {
        let all_upper = part.chars().all(|c| !c.is_ascii_lowercase());
        let mut cs = part.chars();
        if let Some(first) = cs.next() {
            out.push(first.to_ascii_uppercase());
            let rest: String = cs.collect();
            out.push_str(&if all_upper {
                rest.to_ascii_lowercase()
            } else {
                rest
            });
        }
    }
    if out.is_empty() || !out.starts_with(|c: char| c.is_ascii_alphabetic()) {
        out.insert_str(0, "Table");
    }
    out
}

/// Lowercases the first character.
pub(super) fn lcfirst(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_ascii_lowercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// English plural for relation list fields: `y` after a consonant becomes `ies`, sibilant endings take `es`, otherwise `s`.
pub(super) fn plural(text: &str) -> String {
    let low = text.to_ascii_lowercase();
    let consonant_y =
        low.ends_with('y') && !low[..low.len() - 1].ends_with(['a', 'e', 'i', 'o', 'u']);
    if consonant_y {
        return format!("{}ies", &text[..text.len() - 1]);
    }
    if ["s", "x", "z", "ch", "sh"].iter().any(|e| low.ends_with(e)) {
        return format!("{text}es");
    }
    format!("{text}s")
}

/// Converts a column name to a Prisma field name, keeping a valid name as is. Falls back to a `c` prefix when no letter leads.
pub(super) fn field_ident(column: &str) -> String {
    if is_ident(column) {
        return column.to_string();
    }
    let mut text = cardinal_core::convert::sanitize(column)
        .trim_matches('_')
        .to_string();
    text.retain(|c| c.is_ascii_alphanumeric() || c == '_');
    if text.is_empty() || !text.starts_with(|c: char| c.is_ascii_alphabetic()) {
        text.insert(0, 'c');
    }
    text
}

/// Names Prisma reserves for scalars and client types, which a model cannot take.
pub(super) const RESERVED_MODELS: &[&str] = &[
    "String",
    "Int",
    "BigInt",
    "Float",
    "Decimal",
    "Boolean",
    "DateTime",
    "Json",
    "Bytes",
    "Unsupported",
    "Prisma",
    "PrismaClient",
    "Model",
];

/// Quotes `s` as a Prisma string literal, which escapes like a DSL string.
pub(super) use crate::dsl::quote;

/// Writes each non-blank line of `text` as a `///` documentation comment at `indent`.
pub(super) fn doc_lines(out: &mut String, indent: &str, text: &str) {
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        out.push_str(&format!("{indent}/// {line}\n"));
    }
}
