use std::fmt;

use cardinal_core::Color;

/// A draw.io style string such as `ellipse;html=1;fillColor=#fff;`, split into entries in order.
///
/// Entries without `=` are style names (`text`, `ellipse`, `swimlane`) and are kept as bare tokens.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct StyleMap {
    entries: Vec<(String, Option<String>)>,
}

impl StyleMap {
    /// Splits `text` on `;`, skipping empty entries.
    pub fn parse(text: &str) -> Self {
        let entries = text
            .split(';')
            .map(str::trim)
            .filter(|e| !e.is_empty())
            .map(|e| match e.split_once('=') {
                Some((k, v)) => (k.trim().to_string(), Some(v.trim().to_string())),
                None => (e.to_string(), None),
            })
            .collect();
        Self { entries }
    }

    /// Value of `key`, ignoring bare tokens.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .rev()
            .find(|(k, v)| k == key && v.is_some())
            .and_then(|(_, v)| v.as_deref())
    }

    /// Whether the bare token `name` appears.
    pub fn has(&self, name: &str) -> bool {
        self.entries.iter().any(|(k, v)| k == name && v.is_none())
    }

    /// The bare tokens in order.
    pub fn tokens(&self) -> impl Iterator<Item = &str> {
        self.entries
            .iter()
            .filter(|(_, v)| v.is_none())
            .map(|(k, _)| k.as_str())
    }

    pub fn num(&self, key: &str) -> Option<f32> {
        self.get(key)?.parse().ok()
    }

    /// Whether `key` is `1` or `true`.
    pub fn flag(&self, key: &str) -> bool {
        matches!(self.get(key), Some("1" | "true"))
    }

    /// Sets `key`, replacing an existing value in place or appending it.
    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into();
        match self
            .entries
            .iter_mut()
            .find(|(k, v)| k == key && v.is_some())
        {
            Some(entry) => entry.1 = Some(value),
            None => self.entries.push((key.to_string(), Some(value))),
        }
    }

    /// Removes every keyed entry for `key`.
    pub fn remove(&mut self, key: &str) {
        self.entries.retain(|(k, v)| !(k == key && v.is_some()));
    }
}

impl fmt::Display for StyleMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (text, v) in &self.entries {
            match v {
                Some(v) => write!(f, "{text}={v};")?,
                None => write!(f, "{text};")?,
            }
        }
        Ok(())
    }
}

/// A draw.io color value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Paint {
    /// `none`: nothing is painted.
    None,
    /// An explicit color.
    Color(Color),
}

/// Transparent stand-in for `none`, so it survives in a [`cardinal_core::Style`].
pub(crate) const TRANSPARENT: Color = Color(255, 255, 255, 0);

const NAMED: &[(&str, Color)] = &[
    ("white", Color(255, 255, 255, 255)),
    ("black", Color(0, 0, 0, 255)),
    ("red", Color(255, 0, 0, 255)),
    ("green", Color(0, 128, 0, 255)),
    ("blue", Color(0, 0, 255, 255)),
    ("yellow", Color(255, 255, 0, 255)),
    ("gray", Color(128, 128, 128, 255)),
    ("grey", Color(128, 128, 128, 255)),
    ("orange", Color(255, 165, 0, 255)),
];

/// Parses a draw.io color: `none`, `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(...)`, `light-dark(a,b)` or a few names.
///
/// `default`, `inherit` and anything unrecognized give `None`, meaning "use the theme default".
pub(crate) fn parse_paint(value: &str) -> Option<Paint> {
    let text = value.trim();
    if text.eq_ignore_ascii_case("none") {
        return Some(Paint::None);
    }
    if let Some(inner) = text
        .strip_prefix("light-dark(")
        .and_then(|r| r.strip_suffix(')'))
    {
        return parse_paint(inner.split(',').next()?);
    }
    if let Some(hex) = text.strip_prefix('#') {
        return Color::from_hex(hex).map(Paint::Color);
    }
    if let Some(inner) = text
        .strip_prefix("rgb(")
        .or_else(|| text.strip_prefix("rgba("))
        .and_then(|r| r.strip_suffix(')'))
    {
        let parts: Vec<u8> = inner
            .split(',')
            .take(3)
            .filter_map(|p| p.trim().parse::<f32>().ok())
            .map(|c| c.clamp(0.0, 255.0) as u8)
            .collect();
        return match parts[..] {
            [red, green, blue] => Some(Paint::Color(Color(red, green, blue, 255))),
            _ => None,
        };
    }
    NAMED
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(text))
        .map(|(_, c)| Paint::Color(*c))
}

/// Converts a paint into the color Cardinal stores, with `none` as fully transparent.
pub(crate) fn paint_color(paint: Paint) -> Color {
    match paint {
        Paint::None => TRANSPARENT,
        Paint::Color(color) => color,
    }
}

/// Formats a Cardinal color for a draw.io style; fully transparent colors become `none`.
pub(crate) fn format_color(color: Color) -> String {
    match color.3 {
        0 => "none".to_string(),
        _ => color.to_hex(),
    }
}

/// Formats a number the way draw.io writes it: no trailing `.0` and at most three decimals.
pub(crate) fn num(value: f32) -> String {
    cardinal_core::codec::number(value, 3)
}
