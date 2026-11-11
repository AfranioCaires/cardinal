use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use crate::Error;

/// An XML element with its attributes in document order, its child elements and its direct text.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
    pub text: String,
}

impl Node {
    /// An element with no attributes or content.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            ..Self::default()
        }
    }

    /// Value of attribute `key`.
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Attribute `key` parsed as a number, or `0` when missing or malformed.
    pub fn num(&self, key: &str) -> f32 {
        self.attr(key).and_then(|v| v.parse().ok()).unwrap_or(0.0)
    }

    /// Sets attribute `key`, replacing it in place or appending it.
    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into();
        match self.attrs.iter_mut().find(|(k, _)| k == key) {
            Some(a) => a.1 = value,
            None => self.attrs.push((key.to_string(), value)),
        }
    }

    /// Builder form of [`Node::set`].
    pub fn with(mut self, key: &str, value: impl Into<String>) -> Self {
        self.set(key, value);
        self
    }

    /// Removes attribute `key`.
    pub fn unset(&mut self, key: &str) {
        self.attrs.retain(|(k, _)| k != key);
    }

    /// First child element named `name`.
    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    /// Serializes the element and its subtree, indented by `depth` levels.
    pub fn write(&self, out: &mut String, depth: usize) {
        let pad = "  ".repeat(depth);
        out.push_str(&pad);
        out.push('<');
        out.push_str(&self.name);
        for (k, v) in &self.attrs {
            out.push(' ');
            out.push_str(k);
            out.push_str("=\"");
            escape_into(out, v);
            out.push('"');
        }
        if self.children.is_empty() && self.text.is_empty() {
            out.push_str(" />\n");
            return;
        }
        out.push('>');
        escape_into(out, &self.text);
        if !self.children.is_empty() {
            out.push('\n');
            for c in &self.children {
                c.write(out, depth + 1);
            }
            out.push_str(&pad);
        }
        out.push_str("</");
        out.push_str(&self.name);
        out.push_str(">\n");
    }

    /// [`Node::write`] into a new string with no indentation.
    pub fn to_xml(&self) -> String {
        let mut s = String::new();
        self.write(&mut s, 0);
        s
    }
}

/// Escapes `s` for use in an attribute or text, writing newlines as character references
/// so attribute values keep them.
pub(crate) fn escape_into(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#xa;"),
            '\t' => out.push_str("&#9;"),
            '\r' => {}
            c => out.push(c),
        }
    }
}

/// Parses `xml` into its root element.
pub(crate) fn parse(xml: &str) -> Result<Node, Error> {
    let mut reader = Reader::from_str(xml);
    let mut stack = vec![Node::new("#document")];
    let err = |e: &dyn std::fmt::Display| Error::Xml(e.to_string());
    loop {
        let event = reader.read_event().map_err(|e| err(&e))?;
        match event {
            Event::Start(s) => stack.push(start(&s)?),
            Event::Empty(s) => {
                let node = start(&s)?;
                top(&mut stack).children.push(node);
            }
            Event::End(_) => {
                let node = stack.pop().filter(|_| !stack.is_empty());
                let mut node = node.ok_or_else(|| Error::Xml("unbalanced end tag".into()))?;
                // Indentation between child elements is not content in draw.io files.
                if node.text.trim().is_empty() {
                    node.text.clear();
                }
                top(&mut stack).children.push(node);
            }
            Event::Text(t) => top(&mut stack)
                .text
                .push_str(&t.xml_content(XmlVersion::Implicit1_0)),
            Event::CData(c) => top(&mut stack)
                .text
                .push_str(&c.xml_content(XmlVersion::Implicit1_0)),
            Event::GeneralRef(r) => {
                let name = r.into_inner();
                let resolved = resolve_entity(&name)
                    .ok_or_else(|| Error::Xml(format!("unknown entity &{name};")))?;
                top(&mut stack).text.push_str(&resolved);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err(Error::Xml("unexpected end of document".into()));
    }
    let doc = stack.pop().unwrap_or_default();
    doc.children
        .into_iter()
        .next()
        .ok_or_else(|| Error::Xml("empty document".into()))
}

fn top(stack: &mut [Node]) -> &mut Node {
    // The document holder at index 0 is never popped, so the stack is never empty here.
    let last = stack.len() - 1;
    &mut stack[last]
}

fn start(s: &BytesStart<'_>) -> Result<Node, Error> {
    let mut node = Node::new(s.name().as_ref());
    for a in s.attributes() {
        let a = a.map_err(|e| Error::Xml(e.to_string()))?;
        let value = a
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|e| Error::Xml(e.to_string()))?;
        node.attrs
            .push((a.key.as_ref().to_string(), value.into_owned()));
    }
    Ok(node)
}

/// Resolves a predefined XML entity or a numeric character reference given without `&` and `;`.
pub(crate) fn resolve_entity(name: &str) -> Option<String> {
    let named = match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    };
    if let Some(c) = named {
        return Some(c.to_string());
    }
    let num = name.strip_prefix('#')?;
    let code = match num.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
        None => num.parse().ok()?,
    };
    char::from_u32(code).map(String::from)
}
