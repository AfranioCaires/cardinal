//! Mermaid `erDiagram` export.
//!
//! [`mermaid`] dispatches on the diagram kind. Crow's-foot marks come from the Heuser
//! cardinality labels through [`crate::util::crow_left`] and [`crate::util::crow_right`].
//! The text it writes is the inverse of what `mermaid_read` parses, including the comment
//! conventions used for composite attribute paths and multivalued cardinalities; change both together.

// Entity aliases need Mermaid >= 10.5.

use std::collections::{HashMap, HashSet};

use cardinal_core::*;

use crate::graph::{self, AttrNode};
use crate::util::{self, crow_left, crow_right, plain_quote};

/// Exports `diagram` as Mermaid: the keyword it was read from for the kinds of `crate::mermaid_kinds`
/// (`architecture-beta`, `block`, `kanban`, `timeline`, `journey`, `requirementDiagram`, `treeView-beta`,
/// `swimlane-beta`), `classDiagram`, `sequenceDiagram`, `stateDiagram-v2` or `usecase-beta` for the UML
/// kinds, `mindmap` for mind maps, the C4 keywords for C4 diagrams, a [`crate::flowchart()`] for the other kinds drawn with the shape catalogue
/// ([`DiagramKind::SHAPE_KINDS`]), an `erDiagram` otherwise.
///
/// Logical diagrams list each table with `PK`/`FK`/`UK` markers and draw one line per foreign key
/// (solid when the key is part of the primary key, dotted otherwise). Any other kind is treated as conceptual:
/// entities become boxes with flattened attributes, binary relationships without attributes become a
/// single labelled line, and n-ary or attributed relationships are reified as boxes.
/// [`crate::parse_mermaid`] reads this output back.
pub fn mermaid(diagram: &Diagram) -> String {
    if let Some(text) = crate::mermaid_kinds::write(diagram) {
        return text;
    }
    if let Some(uml) = crate::uml::mermaid(diagram) {
        return uml;
    }
    match diagram.kind {
        DiagramKind::MindMap => crate::mindmap::write(diagram),
        DiagramKind::C4 => crate::c4::mermaid_c4(diagram),
        kind if !kind.is_data() => crate::flowchart(diagram),
        DiagramKind::Logical => logical(diagram),
        _ => conceptual(diagram),
    }
}

/// Writes the optional YAML title front matter and the `erDiagram` keyword.
fn header(diagram: &Diagram) -> String {
    util::mermaid_title(diagram) + "erDiagram\n"
}

/// Renders an entity declaration: the bare id, or `id["label"]` when the label differs.
fn entity_ref(id: &str, label: &str) -> String {
    if id == label {
        id.to_string()
    } else {
        format!("{id}[\"{}\"]", plain_quote(label))
    }
}

/// Sanitizes `name` into a Mermaid attribute word, or returns `fallback` when nothing usable remains.
///
/// The grammar is `[A-Za-z_*][A-Za-z0-9_\-()\[\]]*`, so other characters become `_`
/// and a leading digit gets a `_` prefix.
pub(crate) fn word(name: &str, fallback: &str) -> String {
    let cleaned: String = cardinal_core::convert::sanitize(name.trim())
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "_-()[]".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let text = cleaned.trim_matches('_').to_string();
    if text.is_empty() {
        return fallback.to_string();
    }
    if text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        text
    } else {
        format!("_{text}")
    }
}

/// Appends one attribute line. When sanitizing changed the name, the original goes into the
/// quoted comment (`name: comment`) so [`crate::parse_mermaid`] can restore it.
fn attr_line(out: &mut String, ty: &str, name: &str, keys: &[&str], comment: &str) {
    let sanitized = word(name, "attribute");
    let mut note = comment.to_string();
    if sanitized != name {
        note = if note.is_empty() {
            name.to_string()
        } else {
            format!("{name}: {note}")
        };
    }
    out.push_str(&format!("        {} {}", word(ty, "text"), sanitized));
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
fn logical(diagram: &Diagram) -> String {
    let mut out = header(diagram);
    let ids = util::ident_map(graph::tables(diagram).map(|(e, _)| (e.id, e.text.as_str())));
    for (element, table) in graph::tables(diagram) {
        out.push_str(&format!(
            "    {} {{\n",
            entity_ref(&ids[&element.id], &element.text)
        ));
        for (i, field) in table
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.separator)
        {
            let mut keys = Vec::new();
            if field.primary_key || graph::in_pk(table, i) {
                keys.push("PK");
            }
            if field.foreign_key
                || table
                    .constraints
                    .iter()
                    .any(|c| c.kind == ConstraintKind::ForeignKey && c.fields.contains(&i))
            {
                keys.push("FK");
            }
            if graph::is_unique_col(table, i)
                || table
                    .constraints
                    .iter()
                    .any(|c| c.kind == ConstraintKind::Unique && c.fields.contains(&i))
            {
                keys.push("UK");
            }
            let comment = graph::describe(&field.dictionary, &field.notes);
            attr_line(&mut out, &field.data_type, &field.name, &keys, &comment);
        }
        out.push_str("    }\n");
    }
    for (element, table) in graph::tables(diagram) {
        for constraint in table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let Some(parent) = constraint.references.filter(|p| ids.contains_key(p)) else {
                continue;
            };
            let (child_card, parent_card) = graph::fk_cards(diagram, element.id, constraint);
            let pk = graph::pk_fields(table);
            let identifying =
                !constraint.fields.is_empty() && constraint.fields.iter().all(|f| pk.contains(f));
            let label = if constraint.name.trim().is_empty() {
                graph::col_names(table, &constraint.fields).join(", ")
            } else {
                constraint.name.clone()
            };
            out.push_str(&format!(
                "    {} {}{}{} {} : \"{}\"\n",
                ids[&parent],
                crow_left(parent_card),
                if identifying { "--" } else { ".." },
                crow_right(child_card),
                ids[&element.id],
                plain_quote(&label)
            ));
        }
    }
    out
}

/// Mermaid body for a conceptual diagram, including specialization and union lines.
fn conceptual(diagram: &Diagram) -> String {
    let mut out = header(diagram);
    let mut seen = HashSet::new();
    let mut boxes: Vec<(ElementId, Vec<AttrNode>)> = Vec::new();
    let mut names: Vec<(ElementId, &str)> = Vec::new();
    for element in diagram.elements.iter().filter(|e| e.kind.is_entity()) {
        names.push((element.id, &element.text));
    }
    for element in diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Relationship))
    {
        names.push((element.id, &element.text));
    }
    let ids = util::ident_map(names.into_iter());
    let mut attrs_of: HashMap<ElementId, Vec<AttrNode>> = HashMap::new();
    for element in diagram
        .elements
        .iter()
        .filter(|e| e.kind.is_entity() || matches!(e.kind, ElementKind::Relationship))
    {
        attrs_of.insert(element.id, graph::attr_tree(diagram, element.id, &mut seen));
    }
    let with_attrs: HashSet<ElementId> = attrs_of
        .iter()
        .filter(|(_, a)| !a.is_empty())
        .map(|(id, _)| *id)
        .collect();
    let reified = |r: &Element| -> bool {
        graph::legs(diagram, r.id).len() != 2 || with_attrs.contains(&r.id)
    };
    for element in &diagram.elements {
        let is_box = element.kind.is_entity()
            || (matches!(element.kind, ElementKind::Relationship) && reified(element));
        if !is_box {
            continue;
        }
        let attrs = attrs_of.remove(&element.id).unwrap_or_default();
        boxes.push((element.id, attrs));
    }
    for (id, attrs) in &boxes {
        let Some(element) = diagram.get(*id) else {
            continue;
        };
        out.push_str(&format!("    {} {{\n", entity_ref(&ids[id], &element.text)));
        for node in attrs {
            let mut lv = Vec::new();
            graph::leaves(node, "", &mut lv);
            for (path, leaf) in lv {
                let mut notes = Vec::new();
                if node.attr.multivalued || leaf.attr.multivalued {
                    let attribute = if leaf.attr.multivalued {
                        leaf.attr
                    } else {
                        node.attr
                    };
                    notes.push(format!(
                        "multivalued ({},{})",
                        attribute.card_min.trim(),
                        attribute.card_max.trim()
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
                let keys: &[&str] = if leaf.attr.identifier || node.attr.identifier {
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
    for relationship in &diagram.elements {
        let is_rel = matches!(relationship.kind, ElementKind::Relationship);
        let is_assoc = matches!(relationship.kind, ElementKind::AssociativeEntity);
        if !is_rel && !is_assoc {
            continue;
        }
        let legs = graph::legs(diagram, relationship.id);
        if is_rel && !reified(relationship) {
            let (first, second) = (&legs[0], &legs[1]);
            out.push_str(&format!(
                "    {} {}--{} {} : \"{}\"\n",
                ids[&first.entity],
                crow_left(first.card),
                crow_right(second.card),
                ids[&second.entity],
                plain_quote(&rel_label(&relationship.text, first, second))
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
                relationship.text.clone()
            } else {
                format!("{} ({})", relationship.text, leg.role)
            };
            out.push_str(&format!(
                "    {} ||--{} {} : \"{}\"\n",
                ids[&leg.entity],
                crow_right(other_card),
                ids[&relationship.id],
                plain_quote(&label)
            ));
        }
    }
    for (element, specialization, union) in graph::triangles(diagram) {
        let (general, children) = graph::triangle_members(diagram, element.id);
        let Some(element_id) = general.filter(|g| ids.contains_key(g)) else {
            continue;
        };
        let kind = if union { "union" } else { "specialization" };
        let flags = format!(
            "{}, {}",
            if specialization.total {
                "total"
            } else {
                "partial"
            },
            if specialization.exclusive {
                "exclusive"
            } else {
                "overlapping"
            }
        );
        for child in children.iter().filter(|c| ids.contains_key(c)) {
            if union {
                out.push_str(&format!(
                    "    {} ||--o| {} : \"{kind} ({flags})\"\n",
                    ids[child], ids[&element_id]
                ));
            } else {
                out.push_str(&format!(
                    "    {} ||--o| {} : \"{kind} ({flags})\"\n",
                    ids[&element_id], ids[child]
                ));
            }
        }
    }
    out
}

/// Relationship label with the participants' roles appended as `name (role / role)`.
fn rel_label(name: &str, first: &graph::Leg, second: &graph::Leg) -> String {
    let roles: Vec<&str> = [first.role.as_str(), second.role.as_str()]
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
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let customer = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
        let order = edit::create(&mut diagram, ElementKind::Entity, Point::new(400.0, 0.0));
        diagram.get_mut(customer).unwrap().text = "Cliente".into();
        diagram.get_mut(order).unwrap().text = "Pedido".into();
        let made = edit::connect_conceptual(&mut diagram, customer, order).unwrap();
        diagram.get_mut(made[0]).unwrap().text = "Faz".into();
        if let ElementKind::Cardinality(card_label) = &mut diagram.get_mut(made[2]).unwrap().kind {
            card_label.card = Card::OneOne;
        }
        let text = mermaid(&diagram);
        assert!(text.contains("Cliente ||--o{ Pedido : \"Faz\""), "{text}");
    }
}
