//! A small XML writer that escapes every value, so the packages are well formed whatever the labels hold.

pub(crate) const RELATIONSHIP: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(crate) const NS_PACKAGE_RELATIONSHIPS: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships";

/// The Office 2016 extension that gives a picture its SVG drawing, and its namespace.
const SVG_EXTENSION: &str = "{96DAC541-7B7A-43D3-8B79-37D633B846F1}";
const NS_SVG: &str = "http://schemas.microsoft.com/office/drawing/2016/SVG/main";

/// The `a:extLst` of an `a:blip` whose SVG is the media of `relationship`.
pub(crate) fn svg_blip(xml: &mut Xml, relationship: &str) {
    xml.start("a:extLst", &[]);
    xml.start("a:ext", &[("uri", SVG_EXTENSION)]);
    xml.empty(
        "asvg:svgBlip",
        &[("xmlns:asvg", NS_SVG), ("r:embed", relationship)],
    );
    xml.end().end();
}

/// The `_rels/.rels` of a package: its main part `target`, of relationship type `kind`, and both property parts.
pub(crate) fn package_relationships(kind: &str, target: &str) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("Relationships", &[("xmlns", NS_PACKAGE_RELATIONSHIPS)]);
    let parts = [
        ("rId1", kind, target),
        (
            "rId2",
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties",
            "docProps/core.xml",
        ),
        (
            "rId3",
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties",
            "docProps/app.xml",
        ),
    ];
    for (id, kind, target) in parts {
        xml.empty(
            "Relationship",
            &[("Id", id), ("Type", kind), ("Target", target)],
        );
    }
    xml.finish()
}

/// Builds one XML part. Elements are opened with [`Xml::start`] and must be closed with [`Xml::end`].
pub struct Xml {
    out: String,
    open: Vec<String>,
}

impl Xml {
    pub fn new() -> Self {
        Self {
            out: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n"),
            open: Vec::new(),
        }
    }

    pub fn start(&mut self, name: &str, attributes: &[(&str, &str)]) -> &mut Self {
        self.tag(name, attributes, false);
        self.open.push(name.to_string());
        self
    }

    pub fn empty(&mut self, name: &str, attributes: &[(&str, &str)]) -> &mut Self {
        self.tag(name, attributes, true);
        self
    }

    pub fn text(&mut self, text: &str) -> &mut Self {
        escape_into(&mut self.out, text, false);
        self
    }

    pub fn end(&mut self) -> &mut Self {
        let Some(name) = self.open.pop() else {
            return self;
        };
        self.out.push_str("</");
        self.out.push_str(&name);
        self.out.push('>');
        self
    }

    /// Closes the elements still open and returns the document.
    pub fn finish(mut self) -> Vec<u8> {
        while !self.open.is_empty() {
            self.end();
        }
        self.out.into_bytes()
    }

    fn tag(&mut self, name: &str, attributes: &[(&str, &str)], closed: bool) {
        self.out.push('<');
        self.out.push_str(name);
        for (key, value) in attributes {
            self.out.push(' ');
            self.out.push_str(key);
            self.out.push_str("=\"");
            escape_into(&mut self.out, value, true);
            self.out.push('"');
        }
        self.out.push_str(if closed { "/>" } else { ">" });
    }
}

/// Appends `text` with the XML metacharacters escaped and the characters XML 1.0 forbids dropped. Line breaks
/// survive in text content and become character references in attributes.
fn escape_into(out: &mut String, text: &str, attribute: bool) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\n' if attribute => out.push_str("&#10;"),
            '\n' | '\t' => out.push(c),
            c if c.is_control() || matches!(c, '\u{FFFE}' | '\u{FFFF}') => {}
            c => out.push(c),
        }
    }
}

/// A number as short XML text: no trailing zeros, at most six decimals.
pub fn num(value: f32) -> String {
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}
