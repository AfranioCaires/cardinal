use serde::{Deserialize, Serialize};

use crate::geom::Color;

/// A stretch of an element's text with its own weight, slant or color, as byte offsets into the text.
///
/// `None` keeps what the element's font says, so a stretch can also turn the bold of a bold label off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
}

/// Styled stretches of an element's text, such as the bold and colored words of an imported draw.io label.
///
/// They describe `text` only; once the element's text is edited they are ignored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RichText {
    pub text: String,
    pub spans: Vec<Span>,
}

impl RichText {
    /// The spans, or none when they were made for a different text.
    pub fn spans_for(&self, text: &str) -> &[Span] {
        if self.text != text {
            return &[];
        }
        &self.spans
    }
}
