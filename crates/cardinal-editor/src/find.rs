//! Find and replace over the texts of a diagram, ignoring case and accents.

use cardinal_core::layout::element_rect;
use cardinal_core::project::ModelId;
use cardinal_core::text::{fold, replace_folded};
use cardinal_core::{Diagram, Element, ElementId, ElementKind};

use crate::doc::Document;

/// Whether find and replace look at `element`. Cardinalities are left out because they only repeat `(0,n)` style
/// numbers.
pub fn searched(element: &Element) -> bool {
    !matches!(element.kind, ElementKind::Cardinality(_))
}

/// The text of `element` a search looks at: its label, plus both end labels for a line.
fn haystack(element: &Element) -> Option<String> {
    searched(element).then(|| match &element.kind {
        ElementKind::Line(line) => {
            format!("{} {} {}", element.text, line.a.label, line.line_end.label)
        }
        _ => element.text.clone(),
    })
}

/// Elements of `diagram` whose text holds every word of `query`, ignoring case and accents, sorted top to bottom and
/// then left to right.
pub fn matches(diagram: &Diagram, query: &str) -> Vec<ElementId> {
    let folded = fold(query);
    let words: Vec<&str> = folded.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(ElementId, f32, f32)> = diagram
        .elements
        .iter()
        .filter(|e| {
            haystack(e).is_some_and(|h| {
                let text = fold(&h);
                words.iter().all(|w| text.contains(w))
            })
        })
        .map(|e| {
            let rect = element_rect(diagram, e);
            (e.id, rect.y, rect.x)
        })
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)));
    found.into_iter().map(|(id, _, _)| id).collect()
}

/// Matches of `query` in the active model, followed by the other models' when `all` is set.
pub fn hits(doc: &Document, query: &str, all: bool) -> Vec<(ModelId, ElementId)> {
    let active = doc.active_model.clone();
    let mut found: Vec<(ModelId, ElementId)> = matches(&doc.diagram, query)
        .into_iter()
        .map(|id| (active.clone(), id))
        .collect();
    if !all {
        return found;
    }
    for (model, _, _) in doc.models() {
        if model == active {
            continue;
        }
        let Some(diagram) = doc.model_diagram(&model) else {
            continue;
        };
        found.extend(
            matches(diagram, query)
                .into_iter()
                .map(|id| (model.clone(), id)),
        );
    }
    found
}

/// Replaces `find` with `with` in the texts of `element` a search looks at: its label and, for a line, both end
/// labels. Returns whether anything changed.
pub fn rewrite(element: &mut Element, find: &str, with: &str) -> bool {
    if !searched(element) {
        return false;
    }
    let mut changed = false;
    if let Some(text) = replace_folded(&element.text, find, with) {
        element.set_text(text);
        changed = true;
    }
    if let ElementKind::Line(line) = &mut element.kind {
        for label in [&mut line.a.label, &mut line.line_end.label] {
            if let Some(text) = replace_folded(label, find, with) {
                *label = text;
                changed = true;
            }
        }
    }
    changed
}

/// How many elements of `diagram` hold `find`.
pub fn count_in(diagram: &Diagram, find: &str) -> usize {
    diagram
        .elements
        .iter()
        .filter(|e| rewrite(&mut (*e).clone(), find, ""))
        .count()
}

#[cfg(test)]
mod tests;
