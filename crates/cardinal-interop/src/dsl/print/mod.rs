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

/// Quotes `s` as a DSL string, escaping `"`, `\\`, newline, carriage return and tab.
pub(crate) fn quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}

/// True when `s` can be written without quotes.
fn is_word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_ident_char)
}

/// Writes a name bare when it is a plain word, quoted otherwise.
pub(crate) fn name(s: &str) -> String {
    if is_word(s) {
        s.to_string()
    } else {
        quote(s)
    }
}

/// Like [`name`], but also quotes words that would read as table keywords (`pk`, `fk`, `unique`, ...).
fn field_name(s: &str) -> String {
    if matches!(
        keyword(s).as_str(),
        "pk" | "fk" | "unique" | "separator" | "no" | "explicit" | "constraints"
    ) {
        quote(s)
    } else {
        name(s)
    }
}

/// Writes a data type bare when it is a word with simple arguments, quoted otherwise.
fn ty(s: &str) -> String {
    let simple = match s.find('(') {
        None => is_word(s),
        Some(i) => {
            is_word(&s[..i]) && s.ends_with(')') && s[i + 1..s.len() - 1].split(',').all(is_word)
        }
    };
    if simple {
        s.to_string()
    } else {
        quote(s)
    }
}

/// Cardinality as `(min,max)`.
fn card(c: Card) -> &'static str {
    c.label()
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
fn header(out: &mut String, d: &Diagram, kind: &str) {
    out.push_str(&format!("model {kind} {}\n", quote(&d.name)));
    if !d.author.is_empty() {
        out.push_str(&format!("  author {}\n", quote(&d.author)));
    }
    if !d.notes.is_empty() {
        out.push_str(&format!("  note {}\n", quote(&d.notes)));
    }
}

/// Prints `d` as canonical DSL text in English keywords.
///
/// Conceptual and logical diagrams round-trip: parsing the output gives a diagram that prints identically.
/// Other kinds are not representable, so only a comment, an empty conceptual header and the text notes and legends are written.
pub fn print(d: &Diagram) -> String {
    match d.kind {
        DiagramKind::Logical => logical(d),
        DiagramKind::Conceptual => conceptual(d),
        _ => {
            let mut o = String::new();
            o.push_str(&tr!(
                "interop.dsl_unsupported_kind",
                name = d.name,
                kind = d.kind.label()
            ));
            o.push_str("model conceptual ");
            o.push_str(&quote(&d.name));
            o.push('\n');
            accessories(&mut o, d);
            o
        }
    }
}

/// Writes an attribute and, recursively, its sub-attributes at `indent` levels.
fn attr(out: &mut String, a: &AttrNode, indent: usize) {
    let pad = "  ".repeat(indent);
    out.push_str(&pad);
    if a.attr.identifier {
        out.push('*');
    }
    if a.attr.optional {
        out.push('?');
    }
    out.push_str(&name(&a.el.text));
    if a.attr.multivalued {
        out.push_str(&format!(
            " ({},{})",
            name(&a.attr.card_min),
            name(&a.attr.card_max)
        ));
    }
    if !a.attr.data_type.is_empty() {
        out.push_str(&format!(": {}", ty(&a.attr.data_type)));
    }
    clauses(out, &a.el.notes, &a.el.dictionary);
    if a.children.is_empty() {
        out.push_str(";\n");
    } else {
        out.push_str(" {\n");
        for c in &a.children {
            attr(out, c, indent + 1);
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
    for a in attrs {
        attr(out, a, 1);
    }
    out.push_str("}\n");
}

/// Writes the participant list of a relationship, in line order.
fn legs(d: &Diagram, id: ElementId) -> String {
    let v: Vec<String> = graph::legs(d, id)
        .iter()
        .map(|l| {
            let mut s = format!("{} {}", name(&graph::name_of(d, l.entity)), card(l.card));
            if !l.role.is_empty() {
                s.push_str(&format!(" as {}", name(&l.role)));
            }
            s
        })
        .collect();
    format!("({})", v.join(", "))
}

/// Writes free text notes and legends.
fn accessories(o: &mut String, d: &Diagram) {
    let acc: Vec<&Element> = d
        .elements
        .iter()
        .filter(|e| {
            matches!(e.kind, ElementKind::Text | ElementKind::Legend { .. }) && e.parent.is_none()
        })
        .collect();
    if !acc.is_empty() {
        o.push('\n');
    }
    for e in acc {
        match &e.kind {
            ElementKind::Text => {
                o.push_str(&format!("text {}", quote(&e.text)));
                if let Some(t) = e
                    .extra
                    .get(cardinal_core::extra::TITLE)
                    .filter(|t| !t.is_empty())
                {
                    o.push_str(&format!(" title {}", quote(t)));
                }
                clauses(o, &e.notes, &e.dictionary);
                o.push_str(";\n");
            }
            ElementKind::Legend { items } => {
                o.push_str(&format!("legend {}", quote(&e.text)));
                clauses(o, &e.notes, &e.dictionary);
                if items.is_empty() {
                    o.push_str(";\n");
                    continue;
                }
                o.push_str(" {\n");
                for it in items {
                    o.push_str(&format!("  {}", quote(&it.text)));
                    if let Some(c) = it.color {
                        let hex = if c.3 == 255 {
                            format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2)
                        } else {
                            format!("#{:02X}{:02X}{:02X}{:02X}", c.0, c.1, c.2, c.3)
                        };
                        o.push_str(&format!(" color {}", quote(&hex)));
                    }
                    o.push_str(";\n");
                }
                o.push_str("}\n");
            }
            _ => {}
        }
    }
}
