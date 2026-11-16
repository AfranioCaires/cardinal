//! The four standard PDF fonts used for export and their text metrics.
//!
//! Because fonts are not embedded, width must be computed from the published Adobe AFM advance widths
//! (in 1/1000 em) to align and center text. Accented letters are measured as their base letter.

/// A standard font; the italic variant is used for non-bold italic text and monospace wins over both.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Font {
    Regular,
    Bold,
    Italic,
    Mono,
}

impl Font {
    /// Every font with its resource tag in the page and its PDF base font name.
    pub(super) const ALL: [(Font, &'static str, &'static str); 4] = [
        (Font::Regular, "F1", "Helvetica"),
        (Font::Bold, "F2", "Helvetica-Bold"),
        (Font::Italic, "F3", "Helvetica-Oblique"),
        (Font::Mono, "F4", "Courier"),
    ];

    /// The font for text that is monospace, bold or italic.
    pub(super) fn pick(mono: bool, bold: bool, italic: bool) -> Font {
        if mono {
            return Font::Mono;
        }
        if bold {
            return Font::Bold;
        }
        if italic {
            return Font::Italic;
        }
        Font::Regular
    }

    pub(super) fn tag(self) -> &'static str {
        Font::ALL.iter().find(|f| f.0 == self).map_or("F1", |f| f.1)
    }

    pub(super) fn width(self, character: char) -> f32 {
        let character = cardinal_core::text::base_letter(character);
        let i = (character as usize).wrapping_sub(32);
        match self {
            Font::Mono => 600.0,
            Font::Bold => HELVETICA_BOLD.get(i).copied().unwrap_or(611) as f32,
            Font::Regular | Font::Italic => HELVETICA.get(i).copied().unwrap_or(556) as f32,
        }
    }

    /// Width of `text` in points at font size `size`.
    pub(super) fn text_width(self, text: &str, size: f32) -> f32 {
        text.chars().map(|c| self.width(c)).sum::<f32>() * size / 1000.0
    }
}

// Adobe AFM Helvetica advances, ASCII 32..=126.
pub(super) const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

// Adobe AFM Helvetica-Bold advances, ASCII 32..=126.
pub(super) const HELVETICA_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// Encodes `text` as a PDF literal string in WinAnsi, escaping parentheses and backslashes.
///
/// Characters that WinAnsi lacks become `?`; the typographic punctuation in the 0x80 to 0x97 range is mapped explicitly.
pub(super) fn pdf_string(text: &str) -> Vec<u8> {
    const EXTRA: [(char, u8); 9] = [
        ('€', 0x80),
        ('…', 0x85),
        ('‘', 0x91),
        ('’', 0x92),
        ('“', 0x93),
        ('”', 0x94),
        ('•', 0x95),
        ('–', 0x96),
        ('—', 0x97),
    ];
    let mut out = vec![b'('];
    for character in text.chars() {
        let byte = match character as u32 {
            0x20..=0x7E | 0xA0..=0xFF => character as u32 as u8,
            _ => EXTRA
                .iter()
                .find(|e| e.0 == character)
                .map_or(b'?', |e| e.1),
        };
        if matches!(byte, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(byte);
    }
    out.push(b')');
    out
}
