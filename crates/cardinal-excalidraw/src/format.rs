use cardinal_core::Color;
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

/// The string field `k` of `v`, or `""`.
pub(crate) fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

/// The number field `k` of `v`, or `default`.
pub(crate) fn num(v: &Value, k: &str, default: f64) -> f32 {
    v.get(k).and_then(Value::as_f64).unwrap_or(default) as f32
}

/// A color written as `#rgb`, `#rrggbb` or `#rrggbbaa`; `transparent` is a fully see-through color.
pub(crate) fn color(s: &str) -> Option<Color> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("transparent") {
        return Some(Color(0, 0, 0, 0));
    }
    let hex = s.strip_prefix('#')?;
    let digit = |i: usize, n: usize| u8::from_str_radix(hex.get(i..i + n)?, 16).ok();
    match hex.len() {
        3 => Some(Color(
            digit(0, 1)? * 17,
            digit(1, 1)? * 17,
            digit(2, 1)? * 17,
            255,
        )),
        6 => Some(Color(digit(0, 2)?, digit(2, 2)?, digit(4, 2)?, 255)),
        8 => Some(Color(
            digit(0, 2)?,
            digit(2, 2)?,
            digit(4, 2)?,
            digit(6, 2)?,
        )),
        _ => None,
    }
}

/// A stroke color, or `None` for Excalidraw's default ink and black, which follow the theme instead.
pub(crate) fn stroke(s: &str) -> Option<Color> {
    let c = color(s)?;
    let ink = c.3 > 0 && c.0 < 0x30 && c.1 < 0x30 && c.2 < 0x30;
    (!ink).then_some(c)
}

/// `c` as Excalidraw writes it: `transparent` when fully see-through, else `#rrggbb`.
pub(crate) fn hex(c: Color) -> String {
    if c.3 == 0 {
        return "transparent".into();
    }
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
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
    if lower == "excalifont" || lower == "virgil" {
        return family::EXCALIFONT;
    }
    let default = lower.is_empty() || ["arial", "dialog", "helvetica"].contains(&lower.as_str());
    [family::HELVETICA, family::EXCALIFONT][(sketch && default) as usize]
}

/// A stable pseudo-random number for `id`, used as the element seed so strokes look the same on every export.
pub(crate) fn seed(id: u32) -> u64 {
    cardinal_core::extra::default_seed(id) as u64
}

/// Rough width and height of `text` at `size`, for the boxes of text elements that Excalidraw measures itself.
pub(crate) fn measure(text: &str, size: f32) -> (f32, f32) {
    let lines = text.lines().count().max(1) as f32;
    let widest = text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
    ((widest * size * 0.55).max(size), lines * size * 1.25)
}
