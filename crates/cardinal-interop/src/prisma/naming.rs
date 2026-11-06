//! Identifier and literal helpers for Prisma output.

/// True when `s` is a valid Prisma identifier: starts with an ASCII letter, then letters, digits or `_`.
pub(super) fn is_ident(s: &str) -> bool {
    let mut c = s.chars();
    matches!(c.next(), Some(f) if f.is_ascii_alphabetic())
        && c.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Converts a table name to a PascalCase model name, folding accents.
///
/// All-uppercase words are lowercased first (`ORDER_ITEM` becomes `OrderItem`). Names that would not start with a letter get a `Table` prefix.
pub(super) fn pascal(s: &str) -> String {
    let clean = cardinal_core::convert::sanitize(s);
    let mut out = String::new();
    for part in clean
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
    {
        let all_upper = part.chars().all(|c| !c.is_ascii_lowercase());
        let mut cs = part.chars();
        if let Some(f) = cs.next() {
            out.push(f.to_ascii_uppercase());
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
pub(super) fn lcfirst(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_ascii_lowercase().to_string() + c.as_str(),
        None => String::new(),
    }
}

/// English plural for relation list fields: `y` after a consonant becomes `ies`, sibilant endings take `es`, otherwise `s`.
pub(super) fn plural(s: &str) -> String {
    let low = s.to_ascii_lowercase();
    let consonant_y =
        low.ends_with('y') && !low[..low.len() - 1].ends_with(['a', 'e', 'i', 'o', 'u']);
    if consonant_y {
        return format!("{}ies", &s[..s.len() - 1]);
    }
    if ["s", "x", "z", "ch", "sh"].iter().any(|e| low.ends_with(e)) {
        return format!("{s}es");
    }
    format!("{s}s")
}

/// Converts a column name to a Prisma field name, keeping a valid name as is. Falls back to a `c` prefix when no letter leads.
pub(super) fn field_ident(s: &str) -> String {
    if is_ident(s) {
        return s.to_string();
    }
    let mut x = cardinal_core::convert::sanitize(s)
        .trim_matches('_')
        .to_string();
    x.retain(|c| c.is_ascii_alphanumeric() || c == '_');
    if x.is_empty() || !x.starts_with(|c: char| c.is_ascii_alphabetic()) {
        x.insert(0, 'c');
    }
    x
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

/// Quotes `s` as a Prisma string literal.
pub(super) fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Writes each non-blank line of `text` as a `///` documentation comment at `indent`.
pub(super) fn doc_lines(out: &mut String, indent: &str, text: &str) {
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        out.push_str(&format!("{indent}/// {l}\n"));
    }
}
