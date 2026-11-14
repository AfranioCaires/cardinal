//! Low-level XML text builder used by [`super::to_xml`].
//!
//! [`W`] appends indented tags to a string. Attribute and text escaping keeps newlines and tabs, which brModelo 3's loader preserves in notes, and drops other control characters, which XML 1.0 forbids.

use cardinal_core::*;

/// Escapes `s` for a double-quoted attribute, encoding line breaks and tabs as character references so they survive attribute-value normalization.
pub(super) fn esc_attr(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\n' => o.push_str("&#10;"),
            '\r' => o.push_str("&#13;"),
            '\t' => o.push_str("&#9;"),
            c if (c as u32) < 0x20 => {}
            _ => o.push(c),
        }
    }
    o
}

/// Escapes `s` for element content. Carriage returns are encoded to survive line-ending normalization.
pub(super) fn esc_text(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '\r' => o.push_str("&#13;"),
            '\n' | '\t' => o.push(c),
            c if (c as u32) < 0x20 => {}
            _ => o.push(c),
        }
    }
    o
}

/// Rounds to the nearest integer; non-finite values become 0.
pub(super) fn int(v: f32) -> i64 {
    if v.is_finite() {
        v.round() as i64
    } else {
        0
    }
}

/// Indenting XML writer. `s` is the output and `depth` the current nesting level.
pub(super) struct W {
    pub(super) s: String,
    pub(super) depth: usize,
}

impl W {
    pub(super) fn pad(&mut self) {
        self.s.push('\n');
        for _ in 0..self.depth {
            self.s.push_str("  ");
        }
    }
    pub(super) fn open(&mut self, tag: &str, attrs: &[(&str, String)]) {
        self.pad();
        self.s.push('<');
        self.s.push_str(tag);
        for (k, v) in attrs {
            self.s.push_str(&format!(" {k}=\"{}\"", esc_attr(v)));
        }
        self.s.push('>');
        self.depth += 1;
    }
    pub(super) fn close(&mut self, tag: &str) {
        self.depth -= 1;
        self.pad();
        self.s.push_str(&format!("</{tag}>"));
    }
    pub(super) fn empty(&mut self, tag: &str, attrs: &[(&str, String)]) {
        self.pad();
        self.s.push('<');
        self.s.push_str(tag);
        for (k, v) in attrs {
            self.s.push_str(&format!(" {k}=\"{}\"", esc_attr(v)));
        }
        self.s.push_str("/>");
    }
    /// Writes `<tag>text</tag>`, or a self-closing tag when `v` is empty.
    pub(super) fn text(&mut self, tag: &str, v: &str) {
        self.pad();
        if v.is_empty() {
            self.s.push_str(&format!("<{tag}/>"));
        } else {
            self.s.push_str(&format!("<{tag}>{}</{tag}>", esc_text(v)));
        }
    }
    /// Writes `<tag Valor="v"/>`, the shape of every scalar property.
    pub(super) fn val(&mut self, tag: &str, v: impl ToString) {
        self.empty(tag, &[("Valor", v.to_string())]);
    }
    /// Writes the `Height`, `Left`, `Top` and `Width` attributes brModelo 3's loader expects.
    pub(super) fn rect(&mut self, tag: &str, r: Rect) {
        self.empty(
            tag,
            &[
                ("Height", int(r.h).to_string()),
                ("Left", int(r.x).to_string()),
                ("Top", int(r.y).to_string()),
                ("Width", int(r.w).to_string()),
            ],
        );
    }
    /// Writes the `Fonte` element of font `f`.
    pub(super) fn font(&mut self, f: &Font) {
        self.empty(
            "Fonte",
            &[
                ("Estilo", f.brmodelo_style().to_string()),
                ("Nome", f.family.clone()),
                ("Tamanho", int(f.size).max(1).to_string()),
            ],
        );
    }
    /// Writes the `Fonte` of element `e`, the default font when it has none.
    pub(super) fn element_font(&mut self, e: &Element) {
        self.font(&e.style.font.clone().unwrap_or_default());
    }
}
