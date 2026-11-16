use cardinal_core::{Color, Marker};
use serde_json::Value;

/// The stroke color Excalidraw starts with; read as the theme's own ink so dark themes keep it legible.
pub(crate) const DEFAULT_STROKE: &str = "#1e1e1e";

/// Excalidraw font family ids.
pub(crate) mod family {
    /// Hand-drawn Virgil, the original default.
    pub const VIRGIL: u64 = 1;
    pub const HELVETICA: u64 = 2;
    pub const CASCADIA: u64 = 3;
    /// Hand-drawn Excalifont, the current default.
    pub const EXCALIFONT: u64 = 5;
    /// The current code font.
    pub const COMIC_SHANNS: u64 = 8;
}

/// The string field `text` of `value`, or `""`.
pub(crate) fn text<'a>(value: &'a Value, text: &str) -> &'a str {
    value.get(text).and_then(Value::as_str).unwrap_or_default()
}

/// The number field `text` of `value`, or `default`.
pub(crate) fn num(value: &Value, text: &str, default: f64) -> f32 {
    value.get(text).and_then(Value::as_f64).unwrap_or(default) as f32
}

/// Excalidraw's word for a fully see-through color.
const TRANSPARENT: &str = "transparent";

/// A color written as `#rgb`, `#rrggbb` or `#rrggbbaa`; `transparent` is a fully see-through color.
pub(crate) fn color(value: &str) -> Option<Color> {
    let text = value.trim();
    if text.eq_ignore_ascii_case(TRANSPARENT) {
        return Some(Color(0, 0, 0, 0));
    }
    text.strip_prefix('#').and_then(Color::from_hex)
}

/// A stroke color, or `None` for Excalidraw's default ink and black, which follow the theme instead.
pub(crate) fn stroke(text: &str) -> Option<Color> {
    let parsed = color(text)?;
    let ink = parsed.3 > 0 && parsed.0 < 0x30 && parsed.1 < 0x30 && parsed.2 < 0x30;
    (!ink).then_some(parsed)
}

/// `color` as Excalidraw writes it: `transparent` when fully see-through, else `#rrggbb` in lower case, as its
/// palette does.
pub(crate) fn hex(color: Color) -> String {
    if color.3 == 0 {
        return TRANSPARENT.into();
    }
    color.to_hex().to_ascii_lowercase()
}

/// A fill color, see-through when there is none.
pub(crate) fn fill(color: Option<Color>) -> String {
    color.map_or_else(|| TRANSPARENT.into(), hex)
}

/// Excalidraw's `strokeWidth` when an element has none.
pub(crate) const DEFAULT_STROKE_WIDTH: f32 = 2.0;

/// Excalidraw strokes are twice as wide as Cardinal lines of the same look.
const STROKE_SCALE: f32 = 2.0;

/// The Excalidraw `strokeWidth` of a Cardinal line `width`.
pub(crate) fn stroke_width(width: f32) -> f32 {
    width * STROKE_SCALE
}

/// The Cardinal line width of an Excalidraw `strokeWidth`.
pub(crate) fn line_width(stroke: f32) -> f32 {
    stroke / STROKE_SCALE
}

/// Excalidraw arrowheads that stand for Cardinal markers. Reading takes the first marker of a row, writing finds
/// the row listing the marker.
const MARKER_HEADS: &[(&str, &[Marker])] = &[
    ("triangle_outline", &[Marker::Triangle]),
    ("diamond_outline", &[Marker::Diamond]),
    ("diamond", &[Marker::FilledDiamond]),
    (
        "crowfoot_one",
        &[Marker::One, Marker::MandatoryOne, Marker::ZeroOrOne],
    ),
    ("crowfoot_many", &[Marker::Many, Marker::ZeroOrMany]),
    ("crowfoot_one_or_many", &[Marker::OneOrMany]),
];

/// The arrowheads written for a plain arrow, filled and open. Any other unknown head reads as an open arrow.
const FILLED_HEAD: &str = "triangle";
const OPEN_HEAD: &str = "arrow";

/// One end of a line as an Excalidraw arrowhead: `(arrow, marker, filled)`.
pub(crate) fn read_head(head: Option<&str>) -> (bool, Marker, bool) {
    match head {
        None => (false, Marker::None, false),
        Some(FILLED_HEAD) => (true, Marker::None, true),
        Some(head_name) => MARKER_HEADS
            .iter()
            .find(|(name, _)| *name == head_name)
            .map_or((true, Marker::None, false), |(_, m)| (false, m[0], false)),
    }
}

/// The Excalidraw arrowhead of one line end, `None` for a bare end.
pub(crate) fn write_head(arrow: bool, marker: Marker, open: bool) -> Option<&'static str> {
    match marker {
        Marker::None if arrow => Some([FILLED_HEAD, OPEN_HEAD][open as usize]),
        Marker::None => None,
        marker => MARKER_HEADS
            .iter()
            .find(|(_, ms)| ms.contains(&marker))
            .map(|(name, _)| *name),
    }
}

/// The Cardinal font family for an Excalidraw family id: Excalifont for the hand-drawn families, the shipped
/// monospace font for the code families and the shipped sans-serif font for the rest.
pub(crate) fn family_name(id: u64) -> String {
    let name = match id {
        family::VIRGIL | family::EXCALIFONT => cardinal_core::Font::HAND_FAMILY,
        family::CASCADIA | family::COMIC_SHANNS => cardinal_core::Font::CODE_FAMILY,
        _ => cardinal_core::Font::SANS_FAMILY,
    };
    name.into()
}

/// The Excalidraw family id for a Cardinal font family; the default families follow `sketch`, picking the
/// hand-drawn one when it is set.
pub(crate) fn family_id(name: &str, sketch: bool) -> u64 {
    let lower = name.to_ascii_lowercase();
    if lower.contains("mono") || lower.contains("cascadia") || lower.contains("consol") {
        return family::CASCADIA;
    }
    if lower == cardinal_core::Font::HAND_FAMILY.to_ascii_lowercase() || lower == "virgil" {
        return family::EXCALIFONT;
    }
    let default = lower.is_empty() || ["arial", "dialog", "helvetica"].contains(&lower.as_str());
    [family::HELVETICA, family::EXCALIFONT][(sketch && default) as usize]
}

/// Rough width and height of `text` at `size`, for the boxes of text elements that Excalidraw measures itself.
pub(crate) fn measure(text: &str, size: f32) -> (f32, f32) {
    let lines = text.lines().count().max(1) as f32;
    let widest = text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
    ((widest * size * 0.55).max(size), lines * size * 1.25)
}
