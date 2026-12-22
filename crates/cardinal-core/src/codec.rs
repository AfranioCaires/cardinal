//! Small value codecs shared by the import and export crates: escaping, number formatting, unique naming,
//! the keys Cardinal leaves in foreign files and the flat text of elements with structured content.
//!
//! Colors are parsed and written by [`crate::Color::from_hex`], [`crate::Color::to_hex`] and
//! [`crate::Color::to_hex_alpha`].

use crate::model::{Element, ElementKind};

/// Key Cardinal adds to the shapes it writes into foreign files (a draw.io style, an Excalidraw `customData`),
/// naming the catalogue shape so it reads back exactly.
pub const SHAPE_KEY: &str = "cardinalShape";

/// Key next to [`SHAPE_KEY`] naming the bundled service icon a shape shows.
pub const ICON_KEY: &str = "cardinalIcon";

/// The entity XML and HTML need for `character` in text or in a double-quoted attribute: `&`, `<`, `>` and `"`.
pub fn xml_entity(character: char) -> Option<&'static str> {
    match character {
        '&' => Some("&amp;"),
        '<' => Some("&lt;"),
        '>' => Some("&gt;"),
        '"' => Some("&quot;"),
        _ => None,
    }
}

/// `text` safe in HTML text and in attributes quoted either way: [`xml_entity`] plus `'` as `&#39;`.
pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match (character, xml_entity(character)) {
            (_, Some(entity)) => out.push_str(entity),
            ('\'', None) => out.push_str("&#39;"),
            (character, None) => out.push(character),
        }
    }
    out
}

/// `text` safe in XML or HTML text and in double-quoted attributes: [`xml_entity`] alone, `'` left as it is.
pub fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match xml_entity(character) {
            Some(entity) => out.push_str(entity),
            None => out.push(character),
        }
    }
    out
}

/// The bytes of URL-encoded `text`, where `%41` stands for `A`; malformed escapes are kept as they are.
pub fn percent_decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        if let (b'%', Some(value)) = (byte, hex) {
            out.push(value);
            i += 3;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    out
}

/// Gregorian year, month and day of a day count since 1970-01-01.
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    // Howard Hinnant, civil_from_days: https://howardhinnant.github.io/date_algorithms.html#civil_from_days
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let doe = shifted - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// The CRC-32 of PNG chunks and ZIP entries (ISO 3309, reflected, polynomial `0xEDB88320`), computed bit by bit:
/// what Cardinal checksums is a few kilobytes.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// Appends to `out` the PNG chunk of type `kind` holding `data`, with its length and checksum.
pub fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend(kind);
    out.extend(data);
    let crc = crc32(out.get(start..).unwrap_or_default());
    out.extend(crc.to_be_bytes());
}

/// `value` rounded to `decimals` places, without a trailing `.0` and never as `-0`.
///
/// ```
/// use cardinal_core::codec::number;
///
/// assert_eq!(number(12.0, 3), "12");
/// assert_eq!(number(0.12345, 3), "0.123");
/// assert_eq!(number(-0.01, 1), "0");
/// ```
pub fn number(value: f32, decimals: i32) -> String {
    let scale = 10f32.powi(decimals);
    let rounded = (value * scale).round() / scale;
    if rounded == 0.0 {
        return "0".into();
    }
    format!("{rounded}")
}

/// `text` on a single line: runs of white space, line breaks included, made one space, and the ends trimmed.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `base` when `taken` says it is free, else `base{sep}2`, `base{sep}3`... the first free one.
pub fn unique_name(base: &str, sep: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = base.to_string();
    let mut suffix = 1;
    while taken(&name) {
        suffix += 1;
        name = format!("{base}{sep}{suffix}");
    }
    name
}

/// The text `element` shows when its content is more than [`Element::text`]: a table's name, then the `rule` line when
/// given, then one `name: type` line per field; a legend's title then its items. Other elements give their text.
pub fn flat_text(element: &Element, rule: Option<&str>) -> String {
    match &element.kind {
        ElementKind::Table(table) => {
            let fields: Vec<String> = table
                .fields
                .iter()
                .map(|f| match f.data_type.as_str() {
                    "" => f.name.clone(),
                    ty => format!("{}: {ty}", f.name),
                })
                .collect();
            let head = match rule {
                Some(rule) => format!("{}\n{rule}", element.text),
                None => element.text.clone(),
            };
            format!("{head}\n{}", fields.join("\n"))
        }
        ElementKind::Legend { items } => std::iter::once(element.text.as_str())
            .chain(items.iter().map(|i| i.text.as_str()))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => element.text.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_read_back_what_they_write() {
        let color = crate::Color(0x12, 0xab, 0xef, 0x80);
        assert_eq!(color.to_hex(), "#12ABEF");
        assert_eq!(color.to_hex_alpha(), "#12ABEF80");
        assert_eq!(crate::Color::from_hex(&color.to_hex_alpha()), Some(color));
        assert_eq!(crate::Color::from_hex("#12abe"), None);
    }

    #[test]
    fn escaping_covers_markup_and_both_quotes() {
        assert_eq!(
            escape_html("a<b & \"c\" 'd'"),
            "a&lt;b &amp; &quot;c&quot; &#39;d&#39;"
        );
    }

    #[test]
    fn xml_escaping_leaves_the_apostrophe() {
        assert_eq!(
            escape_xml("a<b & \"c\" 'd'"),
            "a&lt;b &amp; &quot;c&quot; 'd'"
        );
    }

    #[test]
    fn civil_dates_match_known_days() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(civil_from_days(20_767), (2026, 11, 10));
    }

    #[test]
    fn crc_matches_the_png_and_zip_reference_values() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn one_line_collapses_white_space() {
        assert_eq!(one_line("  a \n\t b  c "), "a b c");
    }

    #[test]
    fn unique_names_count_up_from_two() {
        let used = ["a", "a-2"];
        assert_eq!(unique_name("a", "-", |n| used.contains(&n)), "a-3");
        assert_eq!(unique_name("b", "-", |n| used.contains(&n)), "b");
    }
}
