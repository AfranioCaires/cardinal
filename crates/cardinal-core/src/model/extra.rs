//! Free-form `extra` settings on diagrams and elements.
//!
//! The map is string to string so new settings need no schema change. The key
//! constants live here.

use std::collections::BTreeMap;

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
        Some(level) => extra.insert(SKETCH.into(), level.min(2).to_string()),
        None => extra.remove(SKETCH),
    };
}

/// Element extra that makes a text element a code block drawn with a title bar and a mono font.
pub const CODE: &str = "code";
/// Element extra of a code block: the name of the file the code comes from.
pub const CODE_FILE: &str = "code.file";
/// Element extra of a code block: the language of the code.
pub const CODE_LANG: &str = "code.lang";
/// Element extra of a code block: `off` hides the line numbers.
pub const CODE_NUMBERS: &str = "code.numbers";

/// Whether an element with this `extra` is a code block.
pub fn is_code(extra: &BTreeMap<String, String>) -> bool {
    extra.contains_key(CODE)
}

/// Whether a code block with this `extra` numbers its lines.
pub fn code_numbers(extra: &BTreeMap<String, String>) -> bool {
    extra.get(CODE_NUMBERS).is_none_or(|value| value != "off")
}

/// Shows or hides the line numbers of a code block.
pub fn set_code_numbers(extra: &mut BTreeMap<String, String>, on: bool) {
    if on {
        extra.remove(CODE_NUMBERS);
    } else {
        extra.insert(CODE_NUMBERS.into(), "off".into());
    }
}

/// Element extra of a legend: where beside the drawing it stays, as [`LegendAnchor::id`].
pub const LEGEND_ANCHOR: &str = "legend.anchor";
/// Element extra of a legend: `row` lays its entries out side by side instead of one under the other.
pub const LEGEND_LAYOUT: &str = "legend.layout";

/// Where an anchored legend stays beside the drawing: a corner, or the middle of a side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegendAnchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl LegendAnchor {
    /// Every place, read row by row from the top left.
    pub const ALL: [LegendAnchor; 8] = [
        LegendAnchor::TopLeft,
        LegendAnchor::Top,
        LegendAnchor::TopRight,
        LegendAnchor::Left,
        LegendAnchor::Right,
        LegendAnchor::BottomLeft,
        LegendAnchor::Bottom,
        LegendAnchor::BottomRight,
    ];

    pub fn id(self) -> &'static str {
        match self {
            LegendAnchor::TopLeft => "top-left",
            LegendAnchor::Top => "top",
            LegendAnchor::TopRight => "top-right",
            LegendAnchor::Left => "left",
            LegendAnchor::Right => "right",
            LegendAnchor::BottomLeft => "bottom-left",
            LegendAnchor::Bottom => "bottom",
            LegendAnchor::BottomRight => "bottom-right",
        }
    }
}

/// Where a legend stays, if it is anchored.
pub fn legend_anchor(extra: &BTreeMap<String, String>) -> Option<LegendAnchor> {
    let id = extra.get(LEGEND_ANCHOR)?;
    LegendAnchor::ALL
        .into_iter()
        .find(|anchor| anchor.id() == id)
}

/// Whether a legend lays its entries out side by side.
pub fn legend_row(extra: &BTreeMap<String, String>) -> bool {
    extra
        .get(LEGEND_LAYOUT)
        .is_some_and(|layout| layout == "row")
}

/// Anchors a legend at `anchor`, or frees it with `None`.
pub fn set_legend_anchor(extra: &mut BTreeMap<String, String>, anchor: Option<LegendAnchor>) {
    match anchor {
        Some(anchor) => extra.insert(LEGEND_ANCHOR.into(), anchor.id().into()),
        None => extra.remove(LEGEND_ANCHOR),
    };
}

/// Lays a legend's entries out side by side when `row`, one under the other otherwise.
pub fn set_legend_row(extra: &mut BTreeMap<String, String>, row: bool) {
    if row {
        extra.insert(LEGEND_LAYOUT.into(), "row".into());
    } else {
        extra.remove(LEGEND_LAYOUT);
    }
}

/// Diagram extra: the [`StylePreset`] preset the whole diagram is drawn in.
pub const STYLE_PRESET: &str = "style_preset";

/// A preset that restyles how every shape of a diagram is drawn, without touching the colours the elements carry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StylePreset {
    #[default]
    Standard,
    Pastel,
    Bold,
    Outline,
    Shadow,
    Watercolor,
}

impl StylePreset {
    pub const ALL: [StylePreset; 6] = [
        StylePreset::Standard,
        StylePreset::Pastel,
        StylePreset::Bold,
        StylePreset::Outline,
        StylePreset::Shadow,
        StylePreset::Watercolor,
    ];

    /// The name the preset is stored under.
    pub fn id(self) -> &'static str {
        match self {
            StylePreset::Standard => "standard",
            StylePreset::Pastel => "pastel",
            StylePreset::Bold => "bold",
            StylePreset::Outline => "outline",
            StylePreset::Shadow => "shadow",
            StylePreset::Watercolor => "watercolor",
        }
    }
}

/// The preset a diagram is drawn in, from its [`STYLE_PRESET`] extra.
pub fn style_preset(extra: &BTreeMap<String, String>) -> StylePreset {
    let id = extra.get(STYLE_PRESET).map(String::as_str);
    StylePreset::ALL
        .into_iter()
        .find(|preset| Some(preset.id()) == id)
        .unwrap_or_default()
}

/// Draws the diagram in `preset`; the standard one removes the extra.
pub fn set_style_preset(extra: &mut BTreeMap<String, String>, preset: StylePreset) {
    match preset {
        StylePreset::Standard => extra.remove(STYLE_PRESET),
        other => extra.insert(STYLE_PRESET.into(), other.id().into()),
    };
}

/// Diagram extra: the `database_type` of an imported DBML project.
pub const DBML_DATABASE_TYPE: &str = "dbml.database_type";
/// Diagram extra: the other settings of a DBML `Project` block, one `key: value` per line, as written.
pub const DBML_PROJECT: &str = "dbml.project";
/// Diagram extra: the DBML blocks Cardinal cannot model (`Enum`, sticky `Note`, `TablePartial`), as written.
pub const DBML_BLOCKS: &str = "dbml.blocks";
/// Table extra: the alias a DBML table was declared with.
pub const DBML_ALIAS: &str = "dbml.alias";
/// Table extra: the lines of a DBML `indexes` block that are not keys, as written.
pub const DBML_INDEXES: &str = "dbml.indexes";
/// Table extra: the body of a DBML `checks` block, as written.
pub const DBML_CHECKS: &str = "dbml.checks";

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

pub fn set_roughness(extra: &mut BTreeMap<String, String>, roughness: u8) {
    extra.insert(ROUGHNESS.into(), roughness.to_string());
}

/// Line extra: `1` marks a freehand stroke drawn with the pen, whose points are the stroke itself rather than bends.
pub const FREEHAND: &str = "freehand";
/// Element extra: seed of its hand-drawn strokes, so it keeps its look; Excalidraw's `seed` when imported.
pub const SEED: &str = "seed";
/// Element extra: how rough its hand-drawn strokes are: `0` architect, `1` artist (the default), `2` cartoonist.
pub const ROUGHNESS: &str = "roughness";
/// Element extra: how a hand-drawn shape is filled: `hachure`, `cross-hatch` or `solid` (the default).
pub const FILL_STYLE: &str = "fill_style";
/// Shape extra: the service icon it shows, as `set/name` such as `aws/ec2`, or as [`custom_icon_id`] for one of the
/// project's own icons.
pub const ICON: &str = "icon";
/// Prefix of the [`ICON`] ids that name one of the project's own icons ([`crate::project::CustomIcon`]).
pub const CUSTOM_ICON: &str = "custom/";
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
/// Diagram extra of diagrams laid out from text: `down`, `right`, `up` or `left`, the way the flow runs.
pub const FLOW_DIRECTION: &str = "flow_direction";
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

    pub fn parse(text: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|v| v.name() == text)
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

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.name() == text)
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
    set_flag(extra, EDGES, "round", on);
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
    set_flag(extra, COLLAPSED, "1", on);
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
    set_flag(extra, MANUAL_LAYOUT, "true", on);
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

/// Stores `value` under `key` when `on`, or removes the setting.
fn set_flag(extra: &mut Extra, key: &str, value: &str, on: bool) {
    if on {
        extra.insert(key.into(), value.into());
    } else {
        extra.remove(key);
    }
}

/// Stores `text` under `key`, or removes the setting when `text` is empty.
pub fn set_or_remove(extra: &mut Extra, key: &str, text: String) {
    if text.is_empty() {
        extra.remove(key);
    } else {
        extra.insert(key.into(), text);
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

/// The [`ICON`] id of the project's own icon named `name`.
pub fn custom_icon_id(name: &str) -> String {
    format!("{CUSTOM_ICON}{name}")
}

/// The name of the project's own icon that the [`ICON`] id `id` names, or `None` for a bundled one.
pub fn custom_icon_name(id: &str) -> Option<&str> {
    id.strip_prefix(CUSTOM_ICON)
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
    set_flag(extra, TREE_DIRECTION, "down", down);
}

/// The way the flow of a diagram laid out from text runs: what comes first sits at the top, the left, the bottom
/// or the right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlowDirection {
    #[default]
    Down,
    Right,
    Up,
    Left,
}

impl FlowDirection {
    /// The direction named `word`, in any case: `down`, `right`, `up` or `left`.
    pub fn parse(word: &str) -> Option<FlowDirection> {
        match word.trim().to_ascii_lowercase().as_str() {
            "down" => Some(FlowDirection::Down),
            "right" => Some(FlowDirection::Right),
            "up" => Some(FlowDirection::Up),
            "left" => Some(FlowDirection::Left),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            FlowDirection::Down => "down",
            FlowDirection::Right => "right",
            FlowDirection::Up => "up",
            FlowDirection::Left => "left",
        }
    }

    /// Whether the flow runs along the vertical axis.
    pub fn is_vertical(self) -> bool {
        matches!(self, FlowDirection::Down | FlowDirection::Up)
    }

    /// Whether the flow runs against reading order, upwards or leftwards.
    pub fn is_reversed(self) -> bool {
        matches!(self, FlowDirection::Up | FlowDirection::Left)
    }
}

/// The direction a diagram laid out from text flows in, from its [`FLOW_DIRECTION`] extra.
pub fn flow_direction(extra: &Extra) -> Option<FlowDirection> {
    extra
        .get(FLOW_DIRECTION)
        .and_then(|v| FlowDirection::parse(v))
}

/// Stores the direction the diagram flows in, or removes the setting with `None`.
pub fn set_flow_direction(extra: &mut Extra, direction: Option<FlowDirection>) {
    set_or_remove(
        extra,
        FLOW_DIRECTION,
        direction.map_or(String::new(), |d| d.word().to_string()),
    );
}

/// Whether a mind map grows every branch to the right of its central topic.
pub fn mind_right(extra: &Extra) -> bool {
    extra.get(MIND_LAYOUT).is_some_and(|v| v == "right")
}

pub fn set_mind_right(extra: &mut Extra, right: bool) {
    set_flag(extra, MIND_LAYOUT, "right", right);
}

/// Whether generated SQL indexes every foreign key no key starts with.
pub fn indexes_foreign_keys(extra: &Extra) -> bool {
    extra.get(INDEX_FOREIGN_KEYS).is_some_and(|v| v == "true")
}

pub fn set_indexes_foreign_keys(extra: &mut Extra, on: bool) {
    set_flag(extra, INDEX_FOREIGN_KEYS, "true", on);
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

/// Element extra: the brModelo 3 class name an imported element had (`Entidade`, `Ligacao`...).
pub const BRMODELO_CLASS: &str = "brmodelo_class";

/// Extras that keep what Mermaid text says and the model cannot draw, shared by the readers and the writers so a
/// round trip loses nothing.
pub mod mermaid;

/// Extras that keep what Eraser's diagram-as-code text says and the model cannot draw.
pub mod eraser;

#[cfg(test)]
mod style_preset_tests {
    use super::*;

    #[test]
    fn the_standard_preset_is_stored_as_no_extra() {
        let mut extra = BTreeMap::new();
        set_style_preset(&mut extra, StylePreset::Pastel);
        assert_eq!(style_preset(&extra), StylePreset::Pastel);
        set_style_preset(&mut extra, StylePreset::Standard);
        assert!(extra.is_empty());
        assert_eq!(style_preset(&extra), StylePreset::Standard);
    }

    #[test]
    fn every_preset_survives_its_own_id() {
        for preset in StylePreset::ALL {
            let mut extra = BTreeMap::new();
            set_style_preset(&mut extra, preset);
            assert_eq!(style_preset(&extra), preset);
        }
    }
}

#[cfg(test)]
mod custom_icon_tests {
    use super::*;

    #[test]
    fn a_custom_icon_id_names_its_icon_and_a_bundled_one_does_not() {
        let id = custom_icon_id("Billing 2");
        assert_eq!(id, "custom/Billing 2");
        assert_eq!(custom_icon_name(&id), Some("Billing 2"));
        assert_eq!(custom_icon_name("aws/ec2"), None);
    }
}
