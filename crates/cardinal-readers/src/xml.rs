//! A small XML reader: [`parse`] builds an [`XmlNode`] tree from text.
//!
//! It reads elements, quoted attributes, character data, CDATA, comments and the five predefined entities plus
//! numeric references. Processing instructions, DTDs and entity definitions are skipped, not interpreted, and
//! prefixed names (`xmi:id`) are kept as written. Decode raw bytes with [`crate::text::decode_text`] first.

/// An XML element. Text of a node that has child elements is discarded when it is only whitespace.
#[derive(Clone, Debug, Default)]
pub struct XmlNode {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<XmlNode>,
    pub text: String,
}

impl XmlNode {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
    /// First direct child element called `name`.
    pub fn child(&self, name: &str) -> Option<&XmlNode> {
        self.children.iter().find(|c| c.name == name)
    }
    /// Direct children called `name`, in document order.
    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a XmlNode> + 'a {
        self.children.iter().filter(move |c| c.name == name)
    }
}

/// A syntax error, reported with the byte offset where parsing stopped.
#[derive(Debug)]
pub struct XmlError {
    /// Byte offset into the source text.
    pub pos: usize,
    pub kind: XmlErrorKind,
}

/// What was wrong at [`XmlError::pos`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XmlErrorKind {
    CloseWithoutOpen,
    UnexpectedEnd,
    UnquotedAttribute,
    UnclosedBlock,
    UnexpectedChar,
    NameExpected,
}

impl std::fmt::Display for XmlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use cardinal_i18n::tr;
        let msg = match self.kind {
            XmlErrorKind::CloseWithoutOpen => tr!("readers.xml.close_without_open"),
            XmlErrorKind::UnexpectedEnd => tr!("readers.xml.unexpected_end"),
            XmlErrorKind::UnquotedAttribute => tr!("readers.xml.unquoted_attribute"),
            XmlErrorKind::UnclosedBlock => tr!("readers.xml.unclosed_block"),
            XmlErrorKind::UnexpectedChar => tr!("readers.xml.unexpected_char"),
            XmlErrorKind::NameExpected => tr!("readers.xml.name_expected"),
        };
        f.write_str(&tr!("readers.xml.invalid", pos = self.pos, msg = msg))
    }
}

impl std::error::Error for XmlError {}

/// Parses `src` into a synthetic `#document` node whose children are the top-level elements.
///
/// Unclosed elements are closed at the end of input rather than rejected. Closing tag names are not checked against their opening tags.
pub fn parse(src: &str) -> Result<XmlNode, XmlError> {
    let mut parser = P {
        s: src.as_bytes(),
        i: 0,
    };
    let mut doc = XmlNode {
        name: "#document".into(),
        ..Default::default()
    };
    let mut stack: Vec<XmlNode> = Vec::new();
    while parser.i < parser.s.len() {
        if parser.starts("<?") {
            parser.skip_past("?>")?;
            continue;
        }
        if parser.starts("<!--") {
            parser.skip_past("-->")?;
            continue;
        }
        if parser.starts("<![CDATA[") {
            let start = parser.i + 9;
            parser.skip_past("]]>")?;
            top(&mut stack, &mut doc)
                .text
                .push_str(&src[start..parser.i - 3]);
            continue;
        }
        if parser.starts("<!") {
            parser.skip_past(">")?;
            continue;
        }
        if parser.starts("</") {
            parser.i += 2;
            let _name = parser.name()?;
            parser.skip_past(">")?;
            let Some(node) = stack.pop() else {
                return Err(parser.err(XmlErrorKind::CloseWithoutOpen));
            };
            top(&mut stack, &mut doc).children.push(node);
            continue;
        }
        if parser.peek() == b'<' {
            parser.i += 1;
            let name = parser.name()?;
            let mut node = XmlNode {
                name,
                ..Default::default()
            };
            loop {
                parser.ws();
                match parser.peek() {
                    b'/' => {
                        parser.i += 1;
                        parser.expect(b'>')?;
                        top(&mut stack, &mut doc).children.push(node);
                        break;
                    }
                    b'>' => {
                        parser.i += 1;
                        stack.push(node);
                        break;
                    }
                    0 => return Err(parser.err(XmlErrorKind::UnexpectedEnd)),
                    _ => {
                        let key = parser.name()?;
                        parser.ws();
                        parser.expect(b'=')?;
                        parser.ws();
                        let quote = parser.peek();
                        if quote != b'"' && quote != b'\'' {
                            return Err(parser.err(XmlErrorKind::UnquotedAttribute));
                        }
                        parser.i += 1;
                        let start = parser.i;
                        while parser.i < parser.s.len() && parser.s[parser.i] != quote {
                            parser.i += 1;
                        }
                        let value = unescape(&src[start..parser.i]);
                        parser.i += 1;
                        node.attrs.push((key, value));
                    }
                }
            }
            continue;
        }
        let start = parser.i;
        while parser.i < parser.s.len() && parser.s[parser.i] != b'<' {
            parser.i += 1;
        }
        top(&mut stack, &mut doc)
            .text
            .push_str(&unescape(&src[start..parser.i]));
    }
    while let Some(node) = stack.pop() {
        top(&mut stack, &mut doc).children.push(node);
    }
    fn trim(node: &mut XmlNode) {
        if !node.children.is_empty() && node.text.trim().is_empty() {
            node.text.clear();
        }
        node.children.iter_mut().for_each(trim);
    }
    trim(&mut doc);
    Ok(doc)
}

/// The innermost open element, or the document itself when none is open.
fn top<'a>(stack: &'a mut [XmlNode], doc: &'a mut XmlNode) -> &'a mut XmlNode {
    match stack.last_mut() {
        Some(node) => node,
        None => doc,
    }
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn peek(&self) -> u8 {
        self.s.get(self.i).copied().unwrap_or(0)
    }
    fn starts(&self, text: &str) -> bool {
        self.s[self.i..].starts_with(text.as_bytes())
    }
    fn err(&self, kind: XmlErrorKind) -> XmlError {
        XmlError { pos: self.i, kind }
    }
    fn skip_past(&mut self, pattern: &str) -> Result<(), XmlError> {
        match self.s[self.i..]
            .windows(pattern.len())
            .position(|w| w == pattern.as_bytes())
        {
            Some(offset) => {
                self.i += offset + pattern.len();
                Ok(())
            }
            None => Err(self.err(XmlErrorKind::UnclosedBlock)),
        }
    }
    fn ws(&mut self) {
        while self.peek().is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn expect(&mut self, byte: u8) -> Result<(), XmlError> {
        if self.peek() == byte {
            self.i += 1;
            Ok(())
        } else {
            Err(self.err(XmlErrorKind::UnexpectedChar))
        }
    }
    fn name(&mut self) -> Result<String, XmlError> {
        let start = self.i;
        while self.i < self.s.len() {
            let byte = self.s[self.i];
            if byte.is_ascii_whitespace() || matches!(byte, b'>' | b'/' | b'=') {
                break;
            }
            self.i += 1;
        }
        if self.i == start {
            return Err(self.err(XmlErrorKind::NameExpected));
        }
        Ok(String::from_utf8_lossy(&self.s[start..self.i]).into_owned())
    }
}

/// `text` with the predefined entities and numeric character references replaced; unknown entities stay as written.
pub fn unescape(text: &str) -> String {
    unescape_with(text, |_| None)
}

/// [`unescape`] that also resolves the entity names `extra` knows, such as the HTML ones (`nbsp`).
pub fn unescape_with<'a>(input: &str, extra: impl Fn(&str) -> Option<&'a str>) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';').filter(|&e| e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        if let Some(character) = entity(name) {
            out.push(character);
        } else if let Some(text) = extra(name) {
            out.push_str(text);
        } else {
            out.push('&');
            rest = &rest[1..];
            continue;
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The character a predefined XML entity or a numeric character reference stands for, given without `&` and `;`.
pub fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let num = name.strip_prefix('#')?;
            let code = match num.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => num.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic() {
        let document =
            parse(r#"<?xml version="1.0"?><A x="1&amp;2"><B/><C>t&lt;x</C></A>"#).unwrap();
        let node = &document.children[0];
        assert_eq!(node.attr("x"), Some("1&2"));
        assert_eq!(node.child("C").unwrap().text, "t<x");
    }
}
