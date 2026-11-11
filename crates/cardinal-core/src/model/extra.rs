//! Free-form `extra` settings on diagrams and elements.
//!
//! The map is string to string so new settings need no schema change. The key
//! constants live here; [`current_key`] and the custom deserializer rename keys that
//! older files stored in Portuguese, so readers only ever see the English names.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer};

/// Diagram extra: `1` draws the diagram hand-drawn, with wobbly strokes and a handwriting font.
pub const SKETCH: &str = "sketch";
/// Line extra: `1` marks a freehand stroke drawn with the pen, whose points are the stroke itself rather than bends.
pub const FREEHAND: &str = "freehand";
/// Associative entity extra: name of the relationship it reifies.
pub const RELATIONSHIP: &str = "relationship";
/// Entity extra: attributes collapsed out of view, one `name[type]` per line, converted to plain fields.
pub const HIDDEN_ATTRIBUTES: &str = "hidden_attributes";
/// Text element extra: heading shown above the note body.
pub const TITLE: &str = "title";
/// Text element extra: box style inherited from brModelo 3, `0` no box, `1` rectangle (default when absent), `3` rounded.
pub const TEXT_KIND: &str = "text_kind";
/// Logical table extra: comma-separated ids of the conceptual elements it was generated from.
pub const ORIGIN: &str = "origin";
/// Diagram extra: text placed between generated SQL statements.
pub const STATEMENT_SEPARATOR: &str = "statement_separator";
/// Diagram extra: text prepended verbatim to every table and constraint name in generated SQL, so `app_` gives `app_users` (a schema would need its own dot).
pub const SCHEMA_PREFIX: &str = "schema_prefix";

const RENAMED: &[(&str, &str)] = &[
    ("relacionamento", RELATIONSHIP),
    ("atributos_ocultos", HIDDEN_ATTRIBUTES),
    ("titulo", TITLE),
    ("tipo_texto", TEXT_KIND),
    ("origem", ORIGIN),
    ("separador_sql", STATEMENT_SEPARATOR),
    ("prefixo_sql", SCHEMA_PREFIX),
];

/// Maps a legacy Portuguese key to its current name; any other key is returned unchanged.
pub fn current_key(key: &str) -> &str {
    RENAMED
        .iter()
        .find(|(old, _)| *old == key)
        .map_or(key, |(_, new)| new)
}

/// Serde `deserialize_with` hook that applies [`current_key`] to every key while loading.
pub(crate) fn deserialize<'de, D>(d: D) -> Result<BTreeMap<String, String>, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = BTreeMap::<String, String>::deserialize(d)?;
    Ok(raw
        .into_iter()
        .map(|(k, v)| (current_key(&k).to_string(), v))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portuguese_keys_from_older_files_are_renamed_on_read() {
        let json = r#"{"relacionamento":"Contém","titulo":"Nota","outro":"x"}"#;
        let mut de = serde_json::Deserializer::from_str(json);
        let map = deserialize(&mut de).unwrap();
        assert_eq!(map.get(RELATIONSHIP).map(String::as_str), Some("Contém"));
        assert_eq!(map.get(TITLE).map(String::as_str), Some("Nota"));
        assert_eq!(map.get("outro").map(String::as_str), Some("x"));
        assert!(!map.contains_key("relacionamento"));
    }
}
