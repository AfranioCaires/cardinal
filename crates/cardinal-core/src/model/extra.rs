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

/// Draws the diagram hand-drawn at roughness `level`, capped at 2, or precisely again with `None`.
pub fn set_sketch_level(extra: &mut BTreeMap<String, String>, level: Option<u8>) {
    match level {
        Some(l) => extra.insert(SKETCH.into(), l.min(2).to_string()),
        None => extra.remove(SKETCH),
    };
}

/// Diagram extra: the id of the page the diagram is, as draw.io names it; what links to the diagram point at.
pub const PAGE_ID: &str = "drawio.page_id";

/// How draw.io spells a link to another page of the same file.
const PAGE_LINK: &str = "data:page/id,";

/// An element link leading to page `page` of the project.
pub fn page_link(page: &str) -> String {
    format!("{PAGE_LINK}{page}")
}

/// The page an element link leads to, when it leads to a page of the project rather than an address.
pub fn linked_page(link: &str) -> Option<&str> {
    link.strip_prefix(PAGE_LINK)
}

/// How rough an element's own strokes are, from its [`ROUGHNESS`] extra, or `None` when it follows the diagram.
pub fn roughness(extra: &BTreeMap<String, String>) -> Option<u8> {
    extra.get(ROUGHNESS)?.parse().ok()
}

pub fn set_roughness(extra: &mut BTreeMap<String, String>, r: u8) {
    extra.insert(ROUGHNESS.into(), r.to_string());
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
/// Feature tree extra: how far along the feature is, a [`Status`] name.
pub const STATUS: &str = "status";
/// Network device extra: its IPv4 address, checked against the subnet of the zone holding it.
pub const IP: &str = "ip";
/// Network zone extra: the IPv4 block of the VLAN or subnet, such as `10.0.20.0/24`.
pub const CIDR: &str = "cidr";
/// C4 container or component extra: the technology it is built with, such as `React`.
pub const TECH: &str = "tech";
/// C4 boundary extra: what the boundary stands for, `system` or `container`.
pub const BOUNDARY_OF: &str = "boundary_of";
/// Diagram extra: how cardinalities are drawn, read by the app's notation setting.
pub const NOTATION: &str = "notation";
/// Table extra: the functional dependencies typed for normalization, one `a, b -> c` per line.
pub const FUNCTIONAL_DEPENDENCIES: &str = "functional_dependencies";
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

type Extra = BTreeMap<String, String>;

/// The dash of an outline, from the [`STROKE_STYLE`] extra.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StrokeStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

impl StrokeStyle {
    pub const ALL: [StrokeStyle; 3] =
        [StrokeStyle::Solid, StrokeStyle::Dashed, StrokeStyle::Dotted];

    /// The stored value, which is also Excalidraw's `strokeStyle`.
    pub fn name(self) -> &'static str {
        ["solid", "dashed", "dotted"][self as usize]
    }

    pub fn parse(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|v| v.name() == s)
            .unwrap_or_default()
    }

    /// The dash of `extra`, [`StrokeStyle::Solid`] when it sets none.
    pub fn of(extra: &Extra) -> Self {
        extra
            .get(STROKE_STYLE)
            .map_or(Self::Solid, |s| Self::parse(s))
    }

    /// Stores `self` in `extra`, leaving no entry for the solid default.
    pub fn store(self, extra: &mut Extra) {
        match self {
            StrokeStyle::Solid => extra.remove(STROKE_STYLE),
            s => extra.insert(STROKE_STYLE.into(), s.name().into()),
        };
    }
}

/// How a hand-drawn shape is filled, from the [`FILL_STYLE`] extra.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FillStyle {
    Hachure,
    CrossHatch,
    #[default]
    Solid,
}

impl FillStyle {
    pub const ALL: [FillStyle; 3] = [FillStyle::Hachure, FillStyle::CrossHatch, FillStyle::Solid];

    /// The stored value, which is also Excalidraw's `fillStyle`.
    pub fn name(self) -> &'static str {
        ["hachure", "cross-hatch", "solid"][self as usize]
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.name() == s)
    }

    pub fn of(extra: &Extra) -> Self {
        extra
            .get(FILL_STYLE)
            .and_then(|s| Self::parse(s))
            .unwrap_or_default()
    }

    pub fn store(self, extra: &mut Extra) {
        extra.insert(FILL_STYLE.into(), self.name().into());
    }
}

/// The box around a text element, from its [`TEXT_KIND`] extra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextBox {
    /// Bare text.
    None,
    Rectangle,
    Rounded,
}

impl TextBox {
    /// The box `extra` asks for, or `None` when it says nothing.
    pub fn of(extra: &Extra) -> Option<Self> {
        Some(match extra.get(TEXT_KIND)?.parse::<i32>().ok()? {
            0 => TextBox::None,
            3 => TextBox::Rounded,
            _ => TextBox::Rectangle,
        })
    }

    /// brModelo 3's number for the box.
    pub fn brmodelo(self) -> i32 {
        [0, 1, 3][self as usize]
    }

    pub fn store(self, extra: &mut Extra) {
        extra.insert(TEXT_KIND.into(), self.brmodelo().to_string());
    }
}

/// The outline width `extra` sets, in diagram units.
pub fn stroke_width(extra: &Extra) -> Option<f32> {
    extra.get(STROKE_WIDTH)?.parse().ok()
}

/// Whether `extra` gives a rectangle rounded corners.
pub fn rounded(extra: &Extra) -> bool {
    extra.get(EDGES).is_some_and(|v| v == "round")
}

pub fn set_rounded(extra: &mut Extra, on: bool) {
    match on {
        true => extra.insert(EDGES.into(), "round".into()),
        false => extra.remove(EDGES),
    };
}

/// Whether a line is a freehand pen stroke.
pub fn freehand(extra: &Extra) -> bool {
    extra.contains_key(FREEHAND)
}

/// Whether a mind map topic has its branch folded away.
pub fn collapsed(extra: &Extra) -> bool {
    extra.contains_key(COLLAPSED)
}

pub fn set_collapsed(extra: &mut Extra, on: bool) {
    match on {
        true => extra.insert(COLLAPSED.into(), "1".into()),
        false => extra.remove(COLLAPSED),
    };
}

/// Whether a mind map element is hidden inside a folded branch.
pub fn folded(extra: &Extra) -> bool {
    extra.contains_key(FOLDED)
}

/// Whether the user placed the nodes of a self-arranging diagram by hand, so edits leave positions alone.
pub fn manual_layout(extra: &Extra) -> bool {
    extra.contains_key(MANUAL_LAYOUT)
}

pub fn set_manual_layout(extra: &mut Extra, on: bool) {
    match on {
        true => extra.insert(MANUAL_LAYOUT.into(), "true".into()),
        false => extra.remove(MANUAL_LAYOUT),
    };
}

/// Text placed between generated SQL statements: the [`STATEMENT_SEPARATOR`] extra, `;` when it is missing.
pub fn statement_separator(extra: &Extra) -> &str {
    extra.get(STATEMENT_SEPARATOR).map_or(";", String::as_str)
}

/// Stores the SQL statement separator; an empty one removes the setting, which means `;`.
pub fn set_statement_separator(extra: &mut Extra, sep: String) {
    set_or_remove(extra, STATEMENT_SEPARATOR, sep);
}

/// Text prepended to every table and constraint name in generated SQL: the [`SCHEMA_PREFIX`] extra, empty when missing.
pub fn schema_prefix(extra: &Extra) -> &str {
    extra.get(SCHEMA_PREFIX).map_or("", String::as_str)
}

/// Stores the SQL name prefix; an empty one removes the setting.
pub fn set_schema_prefix(extra: &mut Extra, prefix: String) {
    set_or_remove(extra, SCHEMA_PREFIX, prefix);
}

/// Stores `v` under `key`, or removes the setting when `v` is empty.
pub fn set_or_remove(extra: &mut Extra, key: &str, v: String) {
    if v.is_empty() {
        extra.remove(key);
    } else {
        extra.insert(key.into(), v);
    }
}

/// How far along a feature tree node is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Planned,
    Doing,
    Done,
}

impl Status {
    /// From not started to finished.
    pub const ALL: [Status; 3] = [Status::Planned, Status::Doing, Status::Done];

    /// The value stored under [`STATUS`].
    pub fn name(self) -> &'static str {
        match self {
            Status::Planned => "planned",
            Status::Doing => "doing",
            Status::Done => "done",
        }
    }

    /// The status of an element, [`Status::Planned`] when missing or unknown.
    pub fn of(extra: &Extra) -> Status {
        extra
            .get(STATUS)
            .and_then(|v| Status::ALL.into_iter().find(|s| s.name() == v))
            .unwrap_or(Status::Planned)
    }

    pub fn store(self, extra: &mut Extra) {
        extra.insert(STATUS.into(), self.name().into());
    }
}

/// The symbol a wireframe icon shows: its [`UI_ICON`] extra, the first of [`crate::shapes::UI_ICONS`] when missing.
pub fn ui_icon(extra: &Extra) -> &str {
    extra
        .get(UI_ICON)
        .map_or(crate::shapes::UI_ICONS[0], String::as_str)
}

/// Whether a tree diagram lays its levels out top to bottom.
pub fn tree_down(extra: &Extra) -> bool {
    extra.get(TREE_DIRECTION).is_some_and(|v| v == "down")
}

pub fn set_tree_down(extra: &mut Extra, down: bool) {
    match down {
        true => extra.insert(TREE_DIRECTION.into(), "down".into()),
        false => extra.remove(TREE_DIRECTION),
    };
}

/// Whether a mind map grows every branch to the right of its central topic.
pub fn mind_right(extra: &Extra) -> bool {
    extra.get(MIND_LAYOUT).is_some_and(|v| v == "right")
}

pub fn set_mind_right(extra: &mut Extra, right: bool) {
    match right {
        true => extra.insert(MIND_LAYOUT.into(), "right".into()),
        false => extra.remove(MIND_LAYOUT),
    };
}

/// Whether generated SQL indexes every foreign key no key starts with.
pub fn indexes_foreign_keys(extra: &Extra) -> bool {
    extra.get(INDEX_FOREIGN_KEYS).is_some_and(|v| v == "true")
}

pub fn set_indexes_foreign_keys(extra: &mut Extra, on: bool) {
    match on {
        true => extra.insert(INDEX_FOREIGN_KEYS.into(), "true".into()),
        false => extra.remove(INDEX_FOREIGN_KEYS),
    };
}

/// Whether a C4 boundary stands for a container rather than a software system.
pub fn container_boundary(extra: &Extra) -> bool {
    extra.get(BOUNDARY_OF).is_some_and(|v| v == "container")
}

pub fn set_container_boundary(extra: &mut Extra, container: bool) {
    extra.insert(
        BOUNDARY_OF.into(),
        ["system", "container"][container as usize].into(),
    );
}

const RENAMED: &[(&str, &str)] = &[
    ("relacionamento", RELATIONSHIP),
    ("atributos_ocultos", HIDDEN_ATTRIBUTES),
    ("titulo", TITLE),
    ("tipo_texto", TEXT_KIND),
    ("origem", ORIGIN),
    ("separador_sql", STATEMENT_SEPARATOR),
    ("prefixo_sql", SCHEMA_PREFIX),
    ("notacao", NOTATION),
    ("dependencias", FUNCTIONAL_DEPENDENCIES),
    ("legacy_class", BRMODELO_CLASS),
];

/// Element extra: the brModelo 3 class name an imported element had (`Entidade`, `Ligacao`...).
pub const BRMODELO_CLASS: &str = "brmodelo_class";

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
