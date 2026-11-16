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
            Some(entry) => entry.1 = value,
            None => self.attrs.push((key.to_string(), value)),
        }
    }

    /// Builder form of [`Node::set`].
    pub fn with(mut self, key: &str, value: impl Into<String>) -> Self {
        self.set(key, value);
        self
    }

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
        for (k, text) in &self.attrs {
            out.push(' ');
            out.push_str(k);
            out.push_str("=\"");
            escape_into(out, text);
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
            for child in &self.children {
                child.write(out, depth + 1);
            }
            out.push_str(&pad);
        }
        out.push_str("</");
        out.push_str(&self.name);
        out.push_str(">\n");
    }

    /// [`Node::write`] into a new string with no indentation.
    pub fn to_xml(&self) -> String {
        let mut text = String::new();
        self.write(&mut text, 0);
        text
    }
}

/// Escapes `text` for use in an attribute or text, writing newlines as character references
/// so attribute values keep them.
pub(crate) fn escape_into(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '\n' => out.push_str("&#xa;"),
            '\t' => out.push_str("&#9;"),
            '\r' => {}
            other => match cardinal_core::codec::xml_entity(other) {
                Some(entity) => out.push_str(entity),
                None => out.push(other),
            },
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
            Event::Start(tag) => stack.push(start(&tag)?),
            Event::Empty(tag) => {
                let node = start(&tag)?;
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
            Event::Text(text) => top(&mut stack)
                .text
                .push_str(&text.xml_content(XmlVersion::Implicit1_0)),
            Event::CData(data) => top(&mut stack)
                .text
                .push_str(&data.xml_content(XmlVersion::Implicit1_0)),
            Event::GeneralRef(reference) => {
                let name = reference.into_inner();
                let resolved = cardinal_readers::xml::entity(&name)
                    .ok_or_else(|| Error::Xml(format!("unknown entity &{name};")))?;
                top(&mut stack).text.push(resolved);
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

fn start(bytes_start: &BytesStart<'_>) -> Result<Node, Error> {
    let mut node = Node::new(bytes_start.name().as_ref());
    for parsed in bytes_start.attributes() {
        let attribute = parsed.map_err(|e| Error::Xml(e.to_string()))?;
        let value = attribute
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|e| Error::Xml(e.to_string()))?;
        node.attrs
            .push((attribute.key.as_ref().to_string(), value.into_owned()));
    }
    Ok(node)
}
