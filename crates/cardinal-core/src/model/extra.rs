//! Free-form `extra` settings on diagrams and elements.
//!
//! The map is string to string so new settings need no schema change. The key
//! constants live here; [`current_key`] and the custom deserializer rename keys that
//! older files stored in Portuguese, so readers only ever see the English names.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer};

/// Diagram extra: draws the diagram hand-drawn, with wobbly strokes and a handwriting font. The value is how rough
/// the strokes are, as [`ROUGHNESS`]: `0` architect, `1` artist, `2` cartoonist.
pub const SKETCH: &str = "sketch";
/// How rough the strokes of a diagram drawn by hand are, from its [`SKETCH`] extra: `0` to `2`, or `None` when the
/// diagram is drawn precisely.
pub fn sketch_level(extra: &BTreeMap<String, String>) -> Option<u8> {
    extra.get(SKETCH)?.parse::<u8>().ok().map(|v| v.min(2))
}

/// Line extra: `1` marks a freehand stroke drawn with the pen, whose points are the stroke itself rather than bends.
pub const FREEHAND: &str = "freehand";
/// Element extra: seed of its hand-drawn strokes, so it keeps its look; Excalidraw's `seed` when imported.
pub const SEED: &str = "seed";
/// Element extra: how rough its hand-drawn strokes are: `0` architect, `1` artist (the default), `2` cartoonist.
pub const ROUGHNESS: &str = "roughness";
/// Element extra: how a hand-drawn shape is filled: `hachure`, `cross-hatch` or `solid` (the default).
pub const FILL_STYLE: &str = "fill_style";
/// Shape extra: the bundled service icon it shows, as `set/name` such as `aws/ec2`.
pub const ICON: &str = "icon";
/// Wireframe icon extra: the symbol it shows, one of [`crate::shapes::UI_ICONS`].
pub const UI_ICON: &str = "ui_icon";
/// Org chart person extra: the area the person works in, which picks the color of the card's avatar.
pub const AREA: &str = "area";
/// Feature tree extra: how far along the feature is, one of [`crate::shapes::STATUSES`].
pub const STATUS: &str = "status";
/// Network device extra: its IPv4 address, checked against the subnet of the zone holding it.
pub const IP: &str = "ip";
/// Network zone extra: the IPv4 block of the VLAN or subnet, such as `10.0.20.0/24`.
pub const CIDR: &str = "cidr";
/// C4 container or component extra: the technology it is built with, such as `React`.
pub const TECH: &str = "tech";
/// C4 boundary extra: what the boundary stands for, `system` or `container`.
pub const BOUNDARY_OF: &str = "boundary_of";
/// Data flow diagram process or store extra: its number, such as `1.2` or `D1`.
pub const NUMBER: &str = "number";
/// Data flow diagram extra: `yourdon` for Yourdon and DeMarco notation; Gane and Sarson when missing.
pub const DFD_NOTATION: &str = "dfd_notation";
/// Data flow diagram extra: the number of the process this diagram explodes, such as `1`; missing at level 1.
pub const DFD_PARENT: &str = "dfd_parent";
/// BPMN event extra: what sets it off, `message`, `timer` or `error`; a plain event when missing.
pub const BPMN_TRIGGER: &str = "bpmn_trigger";
/// BPMN gateway extra: `parallel` or `inclusive`; exclusive when missing.
pub const BPMN_GATEWAY: &str = "bpmn_gateway";
/// BPMN task extra: `user`, `service`, `manual`, `script`, `send` or `receive`; a plain task when missing.
pub const BPMN_TASK: &str = "bpmn_task";
/// Mind map topic extra: `1` when the branch below it is folded away.
pub const COLLAPSED: &str = "collapsed";
/// Mind map element extra: the id of the folded topic that hides it.
pub const FOLDED: &str = "folded";
/// Mind map diagram extra: `right` grows every branch to the right of the central topic instead of on both sides.
pub const MIND_LAYOUT: &str = "mind_layout";
/// Diagram extra of trees such as org charts: `down` lays the levels out top to bottom instead of left to right.
pub const TREE_DIRECTION: &str = "tree_direction";
/// Diagram extra of diagrams that lay themselves out (org charts, trees, mind maps): present once the user placed
/// nodes by hand, so edits leave every position alone until the diagram is organized again.
pub const MANUAL_LAYOUT: &str = "manual_layout";
/// Element extra: width of its outline in diagram units, overriding the kind's own.
pub const STROKE_WIDTH: &str = "stroke_width";
/// Element extra: `dashed` or `dotted` outline; solid when absent.
pub const STROKE_STYLE: &str = "stroke_style";
/// Shape extra: `round` gives a rectangle rounded corners.
pub const EDGES: &str = "edges";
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
/// Diagram extra: `true` makes generated SQL index every foreign key that no primary or unique key starts with.
pub const INDEX_FOREIGN_KEYS: &str = "index_foreign_keys";

/// The seed of the hand-drawn strokes of element `id`: its [`SEED`] extra when set, else a stable number derived from the id.
pub fn seed(id: u32, extra: &BTreeMap<String, String>) -> u32 {
    extra
        .get(SEED)
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|s| *s > 0)
        .unwrap_or_else(|| default_seed(id))
}

/// A stable pseudo-random number in `1..=2_000_000_000` for `id`, in the range Excalidraw draws its seeds from.
pub fn default_seed(id: u32) -> u32 {
    let mut x = (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 29;
    ((x % 2_000_000_000) + 1) as u32
}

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
