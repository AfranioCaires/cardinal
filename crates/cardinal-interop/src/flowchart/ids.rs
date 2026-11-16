use std::collections::HashSet;

use cardinal_core::codec::unique_name;
use cardinal_core::{Diagram, ElementId};

use super::emitted;

/// Longest slug taken from a label, in bytes, before deduplication suffixes.
const MAX_SLUG: usize = 32;

// Words the Mermaid flowchart lexer reads as keywords when they stand alone as a node id.
const RESERVED: &[&str] = &[
    "end",
    "graph",
    "flowchart",
    "subgraph",
    "style",
    "class",
    "classdef",
    "click",
    "linkstyle",
    "direction",
    "default",
];

/// The node id the [`super::flowchart`] writer gives each shape and text element, in element order.
///
/// Ids are lowercase ASCII slugs of the label (accents folded, other characters turned into `_`),
/// prefixed with `n_` when they would start with a digit or be a Mermaid keyword. An element with no
/// usable label gets `n<element id>`. Repeated slugs get `_2`, `_3`, ... in element order, so the
/// result is deterministic and lets an editor map text lines back to elements.
pub fn mermaid_ids(diagram: &Diagram) -> Vec<(ElementId, String)> {
    let mut used = HashSet::new();
    diagram
        .elements
        .iter()
        .filter(|e| emitted(e))
        .map(|element| {
            let base = slug(&element.text).unwrap_or_else(|| format!("n{}", element.id.0));
            let id = unique_name(&base, "_", |n| used.contains(n));
            used.insert(id.clone());
            (element.id, id)
        })
        .collect()
}

/// Lowercase ASCII slug of `label`, or `None` when nothing usable remains.
fn slug(label: &str) -> Option<String> {
    let mut sanitized = cardinal_core::convert::sanitize(label).to_ascii_lowercase();
    sanitized.truncate(MAX_SLUG);
    let text = sanitized.trim_matches('_');
    if text.is_empty() {
        return None;
    }
    let bad_start = text.starts_with(|c: char| c.is_ascii_digit());
    if bad_start || RESERVED.contains(&text) {
        return Some(format!("n_{text}"));
    }
    Some(text.to_string())
}
