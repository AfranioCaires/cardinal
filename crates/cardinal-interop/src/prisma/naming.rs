//! Identifier and literal helpers for Prisma output.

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

/// Words that are the same in the singular and the plural.
const INVARIABLE: &[&str] = &["news", "series", "species"];

/// Plurals in `es` or `ies` that the ending rules of [`singular_word`] would get wrong.
const IRREGULAR: &[(&str, &str)] = &[
    ("aliases", "alias"),
    ("bonuses", "bonus"),
    ("buses", "bus"),
    ("caches", "cache"),
    ("campuses", "campus"),
    ("cookies", "cookie"),
    ("gases", "gas"),
    ("lenses", "lens"),
    ("movies", "movie"),
    ("quizzes", "quiz"),
    ("statuses", "status"),
    ("viruses", "virus"),
];

/// English plural for relation list fields: `y` after a consonant becomes `ies`, sibilant endings take `es`, otherwise `s`.
pub(super) fn plural(text: &str) -> String {
    let low = text.to_ascii_lowercase();
    if INVARIABLE.iter().any(|word| low.ends_with(word)) {
        return text.to_string();
    }
    let consonant_y = low
        .strip_suffix('y')
        .is_some_and(|stem| !stem.ends_with(['a', 'e', 'i', 'o', 'u']));
    if consonant_y {
        return format!("{}ies", text.get(..text.len() - 1).unwrap_or(text));
    }
    if ["s", "x", "z", "ch", "sh"].iter().any(|e| low.ends_with(e)) {
        return format!("{text}es");
    }
    format!("{text}s")
}

/// The English singular of the last word of a PascalCase name; a word that does not look plural is kept.
pub(super) fn singular(name: &str) -> String {
    let start = name.rfind(|c: char| c.is_ascii_uppercase()).unwrap_or(0);
    let (head, word) = name.split_at(start);
    format!("{head}{}", singular_word(word))
}

fn singular_word(word: &str) -> String {
    let low = word.to_ascii_lowercase();
    // The first letter keeps its case; the rest of an irregular word is already lower case.
    let cut = |drop: usize| word.get(..word.len().saturating_sub(drop)).unwrap_or(word);
    if let Some((_, one)) = IRREGULAR.iter().find(|(many, _)| *many == low) {
        let first = word.get(..1).unwrap_or_default();
        return format!("{first}{}", one.get(1..).unwrap_or_default());
    }
    let kept = INVARIABLE.contains(&low.as_str())
        || ["ss", "us", "is"].iter().any(|e| low.ends_with(e))
        || !low.ends_with('s')
        || low.len() < 3;
    if kept {
        return word.to_string();
    }
    if low.ends_with("ies") && low.len() > 4 {
        return format!("{}y", cut(3));
    }
    if ["sses", "xes", "ches", "shes"]
        .iter()
        .any(|e| low.ends_with(e))
    {
        return cut(2).to_string();
    }
    cut(1).to_string()
}

/// Converts a column name to a camelCase Prisma field name, folding accents. Falls back to a `c` prefix when no letter
/// leads.
pub(super) fn field_ident(column: &str) -> String {
    let clean = cardinal_core::convert::sanitize(column);
    let mut out = String::new();
    for part in clean
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
    {
        let part = if part.chars().any(|c| c.is_ascii_lowercase()) {
            part.to_string()
        } else {
            part.to_ascii_lowercase()
        };
        let mut chars = part.chars();
        let Some(first) = chars.next() else { continue };
        out.push(if out.is_empty() {
            first.to_ascii_lowercase()
        } else {
            first.to_ascii_uppercase()
        });
        out.push_str(chars.as_str());
    }
    if !out.starts_with(|c: char| c.is_ascii_alphabetic()) {
        out.insert(0, 'c');
    }
    out
}

/// The name of a to-one relation held by the single column `field`, which points to the column `referenced`: `author`
/// for `authorId`, `manager` for `fkManagerCode` referencing `code`; `None` when the column is not named after what it
/// points to.
pub(super) fn relation_stem<'a>(field: &'a str, referenced: &str) -> Option<&'a str> {
    let unprefixed = field
        .strip_prefix("fk")
        .filter(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()));
    let name = unprefixed.unwrap_or(field);
    let stem = name
        .strip_suffix("Id")
        .or_else(|| name.strip_suffix(&pascal(referenced)))
        .filter(|stem| !stem.is_empty());
    stem.or(unprefixed)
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
