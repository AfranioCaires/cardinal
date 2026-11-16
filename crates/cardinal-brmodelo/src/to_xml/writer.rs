//! Low-level XML text builder used by [`super::to_xml`].
//!
//! [`W`] appends indented tags to a string. Attribute and text escaping keeps newlines and tabs, which brModelo 3's loader preserves in notes, and drops other control characters, which XML 1.0 forbids.

use cardinal_core::*;

/// Escapes `input` for a double-quoted attribute, encoding line breaks and tabs as character references so they survive attribute-value normalization.
pub(super) fn esc_attr(input: &str) -> String {
    let mut text = String::with_capacity(input.len());
    for character in input.chars() {
        match character {
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '>' => text.push_str("&gt;"),
            '"' => text.push_str("&quot;"),
            '\n' => text.push_str("&#10;"),
            '\r' => text.push_str("&#13;"),
            '\t' => text.push_str("&#9;"),
            character if (character as u32) < 0x20 => {}
            _ => text.push(character),
        }
    }
    text
}

/// Escapes `input` for element content. Carriage returns are encoded to survive line-ending normalization.
pub(super) fn esc_text(input: &str) -> String {
    let mut text = String::with_capacity(input.len());
    for character in input.chars() {
        match character {
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '>' => text.push_str("&gt;"),
            '\r' => text.push_str("&#13;"),
            '\n' | '\t' => text.push(character),
            character if (character as u32) < 0x20 => {}
            _ => text.push(character),
        }
    }
    text
}

/// Rounds to the nearest integer; non-finite values become 0.
pub(super) fn int(value: f32) -> i64 {
    if value.is_finite() {
        value.round() as i64
    } else {
        0
    }
}

/// Indenting XML writer. `s` is the output and `depth` the current nesting level.
pub(super) struct W {
    pub(super) text: String,
    pub(super) depth: usize,
}

impl W {
    pub(super) fn pad(&mut self) {
        self.text.push('\n');
        for _ in 0..self.depth {
            self.text.push_str("  ");
        }
    }
    pub(super) fn open(&mut self, tag: &str, attrs: &[(&str, String)]) {
        self.pad();
        self.text.push('<');
        self.text.push_str(tag);
        for (k, text) in attrs {
            self.text.push_str(&format!(" {k}=\"{}\"", esc_attr(text)));
        }
        self.text.push('>');
        self.depth += 1;
    }
    pub(super) fn close(&mut self, tag: &str) {
        self.depth -= 1;
        self.pad();
        self.text.push_str(&format!("</{tag}>"));
    }
    pub(super) fn empty(&mut self, tag: &str, attrs: &[(&str, String)]) {
        self.pad();
        self.text.push('<');
        self.text.push_str(tag);
        for (k, text) in attrs {
            self.text.push_str(&format!(" {k}=\"{}\"", esc_attr(text)));
        }
        self.text.push_str("/>");
    }
    /// Writes `<tag>text</tag>`, or a self-closing tag when `text` is empty.
    pub(super) fn text(&mut self, tag: &str, text: &str) {
        self.pad();
        if text.is_empty() {
            self.text.push_str(&format!("<{tag}/>"));
        } else {
            self.text
                .push_str(&format!("<{tag}>{}</{tag}>", esc_text(text)));
        }
    }
    /// Writes `<tag Valor="v"/>`, the shape of every scalar property.
    pub(super) fn val(&mut self, tag: &str, value: impl ToString) {
        self.empty(tag, &[("Valor", value.to_string())]);
    }
    /// Writes the `Height`, `Left`, `Top` and `Width` attributes brModelo 3's loader expects.
    pub(super) fn rect(&mut self, tag: &str, rect: Rect) {
        self.empty(
            tag,
            &[
                ("Height", int(rect.h).to_string()),
                ("Left", int(rect.x).to_string()),
                ("Top", int(rect.y).to_string()),
                ("Width", int(rect.w).to_string()),
            ],
        );
    }
    /// Writes the `Fonte` element of font `font`.
    pub(super) fn font(&mut self, font: &Font) {
        self.empty(
            "Fonte",
            &[
                ("Estilo", font.brmodelo_style().to_string()),
                ("Nome", font.family.clone()),
                ("Tamanho", int(font.size).max(1).to_string()),
            ],
        );
    }
    /// Writes the `Fonte` of element `element`, the default font when it has none.
    pub(super) fn element_font(&mut self, element: &Element) {
        self.font(&element.style.font.clone().unwrap_or_default());
    }
}
