//! Mermaid `erDiagram` export.
//!
//! [`mermaid`] dispatches on the diagram kind. Crow's-foot marks come from the Heuser
//! cardinality labels through [`crate::util::crow_left`] and [`crate::util::crow_right`].
//! The text it writes is the inverse of what `mermaid_read` parses, including the comment
//! conventions used for composite attribute paths and multivalued cardinalities; change both together.

// Entity aliases need Mermaid >= 10.5.
// Crow's-foot marks come straight from the Heuser labels: the mark next to an entity says how many instances of that entity relate to one instance of the other side.

use std::collections::{HashMap, HashSet};

use cardinal_core::*;

use crate::graph::{self, AttrNode};
use crate::util::{self, crow_left, crow_right, plain_quote};

/// Exports `d` as Mermaid: `classDiagram`, `sequenceDiagram` or `stateDiagram-v2` for the UML kinds that
/// Mermaid draws, a [`crate::flowchart()`] for the other shape kinds, an `erDiagram` otherwise.
///
/// Logical diagrams list each table with `PK`/`FK`/`UK` markers and draw one line per foreign key
/// (solid when the key is part of the primary key, dotted otherwise). Any other kind is treated as conceptual:
/// entities become boxes with flattened attributes, binary relationships without attributes become a
/// single labelled line, and n-ary or attributed relationships are reified as boxes.
/// [`crate::parse_mermaid`] reads this output back.
pub fn mermaid(d: &Diagram) -> String {
    if let Some(uml) = crate::uml::mermaid(d) {
        return uml;
    }
    match d.kind {
        DiagramKind::Flowchart
        | DiagramKind::Activity
        | DiagramKind::Wbs
        | DiagramKind::Free
        | DiagramKind::SystemDesign
        | DiagramKind::Excalidraw => crate::flowchart(d),
        DiagramKind::Logical => logical(d),
        _ => conceptual(d),
    }
}

/// Writes the optional YAML title front matter and the `erDiagram` keyword.
fn header(d: &Diagram) -> String {
    let mut s = String::new();
    if !d.name.trim().is_empty() {
        s.push_str(&format!("---\ntitle: \"{}\"\n---\n", plain_quote(&d.name)));
    }
    s.push_str("erDiagram\n");
    s
}

/// Renders an entity declaration: the bare id, or `id["label"]` when the label differs.
fn entity_ref(id: &str, label: &str) -> String {
    if id == label {
        id.to_string()
    } else {
        format!("{id}[\"{}\"]", plain_quote(label))
    }
}

/// Sanitizes `s` into a Mermaid attribute word, or returns `fallback` when nothing usable remains.
///
/// The grammar is `[A-Za-z_*][A-Za-z0-9_\-()\[\]]*`, so other characters become `_`
/// and a leading digit gets a `_` prefix.
// Mermaid attribute words: `[A-Za-z_*][A-Za-z0-9_\-()\[\]]*`.
pub(crate) fn word(s: &str, fallback: &str) -> String {
    let w: String = cardinal_core::convert::sanitize(s.trim())
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "_-()[]".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let w = w.trim_matches('_').to_string();
    if w.is_empty() {
        return fallback.to_string();
    }
    if w.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        w
    } else {
        format!("_{w}")
    }
}

/// Appends one attribute line. When sanitizing changed the name, the original goes into the
/// quoted comment (`name: comment`) so [`crate::parse_mermaid`] can restore it.
fn attr_line(out: &mut String, ty: &str, name: &str, keys: &[&str], comment: &str) {
    let n = word(name, "attribute");
    let mut note = comment.to_string();
    if n != name {
        note = if note.is_empty() {
            name.to_string()
        } else {
            format!("{name}: {note}")
        };
    }
    out.push_str(&format!("        {} {}", word(ty, "text"), n));
    if !keys.is_empty() {
        out.push(' ');
        out.push_str(&keys.join(", "));
    }
    if !note.trim().is_empty() {
        out.push_str(&format!(" \"{}\"", plain_quote(note.trim())));
    }
    out.push('\n');
}

/// Mermaid body for a logical diagram.
fn logical(d: &Diagram) -> String {
    let mut out = header(d);
    let ids = util::ident_map(graph::tables(d).map(|(e, _)| (e.id, e.text.as_str())));
    for (e, t) in graph::tables(d) {
        out.push_str(&format!("    {} {{\n", entity_ref(&ids[&e.id], &e.text)));
        for (i, f) in t.fields.iter().enumerate().filter(|(_, f)| !f.separator) {
            let mut keys = Vec::new();
            if f.primary_key || graph::in_pk(t, i) {
                keys.push("PK");
            }
            if f.foreign_key
                || t.constraints
                    .iter()
                    .any(|c| c.kind == ConstraintKind::ForeignKey && c.fields.contains(&i))
            {
                keys.push("FK");
            }
            if graph::is_unique_col(t, i)
                || t.constraints
                    .iter()
                    .any(|c| c.kind == ConstraintKind::Unique && c.fields.contains(&i))
            {
                keys.push("UK");
            }
            let comment = graph::describe(&f.dictionary, &f.notes);
            attr_line(&mut out, &f.data_type, &f.name, &keys, &comment);
        }
        out.push_str("    }\n");
    }
    for (e, t) in graph::tables(d) {
        for c in t
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let Some(parent) = c.references.filter(|p| ids.contains_key(p)) else {
                continue;
            };
            let (child_card, parent_card) = graph::fk_cards(d, e.id, c);
            let pk = graph::pk_fields(t);
            let identifying = !c.fields.is_empty() && c.fields.iter().all(|f| pk.contains(f));
            let label = if c.name.trim().is_empty() {
                graph::col_names(t, &c.fields).join(", ")
            } else {
                c.name.clone()
            };
            out.push_str(&format!(
                "    {} {}{}{} {} : \"{}\"\n",
                ids[&parent],
                crow_left(parent_card),
                if identifying { "--" } else { ".." },
                crow_right(child_card),
                ids[&e.id],
                plain_quote(&label)
            ));
        }
    }
    out
}

/// Mermaid body for a conceptual diagram, including specialization and union lines.
fn conceptual(d: &Diagram) -> String {
    let mut out = header(d);
    let mut seen = HashSet::new();
    let mut boxes: Vec<(ElementId, Vec<AttrNode>)> = Vec::new();
    let mut names: Vec<(ElementId, &str)> = Vec::new();
    for e in d.elements.iter().filter(|e| graph::is_entity(&e.kind)) {
        names.push((e.id, &e.text));
    }
    for e in d
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Relationship))
    {
        names.push((e.id, &e.text));
    }
    let ids = util::ident_map(names.into_iter());
    let mut attrs_of: HashMap<ElementId, Vec<AttrNode>> = HashMap::new();
    for e in d
        .elements
        .iter()
        .filter(|e| graph::is_entity(&e.kind) || matches!(e.kind, ElementKind::Relationship))
    {
        attrs_of.insert(e.id, graph::attr_tree(d, e.id, &mut seen));
    }
    let with_attrs: HashSet<ElementId> = attrs_of
        .iter()
        .filter(|(_, a)| !a.is_empty())
        .map(|(id, _)| *id)
        .collect();
    let reified =
        |r: &Element| -> bool { graph::legs(d, r.id).len() != 2 || with_attrs.contains(&r.id) };
    for e in &d.elements {
        let is_box = graph::is_entity(&e.kind)
            || (matches!(e.kind, ElementKind::Relationship) && reified(e));
        if !is_box {
            continue;
        }
        let attrs = attrs_of.remove(&e.id).unwrap_or_default();
        boxes.push((e.id, attrs));
    }
    for (id, attrs) in &boxes {
        let e = d.get(*id).unwrap();
        out.push_str(&format!("    {} {{\n", entity_ref(&ids[id], &e.text)));
        for a in attrs {
            let mut lv = Vec::new();
            graph::leaves(a, "", &mut lv);
            for (path, leaf) in lv {
                let mut notes = Vec::new();
                if a.attr.multivalued || leaf.attr.multivalued {
                    let x = if leaf.attr.multivalued {
                        leaf.attr
                    } else {
                        a.attr
                    };
                    notes.push(format!(
                        "multivalued ({},{})",
                        x.card_min.trim(),
                        x.card_max.trim()
                    ));
                }
                if leaf.attr.optional {
                    notes.push("optional".into());
                }
                let desc = graph::describe(&leaf.el.dictionary, &leaf.el.notes);
                if !desc.is_empty() {
                    notes.push(desc);
                }
                // "Address.Street": the comment keeps the composite path when the word differs, so mermaid_read can rebuild the block.
                let name = path;
                let keys: &[&str] = if leaf.attr.identifier || a.attr.identifier {
                    &["PK"]
                } else {
                    &[]
                };
                attr_line(
                    &mut out,
                    &leaf.attr.data_type,
                    &name,
                    keys,
                    &notes.join("; "),
                );
            }
        }
        out.push_str("    }\n");
    }
    for r in &d.elements {
        let is_rel = matches!(r.kind, ElementKind::Relationship);
        let is_assoc = matches!(r.kind, ElementKind::AssociativeEntity);
        if !is_rel && !is_assoc {
            continue;
        }
        let legs = graph::legs(d, r.id);
        if is_rel && !reified(r) {
            let (a, b) = (&legs[0], &legs[1]);
            out.push_str(&format!(
                "    {} {}--{} {} : \"{}\"\n",
                ids[&a.entity],
                crow_left(a.card),
                crow_right(b.card),
                ids[&b.entity],
                plain_quote(&rel_label(&r.text, a, b))
            ));
            continue;
        }
        let binary = legs.len() == 2;
        for (i, leg) in legs.iter().enumerate() {
            let other_card = if binary {
                legs[1 - i].card
            } else {
                Card::ZeroMany
            };
            let label = if leg.role.is_empty() {
                r.text.clone()
            } else {
                format!("{} ({})", r.text, leg.role)
            };
            out.push_str(&format!(
                "    {} ||--{} {} : \"{}\"\n",
                ids[&leg.entity],
                crow_right(other_card),
                ids[&r.id],
                plain_quote(&label)
            ));
        }
    }
    for (t, s, union) in graph::triangles(d) {
        let (general, children) = graph::triangle_members(d, t.id);
        let Some(g) = general.filter(|g| ids.contains_key(g)) else {
            continue;
        };
        let kind = if union { "union" } else { "specialization" };
        let flags = format!(
            "{}, {}",
            if s.total { "total" } else { "partial" },
            if s.exclusive {
                "exclusive"
            } else {
                "overlapping"
            }
        );
        for c in children.iter().filter(|c| ids.contains_key(c)) {
            if union {
                out.push_str(&format!(
                    "    {} ||--o| {} : \"{kind} ({flags})\"\n",
                    ids[c], ids[&g]
                ));
            } else {
                out.push_str(&format!(
                    "    {} ||--o| {} : \"{kind} ({flags})\"\n",
                    ids[&g], ids[c]
                ));
            }
        }
    }
    out
}

/// Relationship label with the participants' roles appended as `name (role / role)`.
fn rel_label(name: &str, a: &graph::Leg, b: &graph::Leg) -> String {
    let roles: Vec<&str> = [a.role.as_str(), b.role.as_str()]
        .into_iter()
        .filter(|r| !r.is_empty())
        .collect();
    if roles.is_empty() {
        name.to_string()
    } else {
        format!("{name} ({})", roles.join(" / "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::edit;

    #[test]
    fn conceptual_binary_uses_heuser_sides() {
        let mut d = Diagram::new(DiagramKind::Conceptual, "t");
        let a = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
        let b = edit::create(&mut d, ElementKind::Entity, Point::new(400.0, 0.0));
        d.get_mut(a).unwrap().text = "Cliente".into();
        d.get_mut(b).unwrap().text = "Pedido".into();
        let made = edit::connect_conceptual(&mut d, a, b).unwrap();
        d.get_mut(made[0]).unwrap().text = "Faz".into();
        if let ElementKind::Cardinality(c) = &mut d.get_mut(made[2]).unwrap().kind {
            c.card = Card::OneOne;
        }
        let m = mermaid(&d);
        assert!(m.contains("Cliente ||--o{ Pedido : \"Faz\""), "{m}");
    }
}
