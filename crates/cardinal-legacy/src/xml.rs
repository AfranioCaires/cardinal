//! Minimal XML reader for brModelo exports.
//!
//! [`parse`] builds an [`XmlNode`] tree from text. It supports what the legacy writer emits: elements, quoted attributes, character data, CDATA, comments and the five predefined entities plus numeric references. DTDs, namespaces and entity definitions are skipped, not interpreted. [`decode_text`] turns raw bytes into text first, because legacy files are not always valid UTF-8.

/// An XML element. Text of a node that has child elements is discarded when it is only whitespace.
#[derive(Clone, Debug, Default)]
pub struct XmlNode {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<XmlNode>,
    pub text: String,
}

impl XmlNode {
    /// Value of the attribute `name`, if present.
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

/// Decodes file bytes to a string, dropping a UTF-8 byte order mark.
///
/// The legacy app saves in the platform charset while declaring UTF-8, so invalid UTF-8 is decoded as Windows-1252.
pub fn decode_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| cp1252(b)).collect(),
    }
}

fn cp1252(b: u8) -> char {
    const HI: [u16; 32] = [
        0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160,
        0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013,
        0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
    ];
    if (0x80..0xA0).contains(&b) {
        char::from_u32(HI[(b - 0x80) as usize] as u32).unwrap_or('\u{FFFD}')
    } else {
        b as char
    }
}

/// A syntax error, reported with the byte offset where parsing stopped.
#[derive(Debug)]
pub struct XmlError {
    /// Byte offset into the source text.
    pub pos: usize,
    pub msg: &'static str,
}

impl std::fmt::Display for XmlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&cardinal_i18n::tr!(
            "legacy.xml.invalid",
            pos = self.pos,
            msg = self.msg
        ))
    }
}

impl std::error::Error for XmlError {}

/// Parses `src` into a synthetic `#document` node whose children are the top-level elements.
///
/// Unclosed elements are closed at the end of input rather than rejected. Closing tag names are not checked against their opening tags.
pub fn parse(src: &str) -> Result<XmlNode, XmlError> {
    let mut p = P {
        s: src.as_bytes(),
        i: 0,
    };
    let mut stack: Vec<XmlNode> = vec![XmlNode {
        name: "#document".into(),
        ..Default::default()
    }];
    while p.i < p.s.len() {
        if p.starts("<?") {
            p.skip_past("?>")?;
            continue;
        }
        if p.starts("<!--") {
            p.skip_past("-->")?;
            continue;
        }
        if p.starts("<![CDATA[") {
            let start = p.i + 9;
            p.skip_past("]]>")?;
            stack
                .last_mut()
                .unwrap()
                .text
                .push_str(&src[start..p.i - 3]);
            continue;
        }
        if p.starts("<!") {
            p.skip_past(">")?;
            continue;
        }
        if p.starts("</") {
            p.i += 2;
            let _name = p.name()?;
            p.skip_past(">")?;
            if stack.len() < 2 {
                return Err(p.err(cardinal_i18n::tr!("legacy.xml.close_without_open")));
            }
            let node = stack.pop().unwrap();
            stack.last_mut().unwrap().children.push(node);
            continue;
        }
        if p.peek() == b'<' {
            p.i += 1;
            let name = p.name()?;
            let mut node = XmlNode {
                name,
                ..Default::default()
            };
            loop {
                p.ws();
                match p.peek() {
                    b'/' => {
                        p.i += 1;
                        p.expect(b'>')?;
                        stack.last_mut().unwrap().children.push(node);
                        break;
                    }
                    b'>' => {
                        p.i += 1;
                        stack.push(node);
                        break;
                    }
                    0 => return Err(p.err(cardinal_i18n::tr!("legacy.xml.unexpected_end"))),
                    _ => {
                        let k = p.name()?;
                        p.ws();
                        p.expect(b'=')?;
                        p.ws();
                        let q = p.peek();
                        if q != b'"' && q != b'\'' {
                            return Err(p.err(cardinal_i18n::tr!("legacy.xml.unquoted_attribute")));
                        }
                        p.i += 1;
                        let start = p.i;
                        while p.i < p.s.len() && p.s[p.i] != q {
                            p.i += 1;
                        }
                        let v = unescape(&src[start..p.i]);
                        p.i += 1;
                        node.attrs.push((k, v));
                    }
                }
            }
            continue;
        }
        let start = p.i;
        while p.i < p.s.len() && p.s[p.i] != b'<' {
            p.i += 1;
        }
        stack
            .last_mut()
            .unwrap()
            .text
            .push_str(&unescape(&src[start..p.i]));
    }
    while stack.len() > 1 {
        let node = stack.pop().unwrap();
        stack.last_mut().unwrap().children.push(node);
    }
    let mut doc = stack.pop().unwrap();
    fn trim(n: &mut XmlNode) {
        if !n.children.is_empty() && n.text.trim().is_empty() {
            n.text.clear();
        }
        n.children.iter_mut().for_each(trim);
    }
    trim(&mut doc);
    Ok(doc)
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn peek(&self) -> u8 {
        self.s.get(self.i).copied().unwrap_or(0)
    }
    fn starts(&self, t: &str) -> bool {
        self.s[self.i..].starts_with(t.as_bytes())
    }
    fn err(&self, msg: &'static str) -> XmlError {
        XmlError { pos: self.i, msg }
    }
    fn skip_past(&mut self, t: &str) -> Result<(), XmlError> {
        match self.s[self.i..]
            .windows(t.len())
            .position(|w| w == t.as_bytes())
        {
            Some(n) => {
                self.i += n + t.len();
                Ok(())
            }
            None => Err(self.err(cardinal_i18n::tr!("legacy.xml.unclosed_block"))),
        }
    }
    fn ws(&mut self) {
        while self.peek().is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn expect(&mut self, c: u8) -> Result<(), XmlError> {
        if self.peek() == c {
            self.i += 1;
            Ok(())
        } else {
            Err(self.err(cardinal_i18n::tr!("legacy.xml.unexpected_char")))
        }
    }
    fn name(&mut self) -> Result<String, XmlError> {
        let start = self.i;
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c.is_ascii_whitespace() || matches!(c, b'>' | b'/' | b'=') {
                break;
            }
            self.i += 1;
        }
        if self.i == start {
            return Err(self.err(cardinal_i18n::tr!("legacy.xml.name_expected")));
        }
        Ok(String::from_utf8_lossy(&self.s[start..self.i]).into_owned())
    }
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|&e| e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let ch = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => entity[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic() {
        let d = parse(r#"<?xml version="1.0"?><A x="1&amp;2"><B/><C>t&lt;x</C></A>"#).unwrap();
        let a = &d.children[0];
        assert_eq!(a.attr("x"), Some("1&2"));
        assert_eq!(a.child("C").unwrap().text, "t<x");
    }

    #[test]
    fn cp1252_fallback() {
        assert_eq!(decode_text(&[b'C', 0xF3, b'd']), "Cód");
        assert_eq!(decode_text("Có".as_bytes()), "Có");
    }
}
