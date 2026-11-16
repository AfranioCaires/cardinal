//! Prints a diagram as canonical DSL text.
//!
//! `conceptual` and `logical` write each model kind; this module holds quoting and the pieces they share.
//! The output is the normal form that the parser accepts back unchanged.

use cardinal_core::*;
use cardinal_i18n::tr;

use super::keywords::keyword;
use super::lex::is_ident_char;
use crate::graph::{self, AttrNode};

mod conceptual;
mod logical;

use conceptual::conceptual;
pub(crate) use conceptual::walk;
pub(crate) use logical::derived_constraints;
use logical::logical;

/// Quotes `value` as a DSL string, escaping `"`, `\\`, newline, carriage return and tab.
pub(crate) fn quote(value: &str) -> String {
    let mut text = String::with_capacity(value.len() + 2);
    text.push('"');
    for character in value.chars() {
        match character {
            '"' => text.push_str("\\\""),
            '\\' => text.push_str("\\\\"),
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            _ => text.push(character),
        }
    }
    text.push('"');
    text
}

/// True when `text` can be written without quotes.
fn is_word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_ident_char)
}

/// Writes a name bare when it is a plain word, quoted otherwise.
pub(crate) fn name(text: &str) -> String {
    if is_word(text) {
        text.to_string()
    } else {
        quote(text)
    }
}

/// Like [`name`], but also quotes words that would read as table keywords (`pk`, `fk`, `unique`, ...).
fn field_name(text: &str) -> String {
    if matches!(
        keyword(text).as_str(),
        "pk" | "fk" | "unique" | "separator" | "no" | "explicit" | "constraints"
    ) {
        quote(text)
    } else {
        name(text)
    }
}

/// Writes a data type bare when it is a word with simple arguments, quoted otherwise.
fn ty(text: &str) -> String {
    let simple = match text.find('(') {
        None => is_word(text),
        Some(i) => {
            is_word(&text[..i])
                && text.ends_with(')')
                && text[i + 1..text.len() - 1].split(',').all(is_word)
        }
    };
    if simple {
        text.to_string()
    } else {
        quote(text)
    }
}

/// Cardinality as `(min,max)`.
fn card(card: Card) -> &'static str {
    card.label()
}

/// Appends the `note` and `description` clauses that are not empty.
fn clauses(out: &mut String, notes: &str, dict: &str) {
    if !notes.is_empty() {
        out.push_str(&format!(" note {}", quote(notes)));
    }
    if !dict.is_empty() {
        out.push_str(&format!(" description {}", quote(dict)));
    }
}

/// Writes the `model` line with the author and notes on indented lines.
fn header(out: &mut String, diagram: &Diagram, kind: &str) {
    out.push_str(&format!("model {kind} {}\n", quote(&diagram.name)));
    if !diagram.author.is_empty() {
        out.push_str(&format!("  author {}\n", quote(&diagram.author)));
    }
    if !diagram.notes.is_empty() {
        out.push_str(&format!("  note {}\n", quote(&diagram.notes)));
    }
}

/// Prints `diagram` as canonical DSL text in English keywords.
///
/// Conceptual and logical diagrams round-trip: parsing the output gives a diagram that prints identically.
/// Other kinds are not representable, so only a comment, an empty conceptual header and the text notes and legends are written.
pub fn print(diagram: &Diagram) -> String {
    match diagram.kind {
        DiagramKind::Logical => logical(diagram),
        DiagramKind::Conceptual => conceptual(diagram),
        _ => {
            let mut text = String::new();
            text.push_str(&tr!(
                "interop.dsl_unsupported_kind",
                name = diagram.name,
                kind = diagram.kind.label()
            ));
            text.push_str("model conceptual ");
            text.push_str(&quote(&diagram.name));
            text.push('\n');
            accessories(&mut text, diagram);
            text
        }
    }
}

/// Writes an attribute and, recursively, its sub-attributes at `indent` levels.
fn attr(out: &mut String, attr_node: &AttrNode, indent: usize) {
    let pad = "  ".repeat(indent);
    out.push_str(&pad);
    if attr_node.attr.identifier {
        out.push('*');
    }
    if attr_node.attr.optional {
        out.push('?');
    }
    out.push_str(&name(&attr_node.el.text));
    if attr_node.attr.multivalued {
        out.push_str(&format!(
            " ({},{})",
            name(&attr_node.attr.card_min),
            name(&attr_node.attr.card_max)
        ));
    }
    if !attr_node.attr.data_type.is_empty() {
        out.push_str(&format!(": {}", ty(&attr_node.attr.data_type)));
    }
    clauses(out, &attr_node.el.notes, &attr_node.el.dictionary);
    if attr_node.children.is_empty() {
        out.push_str(";\n");
    } else {
        out.push_str(" {\n");
        for child in &attr_node.children {
            attr(out, child, indent + 1);
        }
        out.push_str(&pad);
        out.push_str("}\n");
    }
}

/// Writes a `{ ... }` block of attributes, or nothing when there are none.
fn block(out: &mut String, attrs: &[AttrNode]) {
    if attrs.is_empty() {
        out.push_str(";\n");
        return;
    }
    out.push_str(" {\n");
    for attribute in attrs {
        attr(out, attribute, 1);
    }
    out.push_str("}\n");
}

/// Writes the participant list of a relationship, in line order.
fn legs(diagram: &Diagram, id: ElementId) -> String {
    let parts: Vec<String> = graph::legs(diagram, id)
        .iter()
        .map(|leg| {
            let mut text = format!(
                "{} {}",
                name(&graph::name_of(diagram, leg.entity)),
                card(leg.card)
            );
            if !leg.role.is_empty() {
                text.push_str(&format!(" as {}", name(&leg.role)));
            }
            text
        })
        .collect();
    format!("({})", parts.join(", "))
}

/// Writes free text notes and legends.
fn accessories(out: &mut String, diagram: &Diagram) {
    let acc: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| {
            matches!(e.kind, ElementKind::Text | ElementKind::Legend { .. }) && e.parent.is_none()
        })
        .collect();
    if !acc.is_empty() {
        out.push('\n');
    }
    for element in acc {
        match &element.kind {
            ElementKind::Text => {
                out.push_str(&format!("text {}", quote(&element.text)));
                if let Some(text) = element
                    .extra
                    .get(cardinal_core::extra::TITLE)
                    .filter(|t| !t.is_empty())
                {
                    out.push_str(&format!(" title {}", quote(text)));
                }
                clauses(out, &element.notes, &element.dictionary);
                out.push_str(";\n");
            }
            ElementKind::Legend { items } => {
                out.push_str(&format!("legend {}", quote(&element.text)));
                clauses(out, &element.notes, &element.dictionary);
                if items.is_empty() {
                    out.push_str(";\n");
                    continue;
                }
                out.push_str(" {\n");
                for it in items {
                    out.push_str(&format!("  {}", quote(&it.text)));
                    if let Some(color) = it.color {
                        out.push_str(&format!(" color {}", quote(&color.to_hex_alpha())));
                    }
                    out.push_str(";\n");
                }
                out.push_str("}\n");
            }
            _ => {}
        }
    }
}
